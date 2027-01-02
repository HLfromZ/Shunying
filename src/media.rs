// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
//! A region stream is owned by one worker. Closing it always releases the
//! operating system's capture session and any enabled audio inputs.
mod encoder;
#[cfg(target_os = "macos")]
mod movie;
mod timeline;
use crate::settings::{RecordingConfig, RecordingFormat};
use std::ffi::c_void;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioSource {
    System,
    Microphone,
}
impl AudioSource {
    pub fn channels(self) -> usize {
        match self {
            Self::System => 2,
            Self::Microphone => 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub display: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
    pub hdr: bool,
    pub cursor: bool,
    pub sound: bool,
    pub microphone: bool,
    pub fps: u32,
    #[cfg(target_os = "macos")]
    pub window: Option<u32>,
}
impl Region {
    pub fn audio_sources(self) -> impl Iterator<Item = AudioSource> {
        [AudioSource::System, AudioSource::Microphone]
            .into_iter()
            .filter(move |source| match source {
                AudioSource::System => self.sound,
                AudioSource::Microphone => self.microphone,
            })
    }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn shunying_microphone_status(request: bool) -> i32;
    fn shunying_stream_open(
        id: u32,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        scale: f64,
        cursor: bool,
        hdr: bool,
        audio: bool,
        mic: bool,
        fps: u32,
        window: u32,
    ) -> *mut c_void;
    fn shunying_stream_pack(
        handle: *mut c_void,
        code: *const u8,
        length: usize,
        w: u32,
        h: u32,
        table: *const f32,
    ) -> bool;
    fn shunying_stream_read(
        handle: *mut c_void,
        data: *mut u8,
        len: usize,
        ms: i32,
        timestamp: *mut u64,
    ) -> i32;
    fn shunying_stream_audio(handle: *mut c_void, mic: bool, data: *mut f32, len: i32) -> i32;
    fn shunying_stream_close(handle: *mut c_void);
}
#[cfg(any(target_os = "linux", windows))]
unsafe extern "C" {
    fn shunying_audio_open(mic: bool) -> *mut c_void;
    fn shunying_audio_read(handle: *mut c_void, data: *mut f32, len: i32) -> i32;
    fn shunying_audio_close(handle: *mut c_void);
}
#[cfg(target_os = "macos")]
pub fn microphone_status(request: bool) -> i32 {
    // Only called by the recording worker for an explicit microphone selection.
    unsafe { shunying_microphone_status(request) }
}

#[cfg(any(target_os = "linux", windows))]
struct AudioDevice(*mut c_void);

#[cfg(any(target_os = "linux", windows))]
impl Drop for AudioDevice {
    fn drop(&mut self) {
        // Release the endpoint while this worker's COM apartment is still alive.
        unsafe { shunying_audio_close(self.0) }
    }
}

pub struct Stream {
    /// Source presentation time, independent of encoder or UI latency.
    pub timestamp_ns: u64,
    pub region: Region,
    pub pixels: Vec<u8>,

    #[cfg(target_os = "macos")]
    handle: *mut c_void,
    #[cfg(target_os = "linux")]
    capture: crate::linux::Source,
    #[cfg(any(target_os = "linux", windows))]
    inputs: Vec<(AudioSource, AudioDevice)>,
    #[cfg(target_os = "windows")]
    capture: crate::dx::RegionStream,
}

impl Stream {
    pub fn open(
        region: Region,
        #[cfg(target_os = "linux")] portal: Option<crate::linux::Source>,
    ) -> Result<Self, String> {
        let r = region;
        if r.w == 0 || r.h == 0 || !r.scale.is_finite() || r.scale <= 0. {
            return Err("Empty capture region".into());
        }
        let pixels = vec![0; r.w as usize * r.h as usize * 8];
        #[cfg(target_os = "macos")]
        {
            // The retained stream is consumed by Drop on this same thread.
            let handle = unsafe {
                shunying_stream_open(
                    r.display,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    r.scale as f64,
                    r.cursor,
                    r.hdr,
                    r.sound,
                    r.microphone,
                    r.fps,
                    r.window.unwrap_or(0),
                )
            };
            if handle.is_null() {
                return Err(if r.microphone {
                    "microphone-unavailable"
                } else {
                    "ScreenCaptureKit could not start"
                }
                .into());
            }
            Ok(Self {
                timestamp_ns: 0,
                handle,
                region,
                pixels,
            })
        }
        #[cfg(any(target_os = "linux", windows))]
        {
            #[cfg(target_os = "linux")]
            let capture = {
                crate::studio::trace(format!("PipeWire recording display={}", r.display));
                crate::linux::Source::video_source(portal, r.cursor)?
            };
            #[cfg(windows)]
            let capture =
                crate::dx::RegionStream::open(r.display, r.x, r.y, r.w, r.h, r.cursor, r.fps)
                    .map_err(|e| format!("Windows Graphics Capture: {e}"))?;
            let mut inputs = Vec::new();
            for source in r.audio_sources() {
                let ptr = unsafe { shunying_audio_open(source == AudioSource::Microphone) };
                if ptr.is_null() {
                    return Err(match source {
                        AudioSource::System => "无法录制系统声音，请检查默认输出设备",
                        AudioSource::Microphone => "microphone-unavailable",
                    }
                    .into());
                }
                inputs.push((source, AudioDevice(ptr)));
            }
            let region = Region {
                hdr: r.hdr && capture.hdr,
                ..r
            };
            Ok(Self {
                timestamp_ns: 0,

                capture,
                inputs,
                pixels,
                region,
            })
        }
    }

    pub fn pack_video(&mut self, output: Region) -> bool {
        #[cfg(target_os = "macos")]
        {
            let code = include_bytes!("media/video.metal");
            let table = if output.hdr {
                crate::scene::video_lut().as_ptr()
            } else {
                std::ptr::null()
            };
            // The native converter copies the shader and all 65536 table entries.
            if !unsafe {
                shunying_stream_pack(
                    self.handle,
                    code.as_ptr(),
                    code.len(),
                    output.w,
                    output.h,
                    table,
                )
            } {
                return false;
            }
        }
        #[cfg(target_os = "windows")]
        if !self.capture.pack_video(output.w, output.h, output.hdr) {
            return false;
        }
        self.pixels =
            vec![0; output.w as usize * output.h as usize * if output.hdr { 3 } else { 4 }];
        true
    }

    pub fn read_video(&mut self, timeout_ms: u32) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            // The native reader checks the byte length against the frame dimensions.
            match unsafe {
                shunying_stream_read(
                    self.handle,
                    self.pixels.as_mut_ptr(),
                    self.pixels.len(),
                    timeout_ms as i32,
                    &mut self.timestamp_ns,
                )
            } {
                1 => Ok(true),
                0 => Ok(false),
                _ => Err("ScreenCaptureKit stream interrupted".into()),
            }
        }
        #[cfg(target_os = "windows")]
        {
            self.capture
                .read(&mut self.pixels, timeout_ms as u64, &mut self.timestamp_ns)
                .map_err(|e| format!("Windows Graphics Capture: {e}"))
        }
        #[cfg(target_os = "linux")]
        {
            if let Some(time) = self
                .capture
                .video(self.region, &mut self.pixels, timeout_ms)?
            {
                self.timestamp_ns = time;
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }

    pub fn sound(&mut self, source: AudioSource, out: &mut [f32]) -> Result<usize, String> {
        // System playback is stereo and the microphone is mono, both at 48 kHz.
        #[cfg(target_os = "macos")]
        let count = unsafe {
            shunying_stream_audio(
                self.handle,
                source == AudioSource::Microphone,
                out.as_mut_ptr(),
                out.len() as i32,
            )
        };
        #[cfg(any(target_os = "linux", windows))]
        let count = {
            let (_, device) = self
                .inputs
                .iter()
                .find(|(s, _)| *s == source)
                .ok_or("Audio input disabled")?;
            unsafe { shunying_audio_read(device.0, out.as_mut_ptr(), out.len() as i32) }
        };

        usize::try_from(count).map_err(|_| "Audio device stopped".into())
    }
}

#[cfg(target_os = "macos")]
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            shunying_stream_close(self.handle);
        }
    }
}

use crate::{desktop::Screen, scene::Area};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[cfg_attr(target_os = "linux", allow(clippy::too_many_arguments))]
pub fn run(
    screen: Screen,
    area: Area,
    opts: RecordingConfig,
    path: PathBuf,
    stop: &AtomicBool,
    limit: Option<Duration>,
    overlay: crate::movie_ink::Feed,
    #[cfg(target_os = "linux")] portal: Option<crate::linux::Source>,
) -> Result<crate::saved::Saved, String> {
    let audio = opts.format == RecordingFormat::Mp4;
    let (w, h) = (area.w & !1, area.h & !1);
    if !area.valid(screen.w, screen.h) || w < 2 || h < 2 {
        return Err("录制区域过小".into());
    }
    let region = Region {
        display: screen.id,
        x: area.x,
        y: area.y,
        w,
        h,
        scale: screen.scale,
        hdr: opts.hdr
            && opts.format != RecordingFormat::Gif
            && (!cfg!(target_os = "macos") || screen.range > 1.),
        cursor: opts.cursor,
        sound: audio && opts.system_audio,
        microphone: audio && opts.microphone,
        fps: opts.rate(),
        #[cfg(target_os = "macos")]
        window: opts.window,
    };
    #[cfg(target_os = "macos")]
    if region.microphone && microphone_status(true) != 1 {
        return Err("麦克风尚未授权或不可用".into());
    }
    let mut source = Stream::open(
        region,
        #[cfg(target_os = "linux")]
        portal,
    )?;
    let actual = source.region;
    if !source.pack_video(actual) {
        return Err("无法初始化显卡视频转换器".into());
    }
    let mut writer = encoder::Encoder::open(path, actual, opts)?;
    let mut pcm = vec![0f32; 48000];
    let start = Instant::now();
    let mut mix = crate::movie_ink::Mixer::new(overlay, w, h, actual.hdr);
    let mut rate_second = 0;

    let mut count = 0;
    let mut previous = None;
    // A compositor may notify for damage *outside* this crop. Equal bytes
    // extend the last frame, even if the surface timestamp advanced.
    let mut last_pixels = Vec::new();
    while !stop.load(Ordering::Relaxed) && limit.is_none_or(|d| start.elapsed() < d) {
        let fresh = source.read_video(14)?;
        let elapsed = start.elapsed();
        for channel in actual.audio_sources() {
            let n = source.sound(channel, &mut pcm)?;
            if n > 0 {
                writer.audio(channel, &pcm[..n], elapsed)?;
            }
        }
        if elapsed.as_secs() > rate_second {
            rate_second = elapsed.as_secs();
            mix.rate(writer.measured_rate(rate_second));
        }
        let input = fresh && previous != Some(source.timestamp_ns);
        if count == 0 && !input {
            if elapsed.as_secs() > 5 {
                return Err("没有收到屏幕帧".into());
            }
            continue;
        }
        if !input && !mix.changed() {
            continue;
        }
        if input {
            previous = Some(source.timestamp_ns)
        }
        let t = if count == 0 { Duration::ZERO } else { elapsed };
        if writer.due(t) {
            let data = mix.render(&source.pixels)?;
            if data == last_pixels.as_slice() {
                continue;
            }
            writer.video(data, t)?;
            last_pixels.clear();
            last_pixels.extend_from_slice(data);
            count += 1;
        }
    }
    let elapsed = start.elapsed();
    drop(source);
    if count == 0 {
        return Err("没有可保存的画面".into());
    }

    let (out, warning) = writer.finish(elapsed)?;
    let message = format!(
        "已录制 {:.1} 秒 · {} 帧 · {} · {}",
        elapsed.as_secs_f64(),
        count,
        if actual.hdr { "HDR" } else { "SDR" },
        out.display()
    );
    Ok(crate::saved::Saved {
        path: out,
        message,
        warning,
    })
}

#[cfg(test)]
mod media_checks {
    use super::*;
    #[test]
    #[ignore = "requires FFmpeg and SHUNYING_TEST_MEDIA"]
    fn encodes_demo_frames_and_audio_routes() {
        let out = std::env::var_os("SHUNYING_TEST_MEDIA").expect("set SHUNYING_TEST_MEDIA");
        let base = PathBuf::from(out);
        let dir = if base.exists() && std::fs::read_dir(&base).unwrap().next().is_some() {
            base.join(format!(
                "run-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ))
        } else {
            base
        };
        std::fs::create_dir_all(&dir).unwrap();
        for (name, format, hdr, sound, mic) in [
            ("system", RecordingFormat::Mp4, false, true, false),
            ("microphone", RecordingFormat::Mp4, false, false, true),
            ("both", RecordingFormat::Mp4, true, true, true),
            ("silent", RecordingFormat::Mp4, true, false, false),
            ("animation", RecordingFormat::Gif, false, false, false),
            ("hdr-animation", RecordingFormat::Avif, true, false, false),
        ] {
            let fps = if format == RecordingFormat::Mp4 {
                30
            } else {
                15
            };
            let target = dir.join(format!("{name}.{}", format.extension()));
            let r = Region {
                display: 0,
                x: 0,
                y: 0,
                w: 320,
                h: 180,
                scale: 1.,
                hdr,
                cursor: false,
                sound,
                microphone: mic,
                fps,
                #[cfg(target_os = "macos")]
                window: None,
            };
            let mut e = encoder::Encoder::open(
                target,
                r,
                RecordingConfig {
                    format,
                    quality: 82,
                    ..Default::default()
                },
            )
            .unwrap();
            let n = (r.w * r.h) as usize;
            let mut data = vec![0; n * if hdr { 3 } else { 4 }];
            for i in 0..fps {
                let t = Duration::from_secs_f64(i as f64 / fps as f64);
                if hdr {
                    for (j, p) in data.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                        let v = if j >= n {
                            512u16
                        } else if (j % 320).abs_diff(i as usize * 8) < 15 {
                            780
                        } else {
                            210
                        };
                        *p = (v << 6).to_le_bytes();
                    }
                } else {
                    for (j, p) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        *p = if (j % 320).abs_diff(i as usize * 8) < 15 {
                            [250, 140, 60, 255]
                        } else {
                            [20, 30, 40, 255]
                        };
                    }
                }
                e.video(&data, t).unwrap();
                for channel in r.audio_sources() {
                    let hz = if channel == AudioSource::System {
                        431.0
                    } else {
                        719.0
                    };
                    let pcm: Vec<_> = (0..48000 / fps * channel.channels() as u32)
                        .map(|j| {
                            0.06 * (std::f32::consts::TAU
                                * hz
                                * (t.as_secs_f32()
                                    + (j as usize / channel.channels()) as f32 / 48000.))
                                .sin()
                        })
                        .collect();
                    e.audio(channel, &pcm, t + Duration::from_secs_f64(1. / fps as f64))
                        .unwrap();
                }
            }
            let (path, warning) = e.finish(Duration::from_secs(1)).unwrap();
            assert!(warning.is_none());
            assert!(path.metadata().unwrap().len() > 96);
            println!("media {name} ok")
        }
    }
}
