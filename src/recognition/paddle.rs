//! PP-OCR: detect text regions, rectify them in the source image and decode CTC.
use super::{Line, Rect, Scene};
use image::{RgbaImage, imageops::sample_bilinear};
use rten::{Model, RunOptions, ThreadPool};
use rten_imageproc::{
    BoundingRect, PointF, Polygon, RetrievalMode, RotatedRect, Vec2, find_contours, min_area_rect,
};
use rten_tensor::{NdTensor, prelude::*};
use serde::Deserialize;
use std::{path::Path, sync::Arc};

type Quad = [PointF; 4];

#[derive(Deserialize)]
struct Config {
    #[serde(rename = "PreProcess", default)]
    pre: Preprocess,
    #[serde(rename = "PostProcess", default)]
    post: Postprocess,
}
#[derive(Deserialize, Default)]
struct Preprocess {
    #[serde(default)]
    transform_ops: Vec<Transform>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Transform {
    decode_image: Option<Decode>,
    normalize_image: Option<Normalize>,
    rec_resize_img: Option<Resize>,
}
#[derive(Deserialize)]
struct Decode {
    img_mode: String,
}
#[derive(Deserialize)]
struct Normalize {
    mean: [f32; 3],
    std: [f32; 3],
}
#[derive(Deserialize)]
struct Resize {
    image_shape: [usize; 3],
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Postprocess {
    name: String,
    character_dict: Vec<String>,
}

impl Config {
    fn load(dir: &Path, expected: &str) -> Result<Self, String> {
        let data = std::fs::read(dir.join("inference.yml")).map_err(|e| e.to_string())?;
        let config: Config =
            yaml_serde::from_slice(&data).map_err(|e| format!("模型配置无法读取 · {e}"))?;
        if !config.post.name.is_empty() && config.post.name != expected {
            return Err(format!("不支持的模型类型 · {}", config.post.name));
        }
        Ok(config)
    }
    fn channels(&self) -> [usize; 3] {
        let order = self
            .pre
            .transform_ops
            .iter()
            .find_map(|op| op.decode_image.as_ref());
        if order.is_some_and(|cfg| cfg.img_mode.eq_ignore_ascii_case("RGB")) {
            [0, 1, 2]
        } else {
            [2, 1, 0]
        }
    }
}

pub(super) struct Engine {
    detector: Model,
    reader: Model,
    options: RunOptions,
    det_channels: [usize; 3],
    rec_channels: [usize; 3],
    normalize: Normalize,
    height: usize,
    width: usize,
    alphabet: Vec<String>,
}

impl Engine {
    pub(super) fn load(dir: &Path) -> Result<Self, String> {
        let det = dir.join("det");
        let rec = dir.join("rec");
        let detection = Config::load(&det, "DBPostProcess")?;
        let recognition = Config::load(&rec, "CTCLabelDecode")?;
        let det_channels = detection.channels();
        let rec_channels = recognition.channels();
        let normalize = detection
            .pre
            .transform_ops
            .into_iter()
            .find_map(|op| op.normalize_image)
            .unwrap_or(Normalize {
                mean: [0.485, 0.456, 0.406],
                std: [0.229, 0.224, 0.225],
            });
        let [channels, height, width] = recognition
            .pre
            .transform_ops
            .into_iter()
            .find_map(|op| op.rec_resize_img)
            .map(|resize| resize.image_shape)
            .unwrap_or([3, 48, 320]);
        let mut alphabet = recognition.post.character_dict;
        if channels != 3
            || !(1..=256).contains(&height)
            || !(1..=3200).contains(&width)
            || alphabet.is_empty()
            || normalize.std.iter().any(|v| !v.is_finite() || *v <= 0.)
            || normalize.mean.iter().any(|v| !v.is_finite())
        {
            return Err("请检查 PP-OCR 模型的图像尺寸、归一化参数和字典".into());
        }
        // Paddle reserves index zero for the blank and appends a space class.
        alphabet.insert(0, String::new());
        alphabet.push(" ".to_owned());
        let load = |folder: &Path| {
            Model::load_file(folder.join("inference.onnx"))
                .map_err(|e| format!("无法加载 PP-OCR 模型 · {e}"))
        };
        Ok(Self {
            detector: load(&det)?,
            reader: load(&rec)?,
            options: RunOptions::default()
                .with_thread_pool(Some(Arc::new(ThreadPool::with_num_threads(3)))),
            det_channels,
            rec_channels,
            normalize,
            height,
            width,
            alphabet,
        })
    }
    pub(super) fn read(&self, src: &Scene) -> Result<Vec<Line>, String> {
        if src.w == 0 || src.h == 0 {
            return Err("图片为空".into());
        }
        let image = RgbaImage::from_raw(src.w, src.h, src.rgba()).ok_or("图片为空")?;
        let mut lines = Vec::new();
        for quad in self.detect(&image)? {
            let text = self.recognize(&image, quad)?;
            if text.trim().is_empty() {
                continue;
            }
            let bounds = Polygon::new(quad.as_slice()).bounding_rect();
            let area = Rect::new(bounds.left(), bounds.top(), bounds.width(), bounds.height());
            lines.push(Line { area, text });
        }
        reading_order(&mut lines);
        Ok(lines)
    }

    fn detect(&self, image: &RgbaImage) -> Result<Vec<Quad>, String> {
        let (w, h) = image.dimensions();
        let scale = (960. / w.max(h) as f64).min(1.);
        let side =
            |n: u32| (((n as f64 * scale).trunc() / 32.).round_ties_even() as usize).max(1) * 32;
        let (width, height) = (side(w), side(h));
        let mut input = NdTensor::<f32, 4>::zeros([1, 3, height, width]);
        for y in 0..height {
            for x in 0..width {
                let p = sample_bilinear(
                    image,
                    (x as f32 + 0.5) / width as f32,
                    (y as f32 + 0.5) / height as f32,
                )
                .unwrap();
                for (i, &c) in self.det_channels.iter().enumerate() {
                    input[[0, i, y, x]] =
                        (p[c] as f32 / 255. - self.normalize.mean[i]) / self.normalize.std[i];
                }
            }
        }
        let map = self
            .detector
            .run_one(input.into(), Some(self.options.clone()))
            .map_err(|e| e.to_string())?;
        let ([1, 1, rows, cols], prob) =
            map.into_shape_vec::<f32, 4>().map_err(|e| e.to_string())?
        else {
            return Err("文字检测模型输出格式不匹配".into());
        };
        if rows == 0 || cols == 0 {
            return Ok(Vec::new());
        }
        Ok(regions(&prob, rows, cols, w, h))
    }

    fn recognize(&self, image: &RgbaImage, quad: Quad) -> Result<String, String> {
        let Some(input) = self.line_input(image, quad) else {
            return Ok(String::new());
        };
        let output = self
            .reader
            .run_one(input.into(), Some(self.options.clone()))
            .map_err(|e| e.to_string())?;
        let ([1, _, classes], scores) = output
            .into_shape_vec::<f32, 3>()
            .map_err(|e| e.to_string())?
        else {
            return Err("文字识别模型输出格式不匹配".into());
        };
        decode(&self.alphabet, &scores, classes)
    }

    fn line_input(&self, image: &RgbaImage, mut quad: Quad) -> Option<NdTensor<f32, 4>> {
        let mut width = quad[0]
            .distance(quad[1])
            .max(quad[2].distance(quad[3]))
            .floor();
        let mut height = quad[0]
            .distance(quad[3])
            .max(quad[1].distance(quad[2]))
            .floor();
        if width < 1. || height < 1. {
            return None;
        }
        if height >= width * 1.5 {
            quad.rotate_left(1);
            std::mem::swap(&mut width, &mut height);
        }
        let scaled = width * self.height as f32 / height;
        let actual = if scaled > self.width as f32 {
            scaled.floor()
        } else {
            scaled.ceil()
        } as usize;
        let used = actual.clamp(1, 3200);
        let padded = used.max(self.width).next_multiple_of(32);
        let mut input = NdTensor::<f32, 4>::zeros([1, 3, self.height, padded]);
        // Sample the oriented line directly into the network input, leaving
        // zero padding on the right for short strings.
        let [a, b, c, d] = quad.map(|p| p.to_vec());
        for y in 0..self.height {
            let v = (y as f32 + 0.5) / self.height as f32;
            let left = a + (d - a) * v;
            let right = b + (c - b) * v;
            for x in 0..used {
                let at = left + (right - left) * ((x as f32 + 0.5) / used as f32);
                let p = sample_bilinear(
                    image,
                    (at.x / image.width() as f32).clamp(0., 1.),
                    (at.y / image.height() as f32).clamp(0., 1.),
                )
                .unwrap();
                for (i, &ch) in self.rec_channels.iter().enumerate() {
                    input[[0, i, y, x]] = p[ch] as f32 / 127.5 - 1.;
                }
            }
        }
        Some(input)
    }
}

// Near-aligned boxes belong to one row even if their top edges differ.
fn reading_order(mut lines: &mut [Line]) {
    lines.sort_by(|a, b| a.area.y.total_cmp(&b.area.y));
    while let Some(first) = lines.first() {
        let rect = first.area;
        let len = lines
            .iter()
            .take_while(|l| l.area.y - rect.y <= rect.h.min(l.area.h) * 0.45)
            .count();
        let (row, rest) = lines.split_at_mut(len);
        row.sort_by(|a, b| a.area.x.total_cmp(&b.area.x));
        lines = rest;
    }
}

fn regions(prob: &[f32], rows: usize, cols: usize, w: u32, h: u32) -> Vec<Quad> {
    let mask = NdTensor::from_data(
        [rows, cols],
        prob.iter().map(|&p| p > 0.3).collect::<Vec<_>>(),
    );
    let contours = find_contours(mask.view(), RetrievalMode::External);
    let mut boxes = Vec::new();
    for contour in contours.iter().take(1000) {
        let points: Vec<_> = contour.iter().map(|p| p.to_f32()).collect();
        let Some(rect) = min_area_rect(&points) else {
            continue;
        };
        let (a, b) = (rect.width(), rect.height());
        if a.min(b) < 3. || score(rect, prob, rows, cols) < 0.6 {
            continue;
        }
        // DBNet shrinks the predicted text mask. Restore its margin by
        // extending each edge by 1.5 times area / perimeter.
        let extra = 1.5 * a * b / (a + b);
        let rect = rect
            .expanded(extra, extra)
            .orient_towards(Vec2::from_xy(0., 1.));
        let to_image = |x: f32, size: u32, grid: usize| {
            (x * size as f32 / grid as f32)
                .round()
                .clamp(0., size as f32)
        };
        boxes.push(
            rect.corners()
                .map(|p| PointF::from_yx(to_image(p.y, h, rows), to_image(p.x, w, cols))),
        );
    }
    boxes
}

fn score(rect: RotatedRect, prob: &[f32], rows: usize, cols: usize) -> f32 {
    let bounds = rect.bounding_rect();
    let mut total = 0.;
    let mut count = 0;
    for y in bounds.top() as usize..=(bounds.bottom() as usize).min(rows - 1) {
        for x in bounds.left() as usize..=(bounds.right() as usize).min(cols - 1) {
            if rect.contains(PointF::from_yx(y as f32, x as f32)) {
                count += 1;
                total += prob[y * cols + x];
            }
        }
    }
    total / count.max(1) as f32
}

fn decode(alphabet: &[String], scores: &[f32], classes: usize) -> Result<String, String> {
    if classes < 2 || (classes != alphabet.len() && classes + 1 != alphabet.len()) {
        return Err("识别字典与模型不匹配".into());
    }
    let mut last = 0;
    let mut text = String::new();
    for step in scores.chunks_exact(classes) {
        let mut best = 0;
        for (i, &p) in step.iter().enumerate().skip(1) {
            if p > step[best] {
                best = i
            }
        }
        if best != 0 && best != last {
            text.push_str(&alphabet[best])
        }
        last = best;
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctc_keeps_repeated_characters_across_blanks() {
        let alphabet = ["", "人", "2", " "].map(str::to_owned);
        let labels = [1, 1, 0, 1, 3, 2, 0, 2, 2];
        let mut scores = vec![0.; labels.len() * 4];
        for (i, c) in labels.into_iter().enumerate() {
            scores[4 * i + c] = 1.;
        }
        assert_eq!(decode(&alphabet, &scores, 4).unwrap(), "人人 22");
        assert!(decode(&alphabet, &scores, 5).is_err());
    }

    #[test]
    fn dbnet_regions_reject_noise_and_map_back_to_source() {
        let mut mask = vec![0.; 80 * 40];
        mask[10] = 1.;
        for y in 8..18 {
            mask[y * 80..y * 80 + 32].fill(0.9);
            mask[y * 80 + 56..y * 80 + 72].fill(0.45);
        }
        let boxes = regions(&mask, 40, 80, 800, 320);
        assert_eq!(boxes.len(), 1);
        let bounds = Polygon::new(boxes[0].as_slice()).bounding_rect();
        assert_eq!(bounds.left(), 0.);
        assert!(bounds.top() < 64. && bounds.bottom() > 136. && bounds.right() > 310.);
        assert!(bounds.bottom() <= 320. && bounds.right() < 560.);
    }

    #[test]
    fn lines_follow_visual_rows() {
        let mut lines =
            [(42., 2., "右"), (1., 22., "下"), (12., 4., "左")].map(|(x, y, text)| Line {
                area: Rect::new(x, y, 14., 12.),
                text: text.into(),
            });
        reading_order(&mut lines);
        assert_eq!(super::super::plain(&lines), "左\n右\n下");
    }
}
