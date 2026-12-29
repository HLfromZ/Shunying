//! Explicit, optional local focr CLI. No shell, executable discovery, model
//! installation or temporary screenshots. Protocol details are kept here.
use crate::{
    recognition::{Line, OcrConfig},
    scene::Scene,
};
use cpui::Rect;
use serde_json::Value;
use std::{
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
pub fn read(image: &Scene, options: &OcrConfig) -> Result<Vec<Line>, String> {
    let file = Path::new(options.executable.trim());
    let valid = |f: &Path| f.is_absolute() && f.is_file();
    if !valid(file)
        || !matches!(
            file.file_name().and_then(|s| s.to_str()),
            Some("focr" | "focr.exe" | "franken_ocr" | "franken_ocr.exe")
        )
    {
        return Err("请先指定本机 focr 程序".into());
    }
    let mut cmd = Command::new(file);
    cmd.arg("ocr");
    if !options.weights.trim().is_empty() {
        let weights = Path::new(options.weights.trim());
        if !valid(weights) || weights.extension().is_none_or(|ext| ext != "focrq") {
            return Err("未找到 .focrq 模型".into());
        }
        cmd.arg("--model").arg(weights);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut img = image.clone();
    img.sdr();
    let png = img.png()?;
    drop(img);
    let mut process = cmd
        .args(["-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut sink = process.stdin.take().unwrap();
    let source = process.stdout.take().unwrap();
    let writer = thread::spawn(move || sink.write_all(&png));
    let reader = thread::spawn(move || {
        let mut bytes = vec![];
        source.take(8388608).read_to_end(&mut bytes).map(|_| bytes)
    });
    let start = Instant::now();
    loop {
        match process.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err("识别失败，请检查 focr 和本地模型".into()),
            Ok(None) if start.elapsed() < Duration::from_secs(100) => {
                thread::sleep(Duration::from_millis(40))
            }
            _ => {
                let _ = process.kill();
                let _ = process.wait();
                return Err("识别超时".into());
            }
        }
    }
    writer
        .join()
        .map_err(|_| "图片写入失败")?
        .map_err(|e| e.to_string())?;
    let data = reader
        .join()
        .map_err(|_| "读取识别结果失败")?
        .map_err(|e| e.to_string())?;
    interpret(&data, image.w as f32, image.h as f32)
}
fn interpret(data: &[u8], w: f32, h: f32) -> Result<Vec<Line>, String> {
    let obj: Value = serde_json::from_slice(data).map_err(|_| "识别结果格式错误")?;
    let docs = obj["pages"]
        .as_array()
        .filter(|v| !v.is_empty())
        .map_or(std::slice::from_ref(&obj), Vec::as_slice);
    let mut result = vec![];
    for doc in docs {
        let mut fallback = Vec::new();
        let before = result.len();
        for block in doc["layout"].as_array().into_iter().flatten() {
            let Some(text) = block["text"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let mut edges = [w, h, 0f32, 0f32];
            for rect in block["boxes"].as_array().into_iter().flatten() {
                if let Ok([a, b, c, d]) = serde_json::from_value::<[f32; 4]>(rect.clone()) {
                    edges = [
                        edges[0].min(a.max(0.)),
                        edges[1].min(b.max(0.)),
                        edges[2].max(c.min(w)),
                        edges[3].max(d.min(h)),
                    ];
                }
            }
            let [x, y, r, b] = edges;
            if r > x && b > y {
                result.push(Line {
                    text: text.into(),
                    area: Rect::new(x, y, r - x, b - y),
                })
            } else {
                fallback.push(text)
            }
        }
        if result.len() == before
            && fallback.is_empty()
            && let Some(text) = doc["markdown"].as_str().or_else(|| doc["text"].as_str())
        {
            fallback.extend(text.lines().map(str::trim).filter(|v| !v.is_empty()))
        }
        // Non-grounded output has no click targets. Keep it available in the text panel.
        result.extend(fallback.into_iter().map(|text| Line {
            area: Rect::new(0., 0., 0., 0.),
            text: text.into(),
        }));
    }
    if result.is_empty() {
        Err("没有识别到文字".into())
    } else {
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_layout_and_plain_text() {
        let reply=br#"{"pages":[{"layout":[{"text":"clipped","boxes":[[-2,12,51,37],[44,13,111,18]]}]},{"markdown":"Line 1\n\nLine 2"}]}"#;
        let lines = interpret(reply, 104., 200.).unwrap();
        assert_eq!(lines[0].area, Rect::new(0., 12., 104., 25.));
        assert_eq!(crate::recognition::plain(&lines), "clipped\nLine 1\nLine 2");
        assert!(interpret(b"{}", 12., 24.).is_err());
    }
}
