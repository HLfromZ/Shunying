//! One standards-compatible zlib stream. Each worker converts and filters its
//! own rows, including one preceding row so Up never resets at a boundary.
use crate::scene::{GAP, Pixel, Scene, pq_word, rec2020};
use rayon::prelude::*;
use std::sync::OnceLock;
use zlib_rs::{
    Deflate, DeflateFlush, Status,
    adler32::{adler32, adler32_combine},
    crc32::crc32,
};

fn chunk(file: &mut Vec<u8>, kind: &[u8; 4], bytes: &[u8]) {
    file.extend((bytes.len() as u32).to_be_bytes());
    let start = file.len();
    file.extend(kind);
    file.extend_from_slice(bytes);
    file.extend(crc32(0, &file[start..]).to_be_bytes());
}

fn convert<const C: usize>(row: &[Pixel], target: &mut [[u16; C]]) {
    for (&pixel, out) in row.iter().zip(target) {
        if pixel == GAP {
            *out = [0; C];
            continue;
        }
        let rgb = rec2020(pixel).map(|v| pq_word(v).to_be());
        out[..3].copy_from_slice(&rgb);
        if C == 4 {
            out[3] = 65535
        }
    }
}
struct Block {
    bytes: Vec<u8>,
    checksum: u32,
    len: u64,
}

fn stripe<const C: usize>(im: &Scene, first: usize, last: usize) -> Result<Block, String> {
    let w = im.w as usize;
    let pitch = 1 + w * 2 * C;
    let mut data = vec![0u8; (last - first) * pitch];
    let row = |y: usize| &im.pixels[y * w..(y + 1) * w];
    let mut prior = vec![[0u16; C]; w];
    let mut current = prior.clone();
    if first > 0 {
        convert(row(first - 1), &mut prior);
    }
    for (y, out) in (first..last).zip(data.chunks_exact_mut(pitch)) {
        convert(row(y), &mut current);
        out[0] = if y == 0 { 0 } else { 2 };
        let before: &[u8] = bytemuck::cast_slice(&prior);
        let now: &[u8] = bytemuck::cast_slice(&current);
        for ((d, &v), &prev) in out[1..].iter_mut().zip(now).zip(before) {
            *d = v.wrapping_sub(prev);
        }
        std::mem::swap(&mut prior, &mut current);
    }
    let mut deflater = Deflate::new(3, false, 15);
    let mut bytes = Vec::with_capacity(data.len() + data.len() / 8 + 65536);
    let end = last == im.h as usize;
    let flush = if end {
        DeflateFlush::Finish
    } else {
        DeflateFlush::SyncFlush
    };
    let status = deflater
        .compress_uninit(&data, bytes.spare_capacity_mut(), flush)
        .map_err(|_| "PNG 压缩失败")?;
    let used = deflater.total_out() as usize;
    if deflater.total_in() != data.len() as u64
        || used >= bytes.capacity()
        || status != if end { Status::StreamEnd } else { Status::Ok }
    {
        return Err("PNG 压缩未完成".into());
    }
    // Only the prefix reported by compress_uninit is initialized.
    unsafe { bytes.set_len(used) }
    Ok(Block {
        bytes,
        checksum: adler32(1, &data),
        len: data.len() as u64,
    })
}

fn pq_png<const C: usize>(im: &Scene) -> Result<Vec<u8>, String> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    let height = im.h as usize;
    // Keep small images cheap. Very long captures are bounded by row count
    // and by filtered byte size per task.
    let count = im
        .pixels
        .len()
        .div_ceil(262_144)
        .clamp(1, 32)
        .max(im.pixels.len().div_ceil(2_097_152))
        .min(height);
    let run = |i: usize| stripe::<C>(im, i * height / count, (i + 1) * height / count);
    let blocks = if count == 1 {
        vec![run(0)?]
    } else {
        let work = || {
            (0..count)
                .into_par_iter()
                .map(run)
                .collect::<Result<Vec<_>, String>>()
        };
        let pool = POOL.get_or_init(|| {
            let cpu = std::thread::available_parallelism()
                .map_or(4, usize::from)
                .min(8);
            rayon::ThreadPoolBuilder::new()
                .num_threads(cpu)
                .build()
                .ok()
        });
        if let Some(pool) = pool {
            pool.install(work)
        } else {
            work()
        }?
    };
    let mut file =
        Vec::with_capacity(96 + blocks.iter().map(|b| b.bytes.len() + 12).sum::<usize>());
    file.extend(b"\x89PNG\r\n\x1a\n");
    let mut header = [0; 13];
    header[..4].copy_from_slice(&im.w.to_be_bytes());
    header[4..8].copy_from_slice(&im.h.to_be_bytes());
    header[8] = 16;
    header[9] = if C == 4 { 6 } else { 2 };
    chunk(&mut file, b"IHDR", &header);
    chunk(&mut file, b"cICP", &[9, 16, 0, 1]);
    chunk(&mut file, b"IDAT", &[0x78, 0x5e]);
    let mut adler = 1;
    for block in blocks {
        adler = adler32_combine(adler, block.checksum, block.len);
        chunk(&mut file, b"IDAT", &block.bytes);
    }
    chunk(&mut file, b"IDAT", &adler.to_be_bytes());
    chunk(&mut file, b"IEND", &[]);
    Ok(file)
}

impl Scene {
    pub fn png(&self) -> Result<Vec<u8>, String> {
        self.png_bytes(false)
    }
    pub fn clipboard_png(&self) -> Result<Vec<u8>, String> {
        self.png_bytes(true)
    }
    fn png_bytes(&self, clipboard: bool) -> Result<Vec<u8>, String> {
        if self.w == 0 || self.h == 0 {
            return Err("图片为空".into());
        }
        if self.headroom() > 1.015 {
            // Paste targets were verified with RGBA16. Never drop panorama gaps.
            return if clipboard || self.pixels.par_iter().any(|p| *p == GAP) {
                pq_png::<4>(self)
            } else {
                pq_png::<3>(self)
            };
        }
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.w, self.h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&self.rgba_with_range(false))
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(file)
    }
}

#[test]
fn stripes_keep_exact_pq_and_alpha() {
    for (w, h) in [(1, 1), (33, 5), (1031, 811), (375, 1657)] {
        let mut src = Scene {
            w,
            h,
            pixels: (0..w * h)
                .map(|i| [3., (i % 289) as f32 / 100., (i % 711) as f32 / 255.])
                .collect(),
        };
        for gap in [false, true] {
            if gap && src.pixels.len() > 1 {
                src.pixels[1] = GAP;
            }
            let expected = src.pq_frame();
            for clipboard in [false, true] {
                let bytes = src.png_bytes(clipboard).unwrap();
                assert_eq!(bytes[24], 16);
                assert_eq!(
                    bytes[25],
                    if clipboard || src.pixels.contains(&GAP) {
                        6
                    } else {
                        2
                    }
                );
                let actual = image::load_from_memory(&bytes).unwrap().into_rgba16();
                assert!(actual.as_raw().as_slice() == expected.as_flattened());
                assert!(Scene::decode(&bytes).unwrap().headroom() > 2.99);
            }
        }
    }
}
