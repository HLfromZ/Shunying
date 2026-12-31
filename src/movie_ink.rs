//! The UI publishes document revisions. The encoder never captures controls,
//! and only composites changed content onto the most recent clean frame.
use crate::{
    editor::Layer,
    scene::{Scene, inverse_pq, linear, pq_word, to_srgb},
};
use cpui_render::{Color, Rect, Renderer};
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
fn put(buf: &mut [u8], idx: usize, value: f32) {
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
            let r = y + 1.4746 * cr;
            let b = y + 1.8814 * cb;
            let g = (y - 0.2627 * r - 0.0593 * b) / 0.678;
            to_srgb([r, g, b].map(inverse_pq))
        })
        .collect();
    Scene {
        w: region.w,
        h: region.h,
        pixels,
    }
}
fn stamp(pixel: u32) -> [f32; 4] {
    let alpha = (pixel >> 24) as f32 / 255.;
    if alpha == 0. {
        return [0.; 4];
    }
    let [r, g, b] = [16, 8, 0].map(|k| linear((((pixel >> k) & 255) as f32 / alpha).round() as u8));
    let [r, g, b] = crate::scene::rec2020([r, g, b]).map(|v| pq_word(v) as f32 / 65535.);
    let y = 0.2627 * r + 0.678 * g + 0.0593 * b;
    [
        alpha,
        64. + 876. * y,
        512. + 448. * (b - y) / 0.9407,
        512. + 448. * (r - y) / 0.7373,
    ]
}
fn mix(frame: &mut [u8], pixels: &[u32], w: usize, h: usize, hdr: bool) {
    if !hdr {
        frame
            .par_chunks_exact_mut(w * 4)
            .zip(pixels.par_chunks_exact(w))
            .for_each(|(row, src)| {
                for (p, &ink) in row.as_chunks_mut::<4>().0.iter_mut().zip(src) {
                    if ink == 0 {
                        continue;
                    }
                    let keep = 255 - (ink >> 24);
                    for (v, shift) in p.iter_mut().zip([16, 8, 0]) {
                        *v =
                            (((ink >> shift) & 255) + (*v as u32 * keep + 127) / 255).min(255) as u8
                    }
                }
            });
        return;
    }
    let (y, uv) = frame.split_at_mut(w * h * 2);
    y.par_chunks_exact_mut(4 * w)
        .zip(uv.par_chunks_exact_mut(2 * w))
        .zip(pixels.par_chunks_exact(2 * w))
        .for_each(|((luma, chroma), paint)| {
            let mut last = 0;
            let mut color = [0.; 4];
            for i in (0..w).step_by(2) {
                if paint[i] | paint[i + 1] | paint[w + i] | paint[w + i + 1] == 0 {
                    continue;
                }
                let (mut u, mut v, mut alpha) = (0., 0., 0.);
                for index in [i, i + 1, w + i, w + i + 1] {
                    let px = paint[index];
                    if px == 0 {
                        continue;
                    }
                    if px != last {
                        color = stamp(px);
                        last = px
                    }
                    let [a, target, cb, cr] = color;
                    let old = code(luma, index);
                    put(luma, index, old + (target - old) * a);
                    u += a * cb;
                    v += a * cr;
                    alpha += a;
                }
                for (k, total) in [(i, u), (i + 1, v)] {
                    let old = code(chroma, k);
                    put(chroma, k, old + (total - old * alpha) * 0.25);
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
    visible: bool,
    renderer: Option<Renderer>,
    paint: Vec<u32>,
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
            visible: false,
            renderer: None,
            paint: vec![],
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
            self.visible = false;
            self.version = doc.revision;
            self.paint.clear();
            return Ok(base);
        }
        if self.version != doc.revision || self.fading || doc.needs_mask() || !self.visible {
            let (w, h) = (self.w as f32, self.h as f32);
            if self.renderer.is_none() {
                self.renderer = Some(
                    Renderer::offscreen(1., 1., 1., Color::hex(0)).map_err(|e| e.to_string())?,
                )
            }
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
            self.paint = self
                .renderer
                .as_mut()
                .unwrap()
                .draw_transparent(w, h, |f| {
                    doc.draw(f, Rect::new(0., 0., w, h), 1., (0., 0.), now, false)
                })
                .pixels;
            self.version = doc.revision;
            self.visible = true;
        }
        self.output.resize(base.len(), 0);
        self.output.copy_from_slice(base);
        mix(
            &mut self.output,
            &self.paint,
            self.w as usize,
            self.h as usize,
            self.hdr,
        );
        Ok(&self.output)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_marked_luma_changes() {
        for hdr in [true, false] {
            let mut buf = vec![12; 16 * if hdr { 3 } else { 4 }];
            let src = buf.clone();
            let mut mark = vec![0; 16];
            mark[3] = 0xffff0000;
            mix(&mut buf, &mark, 4, 4, hdr);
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
