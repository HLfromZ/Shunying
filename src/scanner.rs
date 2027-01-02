//! Offline barcode reading. Work on the frozen selection before overlays,
//! retaining the source resolution for small modules in long screenshots.
use crate::scene::{self, Area, Scene};
use rayon::prelude::*;
use rxing::{BarcodeFormat, DecodeHints};
use std::sync::atomic::{AtomicBool, Ordering};
mod panel;
pub use panel::{Action, Panel};

#[derive(Debug)]
struct Code {
    kind: BarcodeFormat,
    text: String,
    x: u32,
    y: u32,
}

impl Code {
    fn label(&self) -> String {
        use BarcodeFormat::*;
        match self.kind {
            QR_CODE => "QR Code".into(),
            EAN_8 => "EAN-8".into(),
            EAN_13 => "EAN-13".into(),
            UPC_E => "UPC-E".into(),
            UPC_A => "UPC-A".into(),
            _ => self.kind.to_string().to_ascii_uppercase(),
        }
    }
}

fn luma(p: scene::Pixel) -> u8 {
    if p == scene::GAP {
        return 255;
    }
    let [r, g, b] = p;
    scene::srgb(r * 0.2126 + g * 0.7152 + b * 0.0722)
}

fn read_tile(img: &Scene, a: Area, step: u32, codes: &mut Vec<Code>) {
    let w = a.w.div_ceil(step);
    let h = a.h.div_ceil(step);
    if w < 12 || h < 12 {
        return;
    }
    let mut data = Vec::with_capacity((w * h) as usize);
    for y in (a.y..a.y + a.h).step_by(step as usize) {
        let start = y as usize * img.w as usize + a.x as usize;
        data.extend(
            img.pixels[start..start + a.w as usize]
                .iter()
                .step_by(step as usize)
                .copied()
                .map(luma),
        );
    }
    if data.iter().all(|&v| v == data[0]) {
        return;
    }
    let mut hints = DecodeHints {
        AlsoInverted: Some(true),
        TryHarder: Some(true),
        ..Default::default()
    };
    let Ok(found) = rxing::helpers::detect_multiple_in_luma_with_hints(data, w, h, &mut hints)
    else {
        return;
    };
    for result in found {
        let text = result.getText();
        let kind = *result.getBarcodeFormat();
        if text.is_empty() {
            continue;
        }
        let (x, y) = result
            .getPoints()
            .iter()
            .fold((w, h), |(x, y), p| (x.min(p.x as u32), y.min(p.y as u32)));
        codes.push(Code {
            kind,
            text: text.to_owned(),
            x: a.x + x * step,
            y: a.y + y * step,
        });
    }
}

// Include the far edge exactly once. Adjacent tiles overlap so a code
// crossing a tile boundary still has its quiet zone in a neighboring tile.
const TILE: u32 = 1536;
fn starts(n: u32) -> impl Iterator<Item = u32> {
    let end = n.saturating_sub(TILE);
    let count = end.div_ceil(TILE * 2 / 3);
    (0..=count).map(move |i| (i as u64 * end as u64 / count.max(1) as u64) as u32)
}

fn read(img: &Scene, a: Area, cancel: &AtomicBool) -> Result<Vec<Code>, String> {
    if !a.valid(img.w, img.h) {
        return Err("选区超出图片范围".into());
    }
    // Run a reduced overview for large codes and overlapping full-size
    // tiles for fine detail. Use the app's bounded pool, never one thread per tile.
    let mut tiles = Vec::new();
    let step = a.w.max(a.h).div_ceil(TILE);
    if step > 1 {
        tiles.push((a, step))
    }
    for y in starts(a.h) {
        for x in starts(a.w) {
            tiles.push((
                Area {
                    x: x + a.x,
                    y: y + a.y,
                    w: a.w.min(TILE),
                    h: a.h.min(TILE),
                },
                1,
            ));
        }
    }
    let mut codes = tiles
        .into_par_iter()
        .flat_map_iter(|(area, step)| {
            let mut local = Vec::new();
            if !cancel.load(Ordering::Relaxed) {
                read_tile(img, area, step, &mut local);
            }
            local
        })
        .collect::<Vec<_>>();
    codes.sort_by_key(|c| (c.y, c.x));
    let mut seen = std::collections::HashSet::new();
    codes.retain(|c| seen.insert((c.kind, c.text.clone())));
    Ok(codes)
}

pub fn scan_file(img: &Scene) -> Result<String, String> {
    let codes = read(img, Area::all(img.w, img.h), &AtomicBool::new(false))?;
    if codes.is_empty() {
        return Err("未发现条形码或二维码".into());
    }
    Ok(codes
        .iter()
        .map(|code| format!("{}\t{}", code.label(), code.text.escape_debug()))
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rxing::{BarcodeFormat::*, MultiFormatWriter, Writer};
    fn page(w: u32, h: u32) -> Scene {
        Scene {
            w,
            h,
            pixels: vec![[1.; 3]; (w * h) as usize],
        }
    }
    fn add(image: &mut Scene, origin: (u32, u32), value: &str, format: BarcodeFormat) {
        let (w, h) = if format == QR_CODE {
            (225, 225)
        } else {
            (420, 132)
        };
        let matrix = MultiFormatWriter.encode(value, &format, w, h).unwrap();
        for y in 0..matrix.height() {
            for x in 0..matrix.width() {
                if matrix.get(x, y) {
                    image.pixels[((origin.1 + y) * image.w + origin.0 + x) as usize] = [0.; 3];
                }
            }
        }
    }
    #[test]
    fn mixed_codes_and_crop() {
        let mut img = page(900, 435);
        add(&mut img, (54, 76), "https://example.org/test", QR_CODE);
        add(&mut img, (368, 128), "SHUNYING-082", CODE_128);
        let all = scan_file(&img).unwrap();
        assert!(
            all.contains("https://example.org/test") && all.contains("SHUNYING-082"),
            "{all}"
        );
        let crop = Area {
            x: 334,
            y: 83,
            w: 505,
            h: 240,
        };
        let only = read(&img, crop, &AtomicBool::new(false)).unwrap();
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].text, "SHUNYING-082");
        if let Some(dir) = std::env::var_os("SHUNYING_TEST_PANEL") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("scan-fixture.png"), img.png().unwrap()).unwrap()
        }
    }
    #[test]
    fn unicode_inverted_ean_and_blank() {
        let mut qr = page(310, 300);
        assert!(scan_file(&qr).is_err());
        add(&mut qr, (27, 25), "瞬影 你好 082", QR_CODE);
        for p in &mut qr.pixels {
            *p = [3. * (1. - p[0]); 3]
        }
        assert!(scan_file(&qr).unwrap().contains("瞬影 你好 082"));
        let mut retail = page(530, 221);
        add(&mut retail, (55, 40), "5901234123457", EAN_13);
        assert_eq!(scan_file(&retail).unwrap(), "EAN-13\t5901234123457");
    }
    #[test]
    fn rotated_code_and_cancellation() {
        let mut original = page(512, 208);
        add(&mut original, (46, 40), "SCROLL-42", CODE_128);
        let mut portrait = page(208, 512);
        for y in 0..original.h {
            for x in 0..original.w {
                portrait.pixels[(x * portrait.w + original.h - y - 1) as usize] =
                    original.pixels[(y * original.w + x) as usize];
            }
        }
        assert!(scan_file(&portrait).unwrap().ends_with("SCROLL-42"));
        assert!(
            read(
                &portrait,
                Area::all(portrait.w, portrait.h),
                &AtomicBool::new(true)
            )
            .unwrap()
            .is_empty()
        );
    }
    #[test]
    fn long_image_and_duplicate_codes() {
        let mut img = page(352, 3210);
        add(&mut img, (55, 1450), "left", QR_CODE);
        add(&mut img, (55, 2800), "left", QR_CODE);
        assert_eq!(scan_file(&img).unwrap(), "QR Code\tleft");
    }
}
