//! The selected portal session follows the selection into scrolling or recording.
//! No screen source is opened at login or while the app is idle.
use crate::{
    desktop::Screen,
    scene::{self, Area, Pixel, Scene},
};
use rayon::prelude::*;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    ptr::NonNull,
};

#[repr(C)]
#[derive(Default)]
struct Frame {
    w: u32,
    h: u32,
    format: u32,
    transfer: u32,
    bt2020: u32,
    time: u64,
    bytes: *const u8,
    len: usize,
}
unsafe extern "C" {
    fn sy_cast_open(
        cursor: bool,
        token: *const c_char,
        area: *mut i32,
        updated: *mut c_char,
        max: usize,
        msg: *mut c_char,
        len: usize,
    ) -> *mut c_void;
    fn sy_cast_close(handle: *mut c_void);
    fn sy_cast_active(handle: *mut c_void, on: bool) -> bool;
    fn sy_cast_read(handle: *mut c_void, out: *mut Frame, ms: i32) -> i32;
}

pub struct Source {
    ptr: NonNull<c_void>,
    cursor: bool,
    geometry: [i32; 4],
    size: Option<(u32, u32)>,
    pub hdr: bool,
    last: Frame,
    first: bool,
}
// The worker and UI transfer exclusive ownership. Native access is synchronized
// with the PipeWire thread and portal operations run on the GLib owner thread.
unsafe impl Send for Source {}
impl Drop for Source {
    fn drop(&mut self) {
        unsafe { sy_cast_close(self.ptr.as_ptr()) }
    }
}

fn restore_path(cursor: bool) -> std::path::PathBuf {
    crate::settings::profile().join(if cursor {
        "screen-cursor.token"
    } else {
        "screen.token"
    })
}
pub fn forget_screen() {
    for cursor in [false, true] {
        let _ = std::fs::remove_file(restore_path(cursor));
    }
}
impl Source {
    fn open(cursor: bool) -> Result<Self, String> {
        let path = restore_path(cursor);
        let token = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| CString::new(t).ok());
        let mut next = [0i8; 4096];
        let mut error = [0i8; 1024];
        let mut geometry = [0i32; 4];
        let raw = unsafe {
            sy_cast_open(
                cursor,
                token.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
                geometry.as_mut_ptr(),
                next.as_mut_ptr(),
                next.len(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        let Some(ptr) = NonNull::new(raw) else {
            let msg = unsafe { CStr::from_ptr(error.as_ptr()) }.to_string_lossy();
            return Err(format!("无法共享屏幕 · {msg}"));
        };
        let updated = unsafe { CStr::from_ptr(next.as_ptr()) }.to_bytes();
        if !updated.is_empty() {
            use std::{io::Write, os::unix::fs::OpenOptionsExt};
            let tmp = crate::settings::file(&crate::settings::profile(), "token");
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(&tmp)
                && f.write_all(updated)
                    .and_then(|_| std::fs::rename(&tmp, &path))
                    .is_err()
            {
                let _ = std::fs::remove_file(tmp);
            }
        } else if token.is_some() {
            let _ = std::fs::remove_file(path);
        }
        Ok(Self {
            ptr,
            cursor,
            geometry,
            size: None,
            hdr: false,
            last: Frame::default(),
            first: false,
        })
    }
    fn set_active(&self, active: bool) -> Result<(), String> {
        if unsafe { sy_cast_active(self.ptr.as_ptr(), active) } {
            Ok(())
        } else {
            Err("桌面共享已结束".into())
        }
    }
    pub fn resume(
        slot: &mut Option<Self>,
        screen: Screen,
        cursor: bool,
    ) -> Result<&mut Self, String> {
        if let Some(s) = slot
            && s.cursor == cursor
        {
            s.set_active(true)?;
        } else {
            *slot = None;
            *slot = Some(Self::open(cursor)?);
        }
        let s = slot.as_mut().unwrap();
        if s.size.is_none() {
            s.size = Some((screen.w, screen.h));
        }
        Ok(s)
    }
    pub fn video_source(slot: Option<Self>, cursor: bool) -> Result<Self, String> {
        let mut src = match slot {
            Some(s) if s.cursor == cursor => {
                s.set_active(true)?;
                s
            }
            other => {
                drop(other);
                Self::open(cursor)?
            }
        };
        let first = src.read(5000)?.ok_or("PipeWire 没有返回画面")?;
        src.hdr = first.hdr();
        src.first = true;
        Ok(src)
    }
    fn read(&mut self, ms: i32) -> Result<Option<&Frame>, String> {
        if std::mem::take(&mut self.first) {
            return Ok(Some(&self.last));
        }
        let mut frame = Frame::default();
        match unsafe { sy_cast_read(self.ptr.as_ptr(), &mut frame, ms) } {
            0 => Ok(None),
            1 => {
                let new = (frame.w, frame.h);
                if self.size.is_some_and(|v| v != new) {
                    return Err("共享区域尺寸变化，请重新选择".into());
                }
                frame.rows(Area::all(frame.w, frame.h))?;
                self.size = Some(new);
                self.last = frame;
                Ok(Some(&self.last))
            }
            _ => Err("屏幕共享已结束".into()),
        }
    }
    pub fn snapshot(&mut self, area: Area, ms: i32) -> Result<Option<Scene>, String> {
        self.read(ms)?.map(|v| v.image(area)).transpose()
    }
    pub fn video(
        &mut self,
        r: crate::media::Region,
        dst: &mut [u8],
        ms: u32,
    ) -> Result<Option<u64>, String> {
        let Some(frame) = self.read(ms as i32)? else {
            return Ok(None);
        };
        let area = Area {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        };
        frame.pack(area, dst, r.hdr)?;
        Ok(Some(frame.time))
    }
}

pub fn freeze(screens: &[Screen], cursor: bool) -> Result<(Screen, Scene, Source), String> {
    let began = std::time::Instant::now();
    let mut src = Source::open(cursor)?;
    // Some compositors include the closing chooser in the first buffer.
    // Only wait for that transition after an interactive grant.
    if began.elapsed() > std::time::Duration::from_millis(400) {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    src.read(5000)?
        .ok_or("没有收到画面，请检查 PipeWire 及屏幕共享权限")?;
    src.set_active(false)?;
    let first = &src.last;
    let [x, y, lw, lh] = src.geometry;
    let mut s = screens
        .iter()
        .find(|s| s.left == x && s.top == y)
        .copied()
        .or_else(|| screens.first().copied())
        .ok_or("找不到显示器")?;
    if lw > 0 && lh > 0 && (s.w, s.h) != (first.w, first.h) {
        s.scale = (first.w as f32 / lw as f32).max(1.);
    }
    s.w = first.w;
    s.h = first.h;
    src.hdr = first.hdr();
    s.range = if src.hdr { 4. } else { 1. };
    crate::studio::trace(format!(
        "PipeWire {}x{} format={} transfer={} hdr={}",
        s.w, s.h, first.format, first.transfer, src.hdr
    ));
    Ok((s, first.image(Area::all(s.w, s.h))?, src))
}
pub fn grab(s: Screen, cursor: bool, a: Area) -> Result<Scene, String> {
    let (_, image, _) = freeze(&[s], cursor)?;
    if a == Area::all(s.w, s.h) {
        Ok(image)
    } else {
        image.crop(a)
    }
}

// Keep one source for live privacy filters. A denial is remembered until the
// last mask is cleared so it cannot cause repeated system prompts.
pub type MaskInput = std::sync::Arc<std::sync::Mutex<Option<Result<Source, String>>>>;
pub fn mask_snapshot(input: &MaskInput, screen: Screen, area: Area) -> Result<Scene, String> {
    let mut current = input.lock().map_err(|_| "遮挡采集已结束")?;
    let src = current
        .get_or_insert_with(|| Source::open(false))
        .as_mut()
        .map_err(|e| e.clone())?;
    if src.size.is_none() {
        src.size = Some((screen.w, screen.h))
    }
    src.snapshot(area, 120)?.ok_or_else(|| "等待新画面".into())
}

impl Frame {
    fn hdr(&self) -> bool {
        self.transfer == 1 || self.transfer == 3 || (self.transfer == 2 && self.format == 5)
    }
    fn bpp(&self) -> usize {
        if self.format == 5 { 8 } else { 4 }
    }
    fn pixel(&self, v: &[u8]) -> Pixel {
        let mut rgb = match self.format {
            5 => {
                std::array::from_fn(|i| half::f16::from_le_bytes([v[2 * i], v[2 * i + 1]]).to_f32())
            }
            3 | 4 => {
                let word = u32::from_le_bytes(v[..4].try_into().unwrap());
                let bits = |n: u32| ((word >> n) & 1023) as f32 / 1023.;
                if self.format == 3 {
                    [bits(20), bits(10), bits(0)]
                } else {
                    [bits(0), bits(10), bits(20)]
                }
            }
            _ => {
                let codes = if self.format == 1 {
                    [v[2], v[1], v[0]]
                } else {
                    [v[0], v[1], v[2]]
                };
                if self.transfer == 0 && self.bt2020 == 0 {
                    return codes.map(scene::linear);
                }
                codes.map(|c| c as f32 / 255.)
            }
        };
        rgb = rgb.map(|c| match self.transfer {
            1 => scene::inverse_pq(c),
            2 => {
                if c.is_finite() {
                    c
                } else {
                    0.
                }
            }
            3 => {
                if c <= 0.5 {
                    c * c / 3.
                } else {
                    (((c - 0.5599107) / 0.17883277).exp() + 0.28466892) / 12.
                }
            }
            _ => {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            }
        });
        if self.transfer == 3 {
            let y = (0.2627 * rgb[0] + 0.678 * rgb[1] + 0.0593 * rgb[2]).max(0.);
            let gain = 1000. / 203. * y.powf(0.2);
            rgb = rgb.map(|c| c * gain);
        }
        if self.bt2020 != 0 {
            scene::to_srgb(rgb)
        } else {
            rgb
        }
    }
    fn rows(&self, a: Area) -> Result<(&[u8], usize), String> {
        if self.bytes.is_null()
            || !(1..=5).contains(&self.format)
            || (self.w as usize * self.bpp()).checked_mul(self.h as usize) != Some(self.len)
            || self.len > isize::MAX as usize
        {
            return Err("PipeWire 画面格式无效".into());
        }
        if !a.valid(self.w, self.h) {
            return Err("区域超出所选屏幕".into());
        }
        let stride = self.w as usize * self.bpp();
        // The consumer owns the front buffer until the next read. The
        // PipeWire callback writes the other buffer, even during conversion.
        let data = unsafe { std::slice::from_raw_parts(self.bytes, self.len) };
        Ok((&data[a.y as usize * stride..], stride))
    }
    fn image(&self, a: Area) -> Result<Scene, String> {
        let (data, stride) = self.rows(a)?;
        if self.format == 5 && self.transfer == 2 && self.bt2020 == 0 {
            return Scene::from_fp16(Area { y: 0, ..a }, stride, data, 1.);
        }
        let b = self.bpp();
        let pixels = data
            .par_chunks_exact(stride)
            .take(a.h as usize)
            .flat_map_iter(|row| {
                row[a.x as usize * b..]
                    .chunks_exact(b)
                    .take(a.w as usize)
                    .map(|p| self.pixel(p))
            })
            .collect();
        Ok(Scene {
            w: a.w,
            h: a.h,
            pixels,
        })
    }
    fn pack(&self, a: Area, dst: &mut [u8], hdr: bool) -> Result<(), String> {
        let (data, stride) = self.rows(a)?;
        let b = self.bpp();
        let w = a.w as usize;
        if (hdr && ((a.w | a.h) & 1 != 0))
            || dst.len() != w * a.h as usize * if hdr { 3 } else { 4 }
        {
            return Err("录屏缓冲区尺寸不匹配".into());
        }
        if !hdr {
            dst.par_chunks_exact_mut(w * 4)
                .zip(data.par_chunks_exact(stride))
                .for_each(|(out, row)| {
                    for (px, v) in out
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(row[a.x as usize * b..].chunks_exact(b))
                    {
                        let [r, g, b] = match (self.format, self.transfer, self.bt2020) {
                            (1, 0, 0) => [v[2], v[1], v[0]],
                            (2, 0, 0) => [v[0], v[1], v[2]],
                            _ => self.pixel(v).map(scene::srgb),
                        };
                        *px = [r, g, b, 255];
                    }
                });
            return Ok(());
        }
        let (y, uv) = dst.split_at_mut(w * a.h as usize * 2);
        y.par_chunks_exact_mut(w * 4)
            .zip(uv.par_chunks_exact_mut(w * 2))
            .enumerate()
            .for_each(|(i, (ys, uv))| {
                for x in (0..w).step_by(2) {
                    let (mut u, mut v) = (0., 0.);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let at = (i * 2 + dy) * stride + (a.x as usize + x + dx) * b;
                        let [l, cb, cr] = crate::movie_ink::video_codes(self.pixel(&data[at..]));
                        crate::movie_ink::put(ys, dy * w + x + dx, l);
                        u += cb;
                        v += cr;
                    }
                    crate::movie_ink::put(uv, x, u * 0.25);
                    crate::movie_ink::put(uv, x + 1, v * 0.25);
                }
            });
        Ok(())
    }
}
// Worker threads only read the immutable front buffer during a scoped conversion.
unsafe impl Sync for Frame {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgra_crops_use_full_stride_and_validate_buffers() {
        let mut bytes = [0u8; 4 * 4 * 3];
        bytes[24..28].copy_from_slice(&[64, 128, 255, 0]);
        let mut frame = Frame {
            w: 4,
            h: 3,
            format: 1,
            bytes: bytes.as_ptr(),
            len: bytes.len(),
            ..Default::default()
        };
        let crop = Area {
            x: 2,
            y: 1,
            w: 2,
            h: 2,
        };
        assert_eq!(
            frame.image(crop).unwrap().pixels[0].map(scene::srgb),
            [255, 128, 64]
        );
        let mut rgba = [0u8; 16];
        frame.pack(crop, &mut rgba, false).unwrap();
        assert_eq!(&rgba[..4], &[255, 128, 64, 255]);
        assert_eq!(&rgba[8..12], &[0, 0, 0, 255]);
        assert!(frame.pack(crop, &mut rgba[..8], true).is_err());
        assert!(frame.pack(Area::all(3, 2), &mut [0; 18], true).is_err());
        assert!(frame.image(Area { x: 3, ..crop }).is_err());
        frame.len -= 1;
        assert!(frame.image(crop).is_err());
    }

    #[test]
    fn rec2020_pq_highlights_survive_capture_and_p010() {
        let level = (scene::pq(3.) * 1023.).round() as u32;
        let bytes = ((level << 20) | (level << 10) | level)
            .to_le_bytes()
            .repeat(4);
        let frame = Frame {
            w: 2,
            h: 2,
            format: 3,
            transfer: 1,
            bt2020: 1,
            bytes: bytes.as_ptr(),
            len: bytes.len(),
            ..Default::default()
        };
        let area = Area::all(2, 2);
        assert!(frame.hdr());
        assert!(
            frame
                .image(area)
                .unwrap()
                .pixels
                .iter()
                .flatten()
                .all(|v| (*v - 3.).abs() < 0.03)
        );
        let mut dst = [0; 12];
        frame.pack(area, &mut dst, true).unwrap();
        let codes = dst
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| u16::from_le_bytes(*v) >> 6)
            .collect::<Vec<_>>();
        assert!(
            codes[..4]
                .iter()
                .all(|&v| v.abs_diff((64. + 876. * scene::pq(3.)).round() as u16) <= 1)
        );
        assert_eq!(&codes[4..], &[512, 512]);
    }

    #[test]
    fn float_and_hlg_require_explicit_transfer() {
        let bytes = half::f16::from_f32(2.5).to_le_bytes().repeat(4);
        let mut frame = Frame {
            w: 1,
            h: 1,
            format: 5,
            transfer: 2,
            bytes: bytes.as_ptr(),
            len: bytes.len(),
            ..Default::default()
        };
        assert_eq!(frame.image(Area::all(1, 1)).unwrap().pixels[0], [2.5; 3]);
        frame.format = 4;
        frame.transfer = 0;
        assert!(!frame.hdr());
        frame.transfer = 3;
        assert!(frame.hdr());
        assert!((frame.pixel(&[255; 4])[1] - 1000. / 203.).abs() < 0.01);
    }
}
