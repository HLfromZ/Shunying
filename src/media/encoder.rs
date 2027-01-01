// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
//! Write video on the native macOS path or send only accepted frames to FFmpeg.
//! Files become visible at the output path only after finalization.
use super::Region;
use crate::media::AudioSource;
use crate::settings::{RecordingConfig, RecordingFormat};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::JoinHandle;

// Opening the hardware encoder can block the first pipe writes for several
// refreshes. Keep a bounded pool and return buffers after the pipe drains.
struct FrameWriter {
    send: SyncSender<Vec<u8>>,
    recycle: Receiver<Vec<u8>>,
    thread: JoinHandle<std::io::Result<()>>,
}
impl FrameWriter {
    fn new(mut pipe: ChildStdin, bytes: usize) -> Self {
        // NVENC can need about 180 ms before consuming the second 4K
        // frame. Allocate on demand, retaining only two spare frames.
        let capacity = (320 * 1024 * 1024 / bytes).clamp(2, 14);
        let (send, rx) = mpsc::sync_channel::<Vec<u8>>(capacity);
        let (free, recycle) = mpsc::sync_channel(2);
        let thread = std::thread::spawn(move || {
            for frame in rx {
                pipe.write_all(&frame)?;
                let _ = free.try_send(frame);
            }
            Ok(())
        });
        Self {
            send,
            recycle,
            thread,
        }
    }
    fn queue(&self, bytes: &[u8]) -> Result<(), ()> {
        let mut frame = self.recycle.try_recv().unwrap_or_default();
        frame.clear();
        frame.extend_from_slice(bytes);
        self.send.send(frame).map_err(|_| ())
    }
    fn finish(self) -> bool {
        drop(self.send);
        matches!(self.thread.join(), Ok(Ok(())))
    }
}

fn executable() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_owned))
    {
        candidates.push(dir.join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        }));
    }
    #[cfg(target_os = "macos")]
    candidates.extend([
        PathBuf::from("/opt/homebrew/bin/ffmpeg"),
        PathBuf::from("/usr/local/bin/ffmpeg"),
    ]);
    #[cfg(windows)]
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let base = PathBuf::from(home).join("scoop/apps/ffmpeg");
        candidates.push(base.join("current/bin/ffmpeg.exe"));
        if let Ok(entries) = fs::read_dir(base) {
            let mut versions = entries
                .flatten()
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with(|ch: char| ch.is_ascii_digit())
                })
                .map(|e| e.path())
                .collect::<Vec<_>>();
            versions.sort();
            candidates.extend(versions.into_iter().rev().map(|v| v.join("bin/ffmpeg.exe")));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(
            std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| {
                    p.join(if cfg!(windows) {
                        "ffmpeg.exe"
                    } else {
                        "ffmpeg"
                    })
                }),
        );
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "FFmpeg not found".into())
}

fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-n"])
        .stdout(Stdio::null());
    cmd
}

fn codec(hdr: bool) -> &'static str {
    match (cfg!(target_os = "macos"), hdr) {
        (true, true) => "hevc_videotoolbox",
        (true, false) => "h264_videotoolbox",
        (false, true) => "hevc_nvenc",
        (false, false) => "h264_nvenc",
    }
}

fn video_bitrate(r: Region, q: u32) -> u64 {
    (u64::from(r.w)
        * u64::from(r.h)
        * (8 + u64::from(q) * u64::from(q) / 12)
        * u64::from(r.fps.max(30))
        / 3000)
        .clamp(750000, 145_000_000)
}

fn video_args(cmd: &mut Command, r: Region, quality: u8, hardware: bool) {
    let q = quality.clamp(1, 100) as u32;
    let crf = (41 - 27 * q / 100).to_string();
    if hardware {
        cmd.args(["-c:v", codec(r.hdr)]);
        if cfg!(target_os = "macos") {
            let bitrate = video_bitrate(r, q);
            cmd.args([
                "-realtime",
                "1",
                "-allow_sw",
                "1",
                "-b:v",
                &bitrate.to_string(),
            ]);
        } else {
            cmd.args(["-preset", "p4", "-rc", "vbr", "-cq", &crf, "-b:v", "0"]);
        }
    } else {
        cmd.args([
            "-c:v",
            if r.hdr { "libx265" } else { "libx264" },
            "-preset",
            "ultrafast",
            "-crf",
            &crf,
            "-threads",
            "4",
        ]);
        if r.hdr {
            cmd.args([
                "-x265-params",
                "pools=3:frame-threads=2:log-level=error:colorprim=9:transfer=16:colormatrix=9",
            ]);
        }
    }
    if r.hdr {
        cmd.args(["-profile:v", "main10", "-tag:v", "hvc1"]);
    }
}

fn hardware_available(exe: &Path, r: Region, quality: u8) -> bool {
    let mut test = command(exe);
    let fmt = if r.hdr { "p010le" } else { "nv12" };
    test.args([
        "-f",
        "lavfi",
        "-i",
        &format!("color=c=black:s={}x{}:r={},format={fmt}", r.w, r.h, r.fps),
        "-frames:v",
        "1",
    ]);
    video_args(&mut test, r, quality, true);
    test.args(["-f", "null", "-"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Each device has its own clock. Empty loopback packets during silence must
/// not shift later samples or delay the microphone.
struct AudioTrack {
    source: AudioSource,
    file: File,
    frames: u64,
    received: bool,
}

impl AudioTrack {
    fn filename(source: AudioSource) -> &'static str {
        match source {
            AudioSource::System => "playback.f32",
            AudioSource::Microphone => "microphone.f32",
        }
    }

    fn write(&mut self, pcm: &[f32], elapsed: std::time::Duration) -> Result<(), String> {
        use std::io::{Seek, SeekFrom};
        let channels = self.source.channels() as u64;
        let frames = pcm.len() as u64 / channels;
        self.received |= !pcm.is_empty();
        let expected = (elapsed.as_secs_f64() * 48000.) as u64;
        let gap = expected.saturating_sub(self.frames + frames);
        // Absorb small variations in the delivery time of audio packets.
        if gap > 2400 {
            self.frames += gap;
            self.file
                .seek(SeekFrom::Start(self.frames * channels * 4))
                .map_err(|e| e.to_string())?;
        }
        self.file
            .write_all(bytemuck::cast_slice(pcm))
            .map_err(|e| e.to_string())?;
        self.frames += frames;
        Ok(())
    }

    fn add_input(mut self, cmd: &mut Command, workspace: &Path) -> Result<(), String> {
        let channels = self.source.channels();
        // A session with a completely silent endpoint must still be muxable.
        self.file
            .write_all(&[0; 8][..channels * 4])
            .map_err(|e| e.to_string())?;
        drop(self.file);
        cmd.args([
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            &channels.to_string(),
            "-i",
        ])
        .arg(workspace.join(Self::filename(self.source)));
        Ok(())
    }
}

pub struct Encoder {
    #[cfg(target_os = "macos")]
    native: Option<super::movie::Movie>,
    process: Option<Child>,
    writer: Option<FrameWriter>,
    exe: PathBuf,
    workspace: PathBuf,
    encoded: PathBuf,
    destination: PathBuf,
    audio: Vec<AudioTrack>,
    format: RecordingFormat,
    timeline: super::timeline::Timeline,
    hdr: bool,
}

// A recording can outlive the name check at start. Publish exclusively
// even when another application creates the chosen path during recording.
fn publish(src: &Path, requested: &Path) -> Result<PathBuf, String> {
    let mut target = requested.to_owned();
    for n in 1u32.. {
        match fs::hard_link(src, &target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            // Removable media may not support hard links.
            Err(_) => match File::create_new(&target) {
                Ok(mut file) => {
                    if let Err(error) =
                        File::open(src).and_then(|mut input| std::io::copy(&mut input, &mut file))
                    {
                        drop(file);
                        let _ = fs::remove_file(target);
                        return Err(error.to_string());
                    }
                    return Ok(target);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.to_string()),
            },
        }
        let mut name = requested.file_stem().ok_or("无效的录制文件名")?.to_owned();
        name.push(format!("_{n}"));
        if let Some(ext) = requested.extension() {
            name.push(".");
            name.push(ext)
        }
        target = requested.with_file_name(name);
    }
    unreachable!()
}

impl Encoder {
    pub fn open(path: PathBuf, r: Region, options: RecordingConfig) -> Result<Self, String> {
        let exe = executable()?;
        let dir = path.parent().ok_or("No output directory")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        if path.exists() {
            return Err("Output already exists".into());
        }
        let workspace = dir.join(format!(
            ".shunying-{}-{}",
            std::process::id(),
            path.file_stem().unwrap().to_string_lossy()
        ));
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        builder.create(&workspace).map_err(|e| e.to_string())?;
        // Keep the video index at EOF until the true sample durations are known.
        let encoded = workspace.join(if options.format == RecordingFormat::Gif {
            "video.gif"
        } else {
            "video.mp4"
        });
        let mut this = Self {
            #[cfg(target_os = "macos")]
            native: None,
            process: None,
            writer: None,
            exe,
            workspace,
            encoded,
            destination: path,
            audio: Vec::new(),
            format: options.format,
            timeline: super::timeline::Timeline::new(r.fps),
            hdr: r.hdr,
        };
        for source in r.audio_sources() {
            let file = File::create(this.workspace.join(AudioTrack::filename(source)))
                .map_err(|e| e.to_string())?;
            this.audio.push(AudioTrack {
                source,
                file,
                frames: 0,
                received: false,
            });
        }
        #[cfg(target_os = "macos")]
        if options.format == RecordingFormat::Mp4 {
            let bitrate = video_bitrate(r, options.quality.clamp(1, 100) as u32);
            let movie_path = this.workspace.join("native.mp4");
            if let Some(native) = super::movie::Movie::open(&movie_path, r, bitrate) {
                this.native = Some(native);
                this.encoded = movie_path;
                return Ok(this);
            }
        }
        let mut cmd = command(&this.exe);
        cmd.args([
            "-probesize",
            "32",
            "-analyzeduration",
            "1",
            "-f",
            "rawvideo",
            "-video_size",
            &format!("{}x{}", r.w, r.h),
            "-pixel_format",
            if r.hdr { "p010le" } else { "rgba" },
            "-framerate",
            &r.fps.to_string(),
            "-i",
            "pipe:0",
            "-an",
            "-fps_mode",
            "passthrough",
        ]);
        let q = options.quality.clamp(1, 100) as u32;
        let color = if r.hdr {
            "setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc:range=limited"
        } else {
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=limited"
        };
        if options.format != RecordingFormat::Gif {
            cmd.args([
                "-bf",
                "0",
                "-use_editlist",
                "0",
                "-video_track_timescale",
                &super::timeline::TIMESCALE.to_string(),
                "-movflags",
                "+write_colr",
            ]);
            cmd.args([
                "-color_primaries",
                if r.hdr { "bt2020" } else { "bt709" },
                "-color_trc",
                if r.hdr { "smpte2084" } else { "bt709" },
                "-colorspace",
                if r.hdr { "bt2020nc" } else { "bt709" },
                "-color_range",
                "tv",
            ]);
        }
        match options.format {
            RecordingFormat::Mp4 => {
                let hw = hardware_available(&this.exe, r, options.quality);
                cmd.args(["-vf", color]);
                video_args(&mut cmd, r, options.quality, hw);
            }
            RecordingFormat::Avif => {
                let params = if r.hdr {
                    "lp=3:color-primaries=9:transfer-characteristics=16:matrix-coefficients=9"
                } else {
                    "lp=3:color-primaries=1:transfer-characteristics=1:matrix-coefficients=1"
                };
                let pix = if r.hdr { "yuv420p10le" } else { "yuv420p" };
                cmd.args([
                    "-vf",
                    &format!("{color},format={pix}"),
                    "-c:v",
                    "libsvtav1",
                    "-preset",
                    "9",
                    "-svtav1-params",
                    params,
                    "-crf",
                    &(55 - 41 * q / 100).to_string(),
                ]);
            }
            RecordingFormat::Gif => {
                let colors = 32 + 224 * q / 100;
                cmd.args(["-vf",&format!("split[a][b];[a]palettegen=stats_mode=single:max_colors={colors}:reserve_transparent=0[p];[b][p]paletteuse=new=1:dither=bayer:bayer_scale=3"),"-loop","0","-f","gif"]);
            }
        }
        let err = File::create(this.workspace.join("encode.log")).map_err(|e| e.to_string())?;
        let mut child = cmd
            .arg(&this.encoded)
            .stdin(Stdio::piped())
            .stderr(err)
            .spawn()
            .map_err(|e| e.to_string())?;
        this.writer = Some(FrameWriter::new(
            child.stdin.take().unwrap(),
            r.w as usize * r.h as usize * if r.hdr { 3 } else { 4 },
        ));
        this.process = Some(child);
        Ok(this)
    }

    fn failure(&self) -> String {
        let msg = fs::read_to_string(self.workspace.join("encode.log")).unwrap_or_default();
        let tail = msg
            .lines()
            .rev()
            .find(|s| !s.is_empty())
            .unwrap_or("FFmpeg failed");
        tail.chars().take(220).collect()
    }

    pub fn measured_rate(&self, second: u64) -> usize {
        self.timeline.measured_rate(second)
    }
    pub fn due(&self, time: std::time::Duration) -> bool {
        self.timeline.due(time)
    }
    pub fn video(&mut self, bytes: &[u8], time: std::time::Duration) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        if let Some(movie) = &mut self.native {
            return movie.submit(bytes, self.timeline.push(time));
        }
        self.writer
            .as_ref()
            .ok_or("Encoder closed")?
            .queue(bytes)
            .map_err(|_| self.failure())?;
        self.timeline.push(time);
        Ok(())
    }

    pub fn audio(
        &mut self,
        source: AudioSource,
        pcm: &[f32],
        elapsed: std::time::Duration,
    ) -> Result<(), String> {
        self.audio
            .iter_mut()
            .find(|track| track.source == source)
            .ok_or("Audio input disabled")?
            .write(pcm, elapsed)
    }

    fn finish_video(&mut self, elapsed: std::time::Duration) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        if let Some(movie) = self.native.take() {
            return movie.finish(self.timeline.end_slot(elapsed).map_err(|e| e.to_string())?);
        }
        let mut child = self.process.take().ok_or("Encoder not started")?;
        let drained = self.writer.take().is_some_and(FrameWriter::finish);
        if !child.wait().map_err(|e| e.to_string())?.success() || !drained {
            return Err(self.failure());
        }
        self.timeline
            .finish(&self.encoded, self.format, elapsed)
            .map_err(|e| e.to_string())?;
        if self.format == RecordingFormat::Avif {
            let dest = self.workspace.join("animation.avif");
            let result = command(&self.exe)
                .arg("-i")
                .arg(&self.encoded)
                .args(["-map", "0:v:0", "-c:v", "copy", "-loop", "0", "-f", "avif"])
                .arg(&dest)
                .output()
                .map_err(|e| e.to_string())?;
            if !result.status.success() {
                return Err(String::from_utf8_lossy(&result.stderr).into_owned());
            }
            self.encoded = dest;
        }
        Ok(())
    }

    pub fn finish(
        mut self,
        elapsed: std::time::Duration,
    ) -> Result<(PathBuf, Option<&'static str>), String> {
        self.finish_video(elapsed)?;
        let no_mic_data = self
            .audio
            .iter()
            .any(|t| t.source == AudioSource::Microphone && !t.received);
        if !self.audio.is_empty() {
            let final_path = self.workspace.join("sound.mp4");
            let mut cmd = command(&self.exe);
            cmd.arg("-i").arg(&self.encoded);
            let dual = self.audio.len() == 2;
            for track in self.audio.drain(..) {
                track.add_input(&mut cmd, &self.workspace)?;
            }
            cmd.args(["-map", "0:v:0"]);
            if dual {
                // Route narration to both speakers. Limit only peaks so a
                // silent system track does not halve the voice level.
                cmd.args(["-filter_complex",
                    "[2:a]pan=stereo|c0=c0|c1=c0[voice];[1:a][voice]amix=inputs=2:duration=longest:normalize=0,alimiter=limit=0.95:level=0:latency=1,apad[mix]",
                    "-map","[mix]"]);
            } else {
                cmd.args(["-map", "1:a:0", "-af", "apad"]);
            }
            cmd.args([
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-shortest",
                "-movflags",
                "+faststart+write_colr",
            ]);
            if self.hdr {
                cmd.args(["-tag:v", "hvc1"]);
            }
            let status = cmd.arg(&final_path).output().map_err(|e| e.to_string())?;
            if !status.status.success() {
                return Ok((
                    publish(&self.encoded, &self.destination)?,
                    Some("已保存 · 音频合并失败"),
                ));
            }
            self.encoded = final_path;
        }
        let path = publish(&self.encoded, &self.destination)?;
        Ok((path, no_mic_data.then_some("已保存 · 未收到麦克风声音")))
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if let Some(mut child) = self.process.take() {
            drop(child.stdin.take());
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(writer) = self.writer.take() {
            writer.finish();
        }
        #[cfg(target_os = "macos")]
        drop(self.native.take());
        self.audio.clear();
        let _ = fs::remove_dir_all(&self.workspace);
    }
}

#[test]
fn late_collision_keeps_both_files() {
    let dir = crate::settings::file(&std::env::temp_dir(), "video-name");
    std::fs::create_dir(&dir).unwrap();
    let dest = dir.join("录制 甲.mp4");
    let src = dir.join("capture.tmp");
    fs::write(&src, b"video").unwrap();
    fs::write(&dest, b"existing").unwrap();
    let final_path = publish(&src, &dest).unwrap();
    assert_eq!(final_path, dir.join("录制 甲_1.mp4"));
    assert_eq!(fs::read(&dest).unwrap(), b"existing");
    assert_eq!(fs::read(&final_path).unwrap(), b"video");
    fs::remove_dir_all(dir).unwrap();
}
