//! Linear sRGB in units of the screen's reference white. All crop, annotation
//! and stitch operations work on this buffer before any SDR conversion.
use half::f16;
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};
use rayon::prelude::*;
use std::sync::OnceLock;
use ultrahdr_rs::{ColorGamut, Decoder, GainMapMetadata};
pub type Pixel = [f32; 3];
/// Outside the finite FP16 input domain. Unvisited canvas pixels are
/// transparent in PNG, white in JPEG and checkerboard in the preview.
pub const GAP: Pixel = [-65536.; 3];
#[derive(Clone, Debug)]
pub struct Scene {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<Pixel>,
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
impl Area {
    pub fn all(w: u32, h: u32) -> Self {
        Self { x: 0, y: 0, w, h }
    }
    pub fn valid(self, w: u32, h: u32) -> bool {
        self.w > 0
            && self.h > 0
            && self.x <= w
            && self.y <= h
            && self.w <= w - self.x
            && self.h <= h - self.y
    }
}
pub fn linear(v: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|v| {
            let x = v as f32 / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        })
    })[v as usize]
}
pub fn srgb(v: f32) -> u8 {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..=8192)
            .map(|i| {
                let x = i as f32 / 8192.;
                let t = if x < 0.0031308 {
                    12.92 * x
                } else {
                    1.055 * x.powf(1. / 2.4) - 0.055
                };
                (255. * t).round() as u8
            })
            .collect()
    })[(v.clamp(0., 1.) * 8192.).round() as usize]
}
fn pq_fraction(signal: f32) -> f32 {
    let v = signal.powf(1. / 78.84375);
    ((v - 0.8359375).max(0.) / ((2413. / 128.) - 18.6875 * v)).powf(16384. / 2610.)
}
pub(crate) fn inverse_pq(signal: f32) -> f32 {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..=4095)
            .map(|i| pq_fraction(i as f32 / 4095.) * (10000. / 203.))
            .collect()
    })[(signal.clamp(0., 1.) * 4095.).round() as usize]
}
pub fn pq(x: f32) -> f32 {
    let p = (x.clamp(0., 10000. / 203.) * 0.0203).powf(2610. / 16384.);
    ((0.8359375 + (2413.0 / 128.0) * p) / (1. + 18.6875 * p)).powf(78.84375)
}
#[cfg(target_os = "macos")]
pub fn video_lut() -> &'static [f32] {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..=u16::MAX)
            .map(|i| {
                let fraction = pq_fraction(f16::from_bits(i).to_f32().clamp(0., 1.));
                pq(fraction * 100.)
            })
            .collect()
    })
}
pub(crate) fn pq_word(x: f32) -> u16 {
    static TABLE: OnceLock<Vec<u16>> = OnceLock::new();
    // Square-root indexing gives dark pixels more precision.
    let table = TABLE.get_or_init(|| {
        (0..=65535)
            .map(|i| (pq((i as f32 / 65535.).powi(2) * 50.) * 65535.).round() as u16)
            .collect()
    });
    table[(x.clamp(0., 50.) * 0.02).sqrt().mul_add(65535., 0.5) as usize]
}
pub(crate) fn rec2020([r, g, b]: Pixel) -> Pixel {
    [
        r * 0.627404 + g * 0.329283 + b * 0.043313,
        r * 0.069097 + g * 0.919540 + b * 0.011363,
        r * 0.016391 + g * 0.088013 + b * 0.895596,
    ]
}

pub(crate) fn to_srgb([r, g, b]: Pixel) -> Pixel {
    [
        1.660491 * r - 0.587641 * g - 0.072850 * b,
        -0.12455 * r + 1.1329 * g - 0.00835 * b,
        -0.018151 * r - 0.100579 * g + 1.11873 * b,
    ]
}
pub fn peak([r, g, b]: Pixel) -> f32 {
    r.max(g).max(b)
}
fn jpeg(
    data: &[u8],
    size: (u32, u32),
    quality: u8,
    kind: ExtendedColorType,
) -> Result<Vec<u8>, String> {
    let mut result = Vec::new();
    JpegEncoder::new_with_quality(&mut result, quality)
        .encode(data, size.0, size.1, kind)
        .map_err(|e| e.to_string())?;
    Ok(result)
}
// macOS can put the PQ signal description in the ICC profile instead of
// a top-level PNG cICP chunk. An explicit PNG declaration takes precedence.
fn png_pq_primaries(info: &png::Info<'_>) -> Option<u8> {
    let codes = if let Some(c) = info.coding_independent_code_points {
        [
            c.color_primaries,
            c.transfer_function,
            c.matrix_coefficients,
            u8::from(c.is_video_full_range_image),
        ]
    } else {
        let c = moxcms::ColorProfile::new_from_slice(info.icc_profile.as_deref()?)
            .ok()?
            .cicp?;
        [
            c.color_primaries as u8,
            c.transfer_characteristics as u8,
            c.matrix_coefficients as u8,
            u8::from(c.full_range),
        ]
    };
    match codes {
        [p @ (1 | 9 | 12), 16, 0, 1] => Some(p),
        _ => None,
    }
}

fn pq_to_srgb([r, g, b]: Pixel, primaries: u8) -> Pixel {
    match primaries {
        9 => to_srgb([r, g, b]),
        // Display P3, D65 white
        12 => [
            1.22494 * r - 0.22494 * g,
            -0.042057 * r + 1.042057 * g,
            -0.019638 * r - 0.078636 * g + 1.098274 * b,
        ],
        _ => [r, g, b],
    }
}
impl Scene {
    pub fn from_fp16(
        Area { x, y, w, h }: Area,
        pitch: usize,
        bytes: &[u8],
        factor: f32,
    ) -> Result<Self, String> {
        if w == 0
            || h == 0
            || pitch < (x as usize + w as usize) * 8
            || bytes.len() / pitch < y as usize + h as usize
            || !factor.is_finite()
            || factor <= 0.
        {
            return Err("无法读取屏幕像素".into());
        }
        let mut pixels = Vec::<Pixel>::with_capacity(w as usize * h as usize);
        static LINEAR: OnceLock<Vec<f32>> = OnceLock::new();
        let values = LINEAR.get_or_init(|| {
            (0..=u16::MAX)
                .map(|i| {
                    let v = f16::from_bits(i).to_f32();
                    if v.is_finite() { v } else { 0. }
                })
                .collect()
        });
        let count = w as usize * h as usize;
        pixels.spare_capacity_mut()[..count]
            .par_chunks_mut(w as usize)
            .zip(bytes.par_chunks_exact(pitch).skip(y as usize))
            .for_each(|(dst, src)| {
                for (v, b) in dst.iter_mut().zip(src[x as usize * 8..].as_chunks::<8>().0) {
                    let rgb = [0, 2, 4]
                        .map(|k| values[u16::from_le_bytes([b[k], b[k + 1]]) as usize] * factor);
                    #[cfg(target_os = "macos")]
                    let rgb = to_srgb(rgb);
                    v.write(rgb);
                }
            });
        // The pitch and length checks include the region offset.
        // Each parallel chunk initialized every element before this point.
        unsafe { pixels.set_len(count) }
        Ok(Self { w, h, pixels })
    }
    pub fn crop(&self, a: Area) -> Result<Self, String> {
        if !a.valid(self.w, self.h) {
            return Err("选区不在图像范围内".into());
        }
        let mut pixels = Vec::with_capacity(a.w as usize * a.h as usize);
        for y in a.y..a.y + a.h {
            let pos = y as usize * self.w as usize + a.x as usize;
            pixels.extend_from_slice(&self.pixels[pos..pos + a.w as usize]);
        }
        Ok(Self {
            w: a.w,
            h: a.h,
            pixels,
        })
    }
    pub fn headroom(&self) -> f32 {
        self.pixels
            .par_iter()
            .map(|&p| peak(p))
            .reduce(|| 1., f32::max)
    }
    pub fn pq_frame(&self) -> Vec<[u16; 4]> {
        self.pixels
            .par_iter()
            .map(|&[r, g, b]| {
                if [r, g, b] == GAP {
                    return [0; 4];
                }
                let [r, g, b] = rec2020([r, g, b]).map(pq_word);
                [r, g, b, 65535]
            })
            .collect()
    }
    // In SDR-only crops, do not tone-map white. For HDR the SDR rendition
    // uses a continuous roll-off, the gain map stores the inverse ratio.
    fn base(p: Pixel, hdr: bool) -> [u8; 3] {
        if p == GAP {
            return [255; 3];
        }
        let x = peak(p);
        let exposure = if hdr && x > 0.70 {
            (1. - 0.09 / (x - 0.40)) / x
        } else {
            1.
        };
        p.map(|v| srgb(v * exposure))
    }
    pub fn sdr(&mut self) {
        let hdr = self.headroom() > 1.015;
        self.pixels.par_iter_mut().for_each(|p| {
            if *p != GAP {
                *p = Self::base(*p, hdr).map(linear)
            }
        });
    }
    pub fn rgba(&self) -> Vec<u8> {
        self.rgba_with_range(self.headroom() > 1.015)
    }
    pub fn rgba_with_range(&self, hdr: bool) -> Vec<u8> {
        self.pixels
            .par_iter()
            .map(|&p| {
                if p == GAP {
                    return [0; 4];
                }
                let [r, g, b] = Self::base(p, hdr);
                [r, g, b, 255]
            })
            .collect::<Vec<_>>()
            .into_flattened()
    }
    pub fn fits_jpeg(&self) -> bool {
        self.w <= u16::MAX.into() && self.h <= u16::MAX.into()
    }
    pub fn encode(&self, quality: u8) -> Result<Vec<u8>, String> {
        if !self.fits_jpeg() {
            return Err("长图超过 JPEG 尺寸限制，请选择 PNG".into());
        }
        let max = self.headroom();
        let hdr = max > 1.015;
        let base: Vec<_> = self
            .pixels
            .par_iter()
            .map(|&p| Self::base(p, hdr))
            .collect();
        let standard = jpeg(
            base.as_flattened(),
            (self.w, self.h),
            quality,
            ExtendedColorType::Rgb8,
        )?;
        if !hdr {
            return Ok(standard);
        }
        let log: Vec<f32> = base
            .par_iter()
            .zip(&self.pixels)
            .map(|(b, &p)| {
                let code = linear(*b.iter().max().unwrap());
                if code <= 0. || peak(p) < 0.7 {
                    0.
                } else {
                    (peak(p) / code).log2().max(0.)
                }
            })
            .collect();
        let range = log.par_iter().copied().reduce(|| 0., f32::max);
        if range <= 0. {
            return Ok(standard);
        }
        let data: Vec<u8> = log
            .into_par_iter()
            .map(|s| (s / range * 255.).round() as u8)
            .collect();
        let gain = jpeg(&data, (self.w, self.h), quality, ExtendedColorType::L8)?;
        let mut params = GainMapMetadata::new();
        params.gain_map_max = [range as f64; 3];
        params.base_offset = [0.; 3];
        params.alternate_offset = [0.; 3];
        params.alternate_hdr_headroom = max.log2() as f64;
        let mut file = ultrahdr_rs::encode_ultrahdr(&standard, &gain, &params, ColorGamut::Bt709)
            .map_err(|e| e.to_string())?;
        // Correct the encoder's RGB profile cICP without changing segment lengths.
        let tag = [99, 105, 99, 112, 0, 0, 0, 0, 1, 13, 1, 0];
        if let Some(i) = file[..file.len().min(8192)]
            .windows(12)
            .position(|v| v == tag)
        {
            file[i + 10] = 0;
            file[i + 11] = 1;
        }
        Ok(file)
    }
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        let decoded = image::load_from_memory(data).map_err(|e| e.to_string())?;
        if data.starts_with(b"\x89PNG") {
            let reader = png::Decoder::new(std::io::Cursor::new(data))
                .read_info()
                .map_err(|e| e.to_string())?;
            if let Some(primaries) = png_pq_primaries(reader.info()) {
                let words = decoded.into_rgba16();
                let (w, h) = words.dimensions();
                static SIGNAL: OnceLock<Vec<f32>> = OnceLock::new();
                let inverse = SIGNAL.get_or_init(|| {
                    (0..=65535)
                        .map(|i| pq_fraction(i as f32 / 65535.) * 10000. / 203.)
                        .collect()
                });
                let pixels = words
                    .as_raw()
                    .par_chunks_exact(4)
                    .map(|v| {
                        if v[3] == 0 {
                            GAP
                        } else {
                            pq_to_srgb([0, 1, 2].map(|c| inverse[v[c] as usize]), primaries)
                        }
                    })
                    .collect();
                return Ok(Self { w, h, pixels });
            }
        }
        if decoded.color().has_alpha() {
            let rgba = decoded.into_rgba8();
            let (w, h) = rgba.dimensions();
            let pixels = rgba
                .as_raw()
                .par_chunks_exact(4)
                .map(|v| {
                    if v[3] == 0 {
                        GAP
                    } else {
                        [linear(v[0]), linear(v[1]), linear(v[2])]
                    }
                })
                .collect();
            return Ok(Self { w, h, pixels });
        }
        let rgb = decoded.into_rgb8();
        let (w, h) = rgb.dimensions();
        let mut pixels: Vec<Pixel> = rgb
            .as_raw()
            .par_chunks_exact(3)
            .map(|p| [linear(p[0]), linear(p[1]), linear(p[2])])
            .collect();
        if let Ok(d) = Decoder::new(data)
            && let (Some(g), Some(info)) = (d.gainmap_jpeg(), d.metadata())
        {
            let g = image::load_from_memory(g)
                .map_err(|e| e.to_string())?
                .into_rgb8();
            if info.backward_direction {
                return Err("暂不支持以 HDR 为底图的 JPEG".into());
            }
            let map: [[f64; 256]; 3] = std::array::from_fn(|c| {
                std::array::from_fn(|v| {
                    let f = (v as f64 / 255.).powf(1. / info.gamma[c]);
                    let log =
                        info.gain_map_min[c] + f * (info.gain_map_max[c] - info.gain_map_min[c]);
                    log.exp2()
                })
            });
            pixels.par_iter_mut().enumerate().for_each(|(i, p)| {
                let x = (i as u64 % w as u64 * g.width() as u64 / w as u64) as u32;
                let y = (i as u64 / w as u64 * g.height() as u64 / h as u64) as u32;
                let sample = g.get_pixel(x, y);
                for c in 0..3 {
                    p[c] = ((p[c] as f64 + info.base_offset[c]) * map[c][sample[c] as usize]
                        - info.alternate_offset[c]) as f32;
                }
            });
        }
        Ok(Self { w, h, pixels })
    }
    pub fn chart() -> Self {
        let values = [
            0., 0.01, 0.03, 0.06, 0.1, 0.15, 0.22, 0.3, 0.4, 0.5, 0.6, 0.7, 0.82, 1., 1.15, 1.35,
            1.6, 1.95, 2.4, 3.,
        ];
        let pixels = (0..640 * 320)
            .map(|i| [values[(i % 640) / 32]; 3])
            .collect();
        Self {
            w: 640,
            h: 320,
            pixels,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn twenty_steps() {
        let source = Scene::chart();
        let mut decoded = source.clone();
        for _ in 0..4 {
            let data = decoded.encode(98).unwrap();
            assert!(Decoder::new(&data).unwrap().is_ultrahdr());
            decoded = Scene::decode(&data).unwrap();
            let mut last = -1.;
            for i in 0..20 {
                let pos = 160 * 640 + i * 32 + 16;
                let v = decoded.pixels[pos][0];
                assert!(v > last, "step {i}, {last} -> {v}");
                assert!((v - source.pixels[pos][0]).abs() < 0.08, "step {i}: {v}");
                last = v;
            }
        }
    }
    #[test]
    fn pq_png_is_reversible() {
        let image = Scene::chart();
        let decoded = Scene::decode(&image.png().unwrap()).unwrap();
        for (a, b) in image.pixels.iter().zip(decoded.pixels) {
            assert!((a[0] - b[0]).abs() < 0.003, "{} vs {}", a[0], b[0]);
        }
    }
    #[test]
    fn white_crop() {
        let mut cut = Scene::chart()
            .crop(Area {
                x: 416,
                y: 0,
                w: 32,
                h: 128,
            })
            .unwrap();
        for _ in 0..5 {
            let file = cut.encode(95).unwrap();
            assert!(!Decoder::new(&file).unwrap().is_ultrahdr());
            cut = Scene::decode(&file).unwrap();
            assert_eq!(cut.rgba()[..4], [255; 4]);
        }
    }
}

#[test]
fn unvisited_pixels_survive_both_png_modes() {
    let mut img = Scene::chart();
    for hdr in [true, false] {
        img.pixels[..640 * 32].fill(GAP);
        if !hdr {
            img.sdr()
        }
        let png = Scene::decode(&img.png().unwrap()).unwrap();
        assert_eq!(png.pixels[91], GAP);
        let jpg = Scene::decode(&img.encode(97).unwrap()).unwrap();
        assert!((jpg.pixels[90][0] - 1.).abs() < 0.03);
        assert_eq!(png.headroom() > 1.5, hdr);
    }
}

#[test]
fn fp16_subregion_matches_full_decode_with_padding() {
    let mut raw = vec![0; 40 * 6];
    for (i, b) in raw.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        *b = f16::from_f32(i as f32 / 45.).to_bits().to_le_bytes();
    }
    let area = Area {
        x: 1,
        y: 2,
        w: 3,
        h: 4,
    };
    let full = Scene::from_fp16(Area::all(4, 6), 40, &raw, 1.).unwrap();
    assert_eq!(
        Scene::from_fp16(area, 40, &raw, 1.).unwrap().pixels,
        full.crop(area).unwrap().pixels
    );
    assert!(Scene::from_fp16(area, 40, &raw[..239], 1.).is_err());
}

#[test]
fn icc_pq_png_keeps_bt709_highlights_and_respects_explicit_sdr() {
    let mut profile = moxcms::ColorProfile::new_srgb();
    profile.cicp = Some(moxcms::CicpProfile {
        color_primaries: moxcms::CicpColorPrimaries::Bt709,
        transfer_characteristics: moxcms::TransferCharacteristics::Smpte2084,
        matrix_coefficients: moxcms::MatrixCoefficients::Identity,
        full_range: true,
    });
    let mut info = png::Info::with_size(2, 1);
    info.icc_profile = Some(profile.encode().unwrap().into());
    info.bit_depth = png::BitDepth::Sixteen;
    info.color_type = png::ColorType::Rgba;
    let rgb = [3., 1., 0.5];
    let mut bytes = Vec::new();
    {
        let mut words = rgb.map(|c| pq_word(c).to_be()).to_vec();
        words.extend([u16::MAX, 0, 0, 0, 0]);
        let encoder = png::Encoder::with_info(&mut bytes, info.clone()).unwrap();
        encoder
            .write_header()
            .unwrap()
            .write_image_data(bytemuck::cast_slice(&words))
            .unwrap();
    }
    let scene = Scene::decode(&bytes).unwrap();
    for (actual, wanted) in scene.pixels[0].iter().zip(rgb) {
        assert!((actual - wanted).abs() < 0.01, "{actual} != {wanted}");
    }
    assert_eq!(scene.pixels[1], GAP);
    info.coding_independent_code_points = Some(png::CodingIndependentCodePoints {
        color_primaries: 1,
        transfer_function: 13,
        matrix_coefficients: 0,
        is_video_full_range_image: true,
    });
    assert_eq!(png_pq_primaries(&info), None);
    info.coding_independent_code_points = None;
    info.icc_profile = Some(vec![0; 155].into());
    assert_eq!(png_pq_primaries(&info), None);
}
