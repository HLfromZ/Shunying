//! CPUI supplies coverage for each mark. Apply its gain in linear light before
//! compositing, so overlapping marks can have different brightness levels.
#[cfg(not(target_os = "linux"))]
use super::rect;
use super::{Area, Editor, Layer, Mark, P, Scene, Tool, project};
use crate::scene::{GAP, linear};
use cpui_render::{Color, Rect, Renderer};
use rayon::prelude::*;
use std::{cell::RefCell, time::Instant};

thread_local! {
    static PAINTER:RefCell<Option<Renderer>>=const{RefCell::new(None)};
}

pub(crate) struct Plane {
    pub area: Area,
    // Linear sRGB, premultiplied. Reference white is 1, not the upper bound.
    pub pixels: Vec<[f32; 4]>,
}

impl Plane {
    fn new(area: Area) -> Result<Self, String> {
        let n = area.w as usize * area.h as usize;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(n).map_err(|_| "标注区域过大")?;
        pixels.resize(n, [0.; 4]);
        Ok(Self { area, pixels })
    }
    fn over(&mut self, bounds: Area, coverage: &[u32], gain: f32, patch: Option<(&Scene, P, f32)>) {
        let stride = self.area.w as usize;
        let x = (bounds.x - self.area.x) as usize;
        let y = (bounds.y - self.area.y) as usize;
        let w = bounds.w as usize;
        self.pixels[y * stride..]
            .par_chunks_exact_mut(stride)
            .zip(coverage.par_chunks_exact(w))
            .enumerate()
            .for_each(|(row, (dst, src))| {
                let mut last = 0;
                let mut color = [0.; 4];
                for (col, (&pixel, to)) in src.iter().zip(&mut dst[x..x + w]).enumerate() {
                    if pixel >> 24 == 0 {
                        continue;
                    }
                    if let Some((img, (ox, oy), zoom)) = patch {
                        let a = (pixel >> 24) as f32 / 255.;
                        let x = (((col as f32 + 0.5 - ox) / zoom) as u32).min(img.w - 1);
                        let y = (((row as f32 + 0.5 - oy) / zoom) as u32).min(img.h - 1);
                        let [r, g, b] = img.pixels[(y * img.w + x) as usize];
                        if [r, g, b] == GAP {
                            continue;
                        }
                        color = [r * a, g * a, b * a, a];
                    } else if pixel != last {
                        let a = (pixel >> 24) as f32 / 255.;
                        let [r, g, b] = [16, 8, 0].map(|shift| {
                            let code = (((pixel >> shift) & 255) as f32 / a).round() as u8;
                            linear(code) * gain * a
                        });
                        color = [r, g, b, a];
                        last = pixel;
                    }
                    let keep = 1. - color[3];
                    for i in 0..4 {
                        to[i] = color[i] + to[i] * keep
                    }
                }
            });
    }

    pub fn apply(&self, out: &mut Scene) {
        let a = self.area;
        if a.w == 0 {
            return;
        }
        let x = a.x as usize;
        out.pixels
            .par_chunks_exact_mut(out.w as usize)
            .skip(a.y as usize)
            .zip(self.pixels.par_chunks_exact(a.w as usize))
            .for_each(|(row, paint)| {
                for (pixel, ink) in row[x..].iter_mut().zip(paint) {
                    if ink[3] == 0. {
                        continue;
                    }
                    if *pixel == GAP {
                        *pixel = [1.; 3]
                    }
                    for i in 0..3 {
                        pixel[i] = ink[i] + pixel[i] * (1. - ink[3]);
                    }
                }
            });
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(
        x,
        y,
        (a.x + a.w).max(b.x + b.w) - x,
        (a.y + a.h).max(b.y + b.h) - y,
    )
}

fn enclosing(r: Rect) -> Area {
    let x = r.x.floor() as u32;
    let y = r.y.floor() as u32;
    Area {
        x,
        y,
        w: ((r.x + r.w).ceil() as u32).saturating_sub(x),
        h: ((r.y + r.h).ceil() as u32).saturating_sub(y),
    }
}

impl Mark {
    fn gain(&self) -> f32 {
        if self.mask() || self.kind == Tool::Light {
            1.
        } else {
            self.style.brightness as f32 / 100.
        }
    }
    fn extent(&self, clip: Rect, k: f32, origin: P) -> Rect {
        if self.tiled() || self.kind == Tool::Light {
            return clip;
        }
        let mut r = project(self.bounds(), k, origin);
        let w = self.width * k;
        let pad = match self.kind {
            Tool::Text | Tool::Stamp => {
                // Font fallback can be wider than the approximate hit box.
                r.w = (clip.x + clip.w - r.x).max(0.);
                self.style.size * self.scale * k * 0.4 + 6.
            }
            Tool::Arrow => 4. * w + 10.,
            Tool::Marker => 3. * w + 3.,
            Tool::Line if self.path() => {
                for (x, y) in self.line_points() {
                    r = union(r, Rect::new(x * k + origin.0, y * k + origin.1, 1., 1.))
                }
                w + 3.
            }
            _ => w + 3.,
        };
        Rect::new(r.x - pad, r.y - pad, r.w + 2. * pad, r.h + 2. * pad).intersect(clip)
    }
}

impl Layer {
    pub fn has_adjusted_ink(&self) -> bool {
        self.marks.iter().any(|m| m.gain() != 1.)
    }

    pub fn raster(
        &self,
        canvas: Rect,
        viewport: Rect,
        k: f32,
        origin: P,
        now: Instant,
        pending: Option<&Mark>,
    ) -> Result<Plane, String> {
        let clip = canvas.intersect(viewport);
        let marks: Vec<_> = self
            .marks
            .iter()
            .chain(pending)
            .filter(|m| m.alpha(now) > 0.)
            .map(|m| (m, m.extent(clip, k, origin)))
            .filter(|(_, r)| r.w > 0. && r.h > 0.)
            .map(|(m, r)| (m, enclosing(r)))
            .collect();
        let outer = marks
            .iter()
            .map(|(_, r)| *r)
            .reduce(|a, b| {
                let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                Area {
                    x,
                    y,
                    w: (a.x + a.w).max(b.x + b.w) - x,
                    h: (a.y + a.h).max(b.y + b.h) - y,
                }
            })
            .unwrap_or(Area::all(0, 0));
        let mut plane = Plane::new(outer)?;
        if plane.pixels.is_empty() {
            return Ok(plane);
        }
        PAINTER.with_borrow_mut(|cache| -> Result<_, String> {
            if cache.is_none() {
                *cache = Some(
                    Renderer::offscreen(1., 1., 1., Color::hex(0)).map_err(|e| e.to_string())?,
                )
            }
            let renderer = cache.as_mut().unwrap();
            if marks.iter().any(|(m, _)| m.kind == Tool::Light) {
                let a = plane.area;
                let start = (origin.0 - a.x as f32, origin.1 - a.y as f32);
                let mask = renderer.draw_transparent(a.w as f32, a.h as f32, |f| {
                    self.shade(f, f.bounds(), k, start, now)
                });
                plane.over(a, &mask.pixels, 1., None);
            }
            for (mark, area) in marks {
                if mark.kind == Tool::Light {
                    continue;
                }
                let dx = area.x as f32;
                let dy = area.y as f32;
                let start = (origin.0 - dx, origin.1 - dy);
                let local = Rect::new(canvas.x - dx, canvas.y - dy, canvas.w, canvas.h);
                let mask = renderer.draw_transparent(area.w as f32, area.h as f32, |f| {
                    f.with_opacity(mark.alpha(now), |f| mark.paint(f, local, k, start))
                });
                // Only use the mask's coverage: the filtered source still has
                // its original linear highlights, unlike the SDR thumbnail.
                let patch = mark.patch.as_ref().map(|p| {
                    let bounds = project(mark.bounds(), k, start);
                    (&p.0, (bounds.x.max(start.0), bounds.y.max(start.1)), k)
                });
                plane.over(area, &mask.pixels, mark.gain(), patch);
            }
            Ok(plane)
        })
    }
}

#[derive(Default)]
pub(super) struct Preview {
    shown: bool,
    #[cfg(not(target_os = "linux"))]
    key: Option<(u64, Rect, Rect, f32)>,
    #[cfg(windows)]
    white: Option<f32>,
}

impl Editor {
    #[cfg(not(target_os = "linux"))]
    pub fn has_adjusted_ink(&self) -> bool {
        self.layer.has_adjusted_ink()
            || (self.pending_text.is_some() && self.style.brightness != 100)
    }
    pub fn native_ink(&self) -> bool {
        self.ink_preview.shown
    }
    pub fn reset_ink(&mut self) {
        self.ink_preview = Preview::default()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn sync_ink(&mut self, title: &str, size: P, scale: f32) {
        let pending = self
            .pending_text
            .filter(|_| !self.style.text.is_empty())
            .map(|p| self.mark(p));
        let active =
            self.layer.has_adjusted_ink() || pending.as_ref().is_some_and(|m| m.gain() != 1.);
        if !active && !self.ink_preview.shown {
            return;
        }
        let k = self.zoom * scale;
        let origin = (self.offset.0 * scale, self.offset.1 * scale);
        let view = Rect::new(0., 0., (size.0 * scale).round(), (size.1 * scale).round());
        let canvas = self.area.map(|a| project(rect(a), k, origin));
        let mut shown = false;
        if active && let Some(r) = canvas {
            let revision = if self.layer.needs_mask() || pending.is_some() {
                self.revision
            } else {
                self.layer.revision
            };
            let key = (revision, r, view, k);
            if !self.layer.dynamic() && self.ink_preview.key == Some(key) {
                return;
            }
            if let Ok(plane) =
                self.layer
                    .raster(r, view, k, origin, Instant::now(), pending.as_ref())
                && !plane.pixels.is_empty()
            {
                #[cfg(windows)]
                let white = *self
                    .ink_preview
                    .white
                    .get_or_insert_with(|| crate::desktop::ink_white(title));
                #[cfg(target_os = "macos")]
                let white = 1.;
                shown = crate::desktop::present_ink(title, Some(plane), white, self.live);
                self.ink_preview.key = Some(key);
            }
        }
        if !shown && self.ink_preview.shown {
            crate::desktop::present_ink(title, None, 1., self.live);
            self.ink_preview.key = None;
        }
        if shown != self.ink_preview.shown {
            crate::studio::trace(format!("ink layer {title} native={shown}"));
        }
        self.ink_preview.shown = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn page(base: f32) -> Editor {
        let mut e = Editor::new(
            Arc::new(Scene {
                w: 192,
                h: 96,
                pixels: vec![[base; 3]; 192 * 96],
            }),
            1.,
        );
        e.all();
        e
    }
    fn paint(e: &mut Editor, kind: Tool, gain: u16, start: P, end: P) {
        e.choose(kind);
        e.style.stroke = 0xffffff;
        e.style.inside = 0xffffff;
        e.style.fill = true;
        e.style.brightness = gain;
        e.pointer(start, true, false);
        e.pointer(end, false, true);
    }
    #[test]
    fn marks_add_headroom_to_sdr_and_roundtrip_in_all_image_formats() {
        let mut e = page(0.2);
        paint(&mut e, Tool::Box, 300, (16., 16.), (112., 80.));
        paint(&mut e, Tool::Oval, 200, (80., 8.), (160., 88.));
        let image = e.finish().unwrap();
        for (file, tolerance) in [
            (image.encode(100).unwrap(), 0.06),
            (image.png().unwrap(), 0.003),
            (image.clipboard_png().unwrap(), 0.003),
        ] {
            let decoded = Scene::decode(&file).unwrap();
            for (x, value) in [(48, 3.), (96, 2.), (128, 2.), (176, 0.2)] {
                let pixel = decoded.pixels[48 * 192 + x];
                assert!(
                    pixel.iter().all(|c| (c - value).abs() < tolerance),
                    "{pixel:?} at {x} expected {value}"
                );
            }
        }
    }
    #[test]
    fn brightness_respects_opacity_and_does_not_multiply_masked_hdr_pixels() {
        for kind in [Tool::Pixel, Tool::Blur] {
            let mut e = page(2.);
            paint(&mut e, kind, 300, (20., 12.), (100., 84.));
            paint(&mut e, Tool::Marker, 400, (32., 48.), (140., 48.));
            let out = e.finish().unwrap();
            let sample = |x: usize, y: usize| out.pixels[y * 192 + x][0];
            assert!((sample(60, 24) - 2.).abs() < 0.005);
            for x in [60, 120] {
                assert!((sample(x, 48) - 2.92).abs() < 0.02);
            }
            assert_eq!(sample(180, 48), 2.);
        }
    }
    #[test]
    fn sdr_caps_gain_without_changing_hdr_tool_preference() {
        let mut e = page(0.2);
        e.hdr_enabled = false;
        paint(&mut e, Tool::Arrow, 400, (15., 34.), (160., 34.));
        assert_eq!(e.style.brightness, 400);
        assert!(!e.layer.has_adjusted_ink());
        assert_eq!(e.finish().unwrap().pixels[34 * 192 + 60], [1.; 3]);
    }
}
