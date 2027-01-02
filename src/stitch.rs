//! Register successive views against the last accepted viewport. The anchor
//! is signed so a pan can reverse direction without discarding earlier rows.
use crate::scene::{Pixel, Scene};
use std::collections::HashMap;
const LIMIT: usize = 268_435_456;
fn light(p: Pixel) -> i32 {
    ((p[0] + 2. * p[1] + p[2]) * 40.).round() as i32
}
fn score(frame: &Scene, x: usize, y: usize) -> i32 {
    light(frame.pixels[y * frame.w as usize + x])
}
fn feature(s: &Scene, x: usize, y: usize) -> Option<u64> {
    let points = [
        (0, 0),
        (4, 0),
        (7, 0),
        (1, 2),
        (5, 3),
        (0, 5),
        (3, 6),
        (7, 7),
    ];
    let mut key = 0u64;
    let mut a = 255;
    let mut b = 0;
    for (dx, dy) in points {
        let n = score(s, x + dx, y + dy).clamp(0, 255);
        a = a.min(n);
        b = b.max(n);
        key = (key << 8) | n as u64;
    }
    (b - a > 12).then_some(key)
}
fn offset(old: &Scene, new: &Scene) -> Option<(i32, i32)> {
    let (w, h) = (old.w as usize, old.h as usize);
    if w < 24 || h < 24 {
        return None;
    }
    let mut anchors = HashMap::<u64, Option<(i32, i32)>>::new();
    let step = (w.min(h) / 56).clamp(4, 24);
    for y in (6..h - 10).step_by(step) {
        for x in (6..w - 10).step_by(step) {
            // Stagger both axes so a regular table cannot hide every
            // horizontal or vertical edge between adjacent sample rows.
            let dx = (y / step * 5 + x / step * 3) % step;
            let dy = (x / step * 7 + y / step * 3) % step;
            let (x, y) = (x + dx, y + dy);
            if x + 7 < w
                && y + 7 < h
                && let Some(k) = feature(old, x, y)
            {
                anchors
                    .entry(k)
                    .and_modify(|v| *v = None)
                    .or_insert(Some((x as i32, y as i32)));
            }
        }
    }
    let mut votes = HashMap::<(i32, i32), usize>::new();
    for y in 1..h - 8 {
        for x in 1..w - 8 {
            if let Some(key) = feature(new, x, y)
                && let Some(Some((a, b))) = anchors.get(&key)
            {
                *votes.entry((a - x as i32, b - y as i32)).or_default() += 1;
            }
        }
    }
    let mut ranked: Vec<_> = votes
        .into_iter()
        .filter(|(v, n)| *v != (0, 0) && *n >= 4)
        .collect();
    ranked.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let mut best = (0., None);
    for ((dx, dy), n) in ranked.into_iter().take(12) {
        let mut count = 0;
        let mut matched = 0;
        let mut moved = 0;
        for y in (2..h - 2).step_by(9) {
            for x in (2..w - 2).step_by(9) {
                let (ox, oy) = ((x as i32 + dx) as usize, (y as i32 + dy) as usize);
                if ox >= w || oy >= h {
                    continue;
                }
                let v = score(new, x, y);
                count += 1;
                if (score(old, ox, oy) - v).abs() < 5 {
                    matched += 1;
                    if (score(old, x, y) - v).abs() >= 5 {
                        moved += 1
                    }
                }
            }
        }
        if matched * 100 < count * 72 || moved < 5 || count * 81 < w * h / 9 {
            continue;
        }
        let confidence = (matched as f64 / count as f64) * (n as f64).sqrt();
        if confidence > best.0 {
            best = (confidence, Some((dx, dy)))
        }
    }
    // Flat cells can give identical fingerprints several pixels apart.
    // Jitter the verification lattice so its period cannot coincide with
    // the row height of the captured UI. Compare all three colour channels.
    let (bx, by) = best.1?;
    let mut minimum = f64::INFINITY;
    let mut motion = (bx, by);
    let mut samples = Vec::with_capacity(6500);
    let difference = |p: Pixel, q: Pixel| {
        ((p[0] - q[0]).abs() + (p[1] - q[1]).abs() + (p[2] - q[2]).abs()).min(0.5) as f64
    };
    // A toolbar shadow, blinking caret or changed cell must not make a
    // repeated pattern win by default. Score no movement on the same pixels.
    let mut stationary = 0.;
    let mut random = 37765u32;
    for _ in 0..8192 {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        let x = ((random as u64 * w as u64) >> 32) as i32;
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        let y = ((random as u64 * h as u64) >> 32) as i32;
        if x + bx >= 5 && y + by >= 5 && x + bx < w as i32 - 5 && y + by < h as i32 - 5 {
            let index = y as usize * w + x as usize;
            stationary += difference(new.pixels[index], old.pixels[index]);
            samples.push(((y + by) as usize * w + (x + bx) as usize, new.pixels[index]));
        }
    }
    if samples.len() < 48 {
        return Some((bx, by));
    }
    for y in -4i32..=4 {
        for x in -4i32..=4 {
            let delta = (y * w as i32 + x) as isize;
            let mut error = 0.;
            for &(index, p) in &samples {
                let q = old.pixels[index.wrapping_add_signed(delta)];
                error += difference(p, q);
                if error > minimum {
                    break;
                }
            }
            if error < minimum || (error == minimum && x == 0 && y == 0) {
                minimum = error;
                motion = (bx + x, by + y)
            }
        }
    }
    (motion != (0, 0) && minimum < stationary).then_some(motion)
}
pub struct Panorama {
    last: Scene,
    pub canvas: Scene,
    at: (u32, u32),
    pub accepted: usize,
    pub missed: usize,
}
impl Panorama {
    pub fn start(image: Scene) -> Self {
        Self {
            canvas: image.clone(),
            last: image,
            at: (0, 0),
            accepted: 1,
            missed: 0,
        }
    }
    pub fn add(&mut self, next: Scene) -> Result<bool, String> {
        if next.w != self.last.w || next.h != self.last.h {
            return Err("滚动时屏幕尺寸发生变化".into());
        }
        if next
            .pixels
            .iter()
            .zip(&self.last.pixels)
            .step_by(31)
            .all(|(&p, &q)| (light(p) - light(q)).abs() <= 1)
        {
            return Ok(false);
        }
        let Some((dx, dy)) = offset(&self.last, &next) else {
            self.missed += 1;
            return Ok(false);
        };
        let x = self.at.0 as i32 + dx;
        let y = self.at.1 as i32 + dy;
        crate::studio::trace(format!(
            "pan {}x{} shift {dx},{dy} at {x},{y}",
            next.w, next.h
        ));
        let left = x.min(0);
        let top = y.min(0);
        let w = ((x + next.w as i32).max(self.canvas.w as i32) - left) as u32;
        let h = ((y + next.h as i32).max(self.canvas.h as i32) - top) as u32;
        if w as usize * h as usize > LIMIT {
            return Err("长图过大，请分段保存".into());
        }
        if w != self.canvas.w || h != self.canvas.h {
            grow(&mut self.canvas, w, h, (-left) as usize, (-top) as usize)?;
        }
        self.at = ((x - left) as u32, (y - top) as u32);
        paste(&mut self.canvas, &next, self.at.0, self.at.1);
        self.last = next;
        self.accepted += 1;
        Ok(true)
    }
}
// Downward scroll normally just appends rows. For a larger stride or a
// changed origin move rows from the end, before filling the uncovered edges.
fn grow(canvas: &mut Scene, w: u32, h: u32, left: usize, top: usize) -> Result<(), String> {
    let (old_w, old_h) = (canvas.w as usize, canvas.h as usize);
    let width = w as usize;
    let len = width * h as usize;
    let pixels = &mut canvas.pixels;
    if len > pixels.capacity() {
        let capacity = (pixels.capacity() + pixels.capacity() / 4).clamp(len, LIMIT);
        pixels
            .try_reserve_exact(capacity - pixels.len())
            .map_err(|_| "长图内存不足，请分段保存")?;
    }
    pixels.resize(len, crate::scene::GAP);
    if width == old_w && top > 0 {
        pixels.copy_within(0..old_w * old_h, top * width);
    } else if width != old_w {
        for y in (0..old_h).rev() {
            let dst = (y + top) * width;
            pixels.copy_within(y * old_w..(y + 1) * old_w, dst + left);
            pixels[dst..dst + left].fill(crate::scene::GAP);
            pixels[dst + left + old_w..dst + width].fill(crate::scene::GAP);
        }
    }
    pixels[..top * width].fill(crate::scene::GAP);
    canvas.w = w;
    canvas.h = h;
    Ok(())
}
fn paste(dst: &mut Scene, src: &Scene, x: u32, y: u32) {
    for (i, row) in src.pixels.chunks_exact(src.w as usize).enumerate() {
        let at = (i + y as usize) * dst.w as usize + x as usize;
        dst.pixels[at..at + row.len()].copy_from_slice(row);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Area;
    #[test]
    fn repeated_scrolls_past_regular_row_heights() {
        let (w, h) = (960, 1017);
        let scene = Scene {
            w,
            h,
            pixels: (0..w * h)
                .map(|i| {
                    let t = ((i / w + 190) / 36 + 28) * 522733 + ((i % w + 200) / 53 + 30) * 2039;
                    let q = t.wrapping_mul(1770037) ^ (t << 11);
                    [q % 251, (q >> 9) % 241, (q >> 16) % 239]
                        .map(|v| crate::scene::linear(v as u8))
                })
                .collect(),
        };
        let frame = |y| scene.crop(Area { x: 0, y, w, h: 540 }).unwrap();
        let mut pan = Panorama::start(frame(0));
        for y in [159, 318, 477] {
            assert!(pan.add(frame(y)).unwrap(), "offset {y}");
        }
        assert_eq!(pan.canvas.h, 1017);
        assert!(scene.pixels == pan.canvas.pixels);
    }
    #[test]
    fn changes_in_a_static_grid_are_not_a_scroll() {
        let w = 900;
        let h = 450;
        let image = Scene {
            w,
            h,
            pixels: (0..w * h)
                .map(|i| {
                    let x = i % w;
                    let y = i / w;
                    let column = x / 43;
                    let row = y / 46;
                    let base = 0.12 + ((column / 4 + row * 5) % 7) as f32 * 0.05;
                    let mark =
                        y % 46 < 6 && x % 43 < 24 && (x % 43 + y % 46 + row + column / 2) % 5 < 2;
                    [if mark { 0.99 } else { base }; 3]
                })
                .collect(),
        };
        let mut updated = image.clone();
        for (i, p) in updated.pixels.iter_mut().enumerate() {
            let x = i as u32 % w;
            if x >= w - 7 || (38..45).contains(&x) {
                *p = p.map(|v| v * 0.86);
            }
        }
        let mut pan = Panorama::start(image);
        assert!(!pan.add(updated).unwrap());
        assert_eq!((pan.canvas.w, pan.canvas.h), (w, h));
    }
    #[test]
    fn grid_cells_do_not_bias_adjacent_rows() {
        let source = Scene {
            w: 1114,
            h: 638,
            pixels: (0..1114 * 638)
                .map(|i| {
                    let t = (i / 1114 + 92) / 36 * 522733u32 + (i % 1114 + 46) / 53 * 2039;
                    let v = t.wrapping_mul(1770037) ^ (t << 11);
                    [
                        (v % 251) as f32 / 250.,
                        ((v >> 9) % 241) as f32 / 240.,
                        ((v >> 16) % 239) as f32 / 238.,
                    ]
                })
                .collect(),
        };
        let get = |x, y| {
            source
                .crop(Area {
                    x,
                    y,
                    w: 960,
                    h: 540,
                })
                .unwrap()
        };
        let mut pan = Panorama::start(get(154, 98));
        for (x, y) in [(0, 0), (154, 0), (0, 98), (154, 98)] {
            assert!(pan.add(get(x, y)).unwrap())
        }
        assert_eq!((pan.canvas.w, pan.canvas.h), (1114, 638));
        assert!(pan.canvas.pixels == source.pixels)
    }
    #[test]
    fn diagonal_reverse_and_fill() {
        let mut seed = 500u32;
        let full = Scene {
            w: 256,
            h: 200,
            pixels: (0..256 * 200)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    [(seed >> 24) as f32 / 95.; 3]
                })
                .collect(),
        };
        let crop = |x, y| {
            full.crop(Area {
                x,
                y,
                w: 180,
                h: 143,
            })
            .unwrap()
        };
        let mut pan = Panorama::start(crop(76, 57));
        assert!(!pan.add(crop(76, 57)).unwrap());
        for (x, y) in [(0, 0), (76, 0), (0, 57), (76, 57)] {
            assert!(pan.add(crop(x, y)).unwrap())
        }
        assert_eq!(pan.canvas.pixels, full.pixels);
    }
}

#[test]
fn grow_preserves_existing_pixels_and_only_introduces_gaps() {
    for (w, h, l, t) in [
        (3, 8, 0, 0),
        (3, 8, 0, 5),
        (6, 3, 0, 0),
        (7, 6, 4, 3),
        (9, 5, 2, 1),
    ] {
        let mut canvas = Scene {
            w: 3,
            h: 3,
            pixels: (1..=9).map(|i| [i as f32; 3]).collect(),
        };
        let mut reference = Scene {
            w,
            h,
            pixels: vec![crate::scene::GAP; w as usize * h as usize],
        };
        paste(&mut reference, &canvas, l, t);
        grow(&mut canvas, w, h, l as usize, t as usize).unwrap();
        assert_eq!(canvas.pixels, reference.pixels);
    }
}
