//! Average only covered samples. GAP is geometry, never a color.
use crate::scene::{GAP, Pixel, Scene};
use rayon::prelude::*;

#[derive(Default, Clone, Copy)]
struct Sum {
    rgb: Pixel,
    count: usize,
}
impl Sum {
    fn add(&mut self, p: Pixel) {
        if p == GAP {
            return;
        }
        for (v, x) in self.rgb.iter_mut().zip(p) {
            *v += x;
        }
        self.count += 1;
    }
    fn remove(&mut self, p: Pixel) {
        if p == GAP {
            return;
        }
        self.count -= 1;
        if self.count == 0 {
            self.rgb = [0.; 3]
        } else {
            for (v, x) in self.rgb.iter_mut().zip(p) {
                *v -= x;
            }
        }
    }
    fn mean(self) -> Pixel {
        if self.count == 0 {
            GAP
        } else {
            self.rgb.map(|v| v / self.count as f32)
        }
    }
}

fn mosaic(image: &mut Scene, step: usize) {
    let w = image.w as usize;
    image.pixels.par_chunks_mut(w * step).for_each(|band| {
        for x in (0..w).step_by(step) {
            let end = w.min(x + step);
            let mut sum = Sum::default();
            for row in band.chunks_exact(w) {
                for &p in &row[x..end] {
                    sum.add(p)
                }
            }
            let value = sum.mean();
            for row in band.chunks_exact_mut(w) {
                for p in &mut row[x..end] {
                    if *p != GAP {
                        *p = value
                    }
                }
            }
        }
    })
}

fn horizontal(input: &[Pixel], out: &mut [Pixel], radius: usize) {
    let mut sum = Sum::default();
    for &p in input.iter().take(radius) {
        sum.add(p)
    }
    for (x, p) in out.iter_mut().enumerate() {
        if let Some(&v) = input.get(x + radius) {
            sum.add(v)
        }
        if x > radius {
            sum.remove(input[x - radius - 1]);
        }
        *p = if input[x] == GAP { GAP } else { sum.mean() };
    }
}

// Independent strips keep the vertical pass contiguous in memory.
fn vertical(input: &[Pixel], dest: &mut [Pixel], w: usize, radius: usize) {
    let height = input.len() / w;
    let band = 128.max(radius * 2);
    dest.par_chunks_mut(w * band).enumerate().for_each_init(
        || vec![Sum::default(); w],
        |sums, (index, output)| {
            sums.fill(Sum::default());
            let first = index * band;
            let row = |y: usize| &input[y * w..(y + 1) * w];
            for y in first.saturating_sub(radius)..height.min(first + radius) {
                for (s, &p) in sums.iter_mut().zip(row(y)) {
                    s.add(p)
                }
            }
            for (i, dst) in output.chunks_exact_mut(w).enumerate() {
                let y = first + i;
                if y + radius < height {
                    for (s, &p) in sums.iter_mut().zip(row(y + radius)) {
                        s.add(p)
                    }
                }
                if i != 0 && y > radius {
                    for (s, &p) in sums.iter_mut().zip(row(y - radius - 1)) {
                        s.remove(p)
                    }
                }
                for ((s, &src), v) in sums.iter().zip(row(y)).zip(dst) {
                    *v = if src == GAP { GAP } else { s.mean() };
                }
            }
        },
    );
}

pub(super) fn apply(img: &mut Scene, size: u32, blur: bool, work: &mut Vec<Pixel>) {
    let radius = size as usize;
    if !blur {
        return mosaic(img, radius);
    }
    let width = img.w as usize;
    work.resize(img.pixels.len(), [0.; 3]);
    for _ in 0..3 {
        work.par_chunks_exact_mut(width)
            .zip(img.pixels.par_chunks_exact(width))
            .for_each(|(out, source)| horizontal(source, out, radius));
        vertical(work, &mut img.pixels, width, radius);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_tiles_are_transparent_not_black() {
        for blur in [false, true] {
            let mut s = Scene {
                w: 48,
                h: 300,
                pixels: vec![[3., 1., 0.5]; 48 * 300],
            };
            s.pixels[20 * 48 + 20] = GAP;
            s.pixels[120 * 48..143 * 48].fill(GAP);
            let original = s.pixels.clone();
            apply(&mut s, 5, blur, &mut vec![]);
            assert_eq!(s.pixels, original);
        }
    }

    #[test]
    fn blur_crosses_worker_boundaries() {
        let mut s = Scene {
            w: 1,
            h: 280,
            pixels: vec![[0.; 3]; 280],
        };
        s.pixels[128] = [1.; 3];
        apply(&mut s, 5, true, &mut vec![]);
        assert!(s.pixels[127][0] > 0.);
        for n in 1..=15 {
            assert!((s.pixels[128 - n][0] - s.pixels[128 + n][0]).abs() < 0.0001);
        }
    }
}
