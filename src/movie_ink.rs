//! The UI publishes document revisions. The encoder never captures controls,
//! and only composites changed content onto the most recent clean frame.
use crate::{
    editor::{Layer, hdr::Plane},
    scene::{Scene, inverse_pq, linear, pq_word, to_srgb},
};
use cpui_render::Rect;
use rayon::prelude::*;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Default)]
pub struct Feed {
    state: Arc<Mutex<Option<Arc<Layer>>>>,
    pub fps: Arc<AtomicUsize>,
    pub wake: Option<cpui::Waker>,
}
impl Feed {
    pub fn post(&self, layer: &Layer) {
        *self.state.lock().unwrap() = Some(Arc::new(layer.clone()))
    }
    fn latest(&self) -> Option<Arc<Layer>> {
        self.state.lock().unwrap().clone()
    }
    pub fn rate(&self) -> usize {
        self.fps.load(Ordering::Relaxed)
    }
}
fn code(buf: &[u8], idx: usize) -> f32 {
    (u16::from_le_bytes([buf[2 * idx], buf[2 * idx + 1]]) >> 6) as f32
}
pub(crate) fn put(buf: &mut [u8], idx: usize, value: f32) {
    buf[2 * idx..2 * idx + 2]
        .copy_from_slice(&((value.round().clamp(0., 1023.) as u16) << 6).to_le_bytes())
}
fn decoded(buf: &[u8], w: u32, h: u32, hdr: bool, region: crate::scene::Area) -> Scene {
    let n = (w * h) as usize;
    let stride = w as usize;
    let pixels = (0..region.w as usize * region.h as usize)
        .into_par_iter()
        .map(|index| {
            let i = (region.y as usize + index / region.w as usize) * stride
                + region.x as usize
                + index % region.w as usize;
            if !hdr {
                return [
                    linear(buf[i * 4]),
                    linear(buf[i * 4 + 1]),
                    linear(buf[i * 4 + 2]),
                ];
            }
            let uv = n + (i / stride / 2) * stride + (i % stride / 2) * 2;
            let y = (code(buf, i) - 64.) / 876.;
            let cb = (code(buf, uv) - 512.) / 896.;
            let cr = (code(buf, uv + 1) - 512.) / 896.;
            source_rgb(y, cb, cr)
        })
        .collect();
    Scene {
        w: region.w,
        h: region.h,
        pixels,
    }
}
fn source_rgb(y: f32, cb: f32, cr: f32) -> [f32; 3] {
    let r = y + 1.4746 * cr;
    let b = y + 1.8814 * cb;
    let g = (y - 0.2627 * r - 0.0593 * b) / 0.678;
    to_srgb([r, g, b].map(inverse_pq))
}
pub(crate) fn video_codes(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = crate::scene::rec2020(rgb).map(|v| pq_word(v) as f32 / 65535.);
    let y = 0.2627 * r + 0.678 * g + 0.0593 * b;
    [
        64. + 876. * y,
        512. + 448. * (b - y) / 0.9407,
        512. + 448. * (r - y) / 0.7373,
    ]
}

// P010 shares chroma between four pixels. Blend covered pixels in linear
// light, then update the shared chroma without changing uncovered luma.
fn mix_linear(frame: &mut [u8], plane: &Plane, w: usize, h: usize, hdr: bool) {
    let a = plane.area;
    if plane.pixels.is_empty() {
        return;
    }
    let (left, top) = (a.x as usize, a.y as usize);
    let (right, bottom) = (left + a.w as usize, top + a.h as usize);
    if !hdr {
        frame
            .par_chunks_exact_mut(w * 4)
            .skip(top)
            .zip(plane.pixels.par_chunks_exact(a.w as usize))
            .for_each(|(row, src)| {
                for (pixel, ink) in row[4 * left..].as_chunks_mut::<4>().0.iter_mut().zip(src) {
                    if ink[3] == 0. {
                        continue;
                    }
                    for i in 0..3 {
                        pixel[i] = crate::scene::srgb(ink[i] + linear(pixel[i]) * (1. - ink[3]));
                    }
                }
            });
        return;
    }
    let (luma, chroma) = frame.split_at_mut(w * h * 2);
    luma.par_chunks_exact_mut(4 * w)
        .zip(chroma.par_chunks_exact_mut(2 * w))
        .enumerate()
        .take(bottom.div_ceil(2))
        .skip(top / 2)
        .for_each(|(pair, (y, uv))| {
            let mut cached = None;
            for x in (left & !1..right).step_by(2) {
                let mut n = 0;
                let mut sum = [0.; 2];
                for (row, col) in [(0, x), (0, x + 1), (1, x), (1, x + 1)] {
                    let line = pair * 2 + row;
                    if !(left..right).contains(&col) || !(top..bottom).contains(&line) {
                        continue;
                    }
                    let ink = plane.pixels[(line - top) * a.w as usize + col - left];
                    if ink[3] == 0. {
                        continue;
                    }
                    let i = row * w + col;
                    let [l, u, v] = if ink[3] >= 1. {
                        match cached {
                            Some((prev, values)) if prev == ink => values,
                            _ => {
                                let values = video_codes([ink[0], ink[1], ink[2]]);
                                cached = Some((ink, values));
                                values
                            }
                        }
                    } else {
                        let bg = source_rgb(
                            (code(y, i) - 64.) / 876.,
                            (code(uv, x) - 512.) / 896.,
                            (code(uv, x + 1) - 512.) / 896.,
                        );
                        video_codes(std::array::from_fn(|c| ink[c] + bg[c] * (1. - ink[3])))
                    };
                    put(y, i, l);
                    sum[0] += u;
                    sum[1] += v;
                    n += 1;
                }
                if n > 0 {
                    for (c, total) in sum.into_iter().enumerate() {
                        let old = code(uv, x + c);
                        put(uv, x + c, (total + (4 - n) as f32 * old) * 0.25);
                    }
                }
            }
        });
}

pub struct Mixer {
    feed: Feed,
    w: u32,
    h: u32,
    hdr: bool,
    version: u64,
    paint: Option<Plane>,
    scratch: Vec<crate::scene::Pixel>,
    output: Vec<u8>,
    fading: bool,
}
impl Mixer {
    pub fn new(feed: Feed, w: u32, h: u32, hdr: bool) -> Self {
        Self {
            feed,
            w,
            h,
            hdr,
            version: 0,
            paint: None,
            scratch: vec![],
            output: vec![],
            fading: false,
        }
    }
    pub fn rate(&self, n: usize) {
        self.feed.fps.store(n, Ordering::Relaxed);
        if let Some(w) = &self.feed.wake {
            w.wake()
        }
    }
    pub fn changed(&self) -> bool {
        self.fading
            || self
                .feed
                .latest()
                .is_some_and(|v| v.revision != self.version)
    }
    pub fn render<'a>(&'a mut self, base: &'a [u8]) -> Result<&'a [u8], String> {
        let Some(doc) = self.feed.latest() else {
            return Ok(base);
        };
        let now = Instant::now();
        let has = doc.marks.iter().any(|m| m.alpha(now) > 0.);
        self.fading = doc.dynamic() && has;
        if !has {
            self.version = doc.revision;
            self.paint = None;
            return Ok(base);
        }
        if self.version != doc.revision || self.fading || doc.needs_mask() || self.paint.is_none() {
            let (w, h) = (self.w as f32, self.h as f32);
            let mut mask;
            let doc = if doc.needs_mask() {
                mask = (*doc).clone();
                mask.refresh_regions(
                    self.w,
                    self.h,
                    |a| Some(decoded(base, self.w, self.h, self.hdr, a)),
                    &mut self.scratch,
                );
                &mask
            } else {
                &*doc
            };
            let r = Rect::new(0., 0., w, h);
            self.paint = Some(doc.raster(r, r, 1., (0., 0.), now, None)?);
            self.version = doc.revision;
        }
        self.output.resize(base.len(), 0);
        self.output.copy_from_slice(base);
        if let Some(plane) = &self.paint {
            mix_linear(
                &mut self.output,
                plane,
                self.w as usize,
                self.h as usize,
                self.hdr,
            );
        }
        Ok(&self.output)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hdr_video_blends_fading_strokes_in_linear_light() {
        let area = crate::scene::Area::all(2, 2);
        let mut buf = [0u8; 12];
        for (ink, expected) in [([4., 4., 4., 1.], 4.), ([1., 1., 1., 0.5], 3.)] {
            mix_linear(
                &mut buf,
                &Plane {
                    area,
                    pixels: vec![ink; 4],
                },
                2,
                2,
                true,
            );
            let scene = decoded(&buf, 2, 2, true, area);
            assert!(
                scene
                    .pixels
                    .iter()
                    .flatten()
                    .all(|c| (c - expected).abs() < 0.03)
            );
        }
    }
    #[test]
    fn only_marked_luma_changes() {
        for hdr in [true, false] {
            let mut buf = vec![12; 16 * if hdr { 3 } else { 4 }];
            let src = buf.clone();
            let mark = Plane {
                area: crate::scene::Area {
                    x: 3,
                    y: 0,
                    w: 1,
                    h: 1,
                },
                pixels: vec![[1., 0., 0., 1.]],
            };
            mix_linear(&mut buf, &mark, 4, 4, hdr);
            assert_ne!(buf, src);
            if hdr {
                assert_eq!(&buf[0..6], &src[0..6]);
                assert_eq!(&buf[8..36], &src[8..36]);
                assert_eq!(&buf[40..], &src[40..]);
            } else {
                assert_eq!(&buf[12..16], &[255, 0, 0, 12]);
                assert_eq!(&buf[16..], &src[16..]);
            }
        }
    }
}

#[test]
fn region_decode_includes_correct_chroma_at_odd_offsets() {
    use crate::scene::Area;
    for hdr in [true, false] {
        let buf: Vec<u8> = (0..16 * 12 * if hdr { 3 } else { 4 })
            .map(|n| (n * 47) as u8)
            .collect();
        let area = Area {
            x: 3,
            y: 1,
            w: 9,
            h: 7,
        };
        let full = decoded(&buf, 16, 12, hdr, Area::all(16, 12));
        assert_eq!(
            decoded(&buf, 16, 12, hdr, area).pixels,
            full.crop(area).unwrap().pixels
        );
    }
}
