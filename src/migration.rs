//! Explicit one-time import. Treat the original profile and every original
//! capture as read-only. Write only to a new directory for the installed app.
use crate::{
    archive,
    controls::parse,
    recognition::{OcrConfig, OcrMode},
    scene::Scene,
    settings::{Keys, RecordingConfig, Settings},
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
#[derive(Deserialize)]
struct Preferences {
    language: String,
    image_format: String,
    jpeg_quality: u8,
    capture_hdr: bool,
    capture_cursor: bool,
    default_save_dir: PathBuf,
    hotkeys: Bindings,
    recording: RecordingConfig,
    ocr: Reader,
}
#[derive(Deserialize)]
struct Bindings {
    capture: String,
    record: String,
    pin_clipboard: String,
    screen_ink: String,
    record_ink: String,
    tools: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Reader {
    backend: String,
    silent_ocr: bool,
}
#[derive(Deserialize)]
struct Index {
    entries: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    id: u64,
    created_at_ms: u64,
    file_name: String,
}

fn translate(old: Preferences) -> Result<Settings, String> {
    let hot = old.hotkeys;
    let mut tools = String::new();
    for name in [
        "rect",
        "line",
        "ellipse",
        "arrow",
        "brush",
        "highlighter",
        "mosaic",
        "text",
        "watermark",
        "spotlight",
    ] {
        let key = hot
            .tools
            .get(name)
            .ok_or_else(|| format!("缺少工具快捷键 {name}"))?;
        if key.len() != 1 || !key.as_bytes()[0].is_ascii_alphanumeric() {
            return Err(format!("工具快捷键 {name} 需要重新配置"));
        }
        tools.push_str(key);
    }
    for key in [
        &hot.capture,
        &hot.record,
        &hot.pin_clipboard,
        &hot.screen_ink,
        &hot.record_ink,
    ] {
        if !key.is_empty() {
            parse(key)?;
        }
    }
    Ok(Settings {
        hotkeys: Keys {
            capture: hot.capture,
            pin_clipboard: hot.pin_clipboard,
            record: hot.record,
            record_ink: hot.record_ink,
            screen_ink: hot.screen_ink,
            tools,
        },
        language: old.language,
        history: true,
        ask_name: old.default_save_dir.as_os_str().is_empty(),
        directory: old.default_save_dir,
        hdr: old.capture_hdr,
        capture_cursor: old.capture_cursor,
        quality: old.jpeg_quality,
        png: old.image_format.eq_ignore_ascii_case("png"),
        recording: old.recording,
        silent_ocr: old.ocr.silent_ocr,
        ocr: OcrConfig {
            mode: match old.ocr.backend.as_str() {
                "auto" => OcrMode::Automatic,
                "pure_onnx_ocr" => OcrMode::Local,
                _ => OcrMode::System,
            },
            ..Default::default()
        },
        ..Default::default()
    })
}
fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    toml::from_str(&data).map_err(|e| e.to_string())
}
fn transfer(src: &Path, dest: &Path, entry: &Item) -> Result<(), String> {
    let name = &entry.file_name;
    let item = Path::new(name);
    let ext = match item.extension().and_then(|ext| ext.to_str()) {
        Some("jpeg" | "jpg") => "jpg",
        Some("png") => "png",
        _ => return Err("无法读取历史图片格式".into()),
    };
    if item.file_name() != Some(item.as_os_str()) || !name.starts_with("capture-") {
        return Err("无效的历史文件名".into());
    }
    let input = src.join(item);
    let metadata = fs::symlink_metadata(&input).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("历史条目必须是普通图片".into());
    }
    let bytes = fs::read(input).map_err(|e| e.to_string())?;
    let picture = Scene::decode(&bytes)?;
    let stamp = u128::from(entry.created_at_ms) * 1_000_000 + u128::from(entry.id % 1_000_000);
    let copy = archive::write_entry(dest, stamp, ext, &picture, &bytes)?;
    if let Ok(time) = metadata.modified() {
        fs::File::options()
            .write(true)
            .open(copy)
            .and_then(|f| f.set_modified(time))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn import(source: &Path, dest: &Path) -> Result<String, String> {
    let prefs = translate(load(&source.join("config.toml"))?)?;
    let history = source.join("history");
    let index: Index = load(&history.join("index.toml"))?;
    fs::create_dir(dest).map_err(|e| format!("需要全新的目标目录，{e}"))?;
    let folder = dest.join("history");
    fs::create_dir(&folder).map_err(|e| e.to_string())?;
    for entry in &index.entries {
        transfer(&history, &folder, entry)
            .map_err(|e| format!("历史记录 {} 导入失败，{e}", entry.id))?;
    }
    prefs.save(dest)?;
    Ok(format!("已导入配置和 {} 张历史图片", index.entries.len()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_paths_before_opening_files() {
        for name in ["../capture-2.jpg", "capture-1/secret.jpg", "capture-3.txt"] {
            let record = Item {
                id: 1,
                created_at_ms: 1,
                file_name: name.into(),
            };
            assert!(transfer(Path::new("a"), Path::new("b"), &record).is_err());
        }
    }
    #[test]
    fn current_keys() {
        for name in [
            "Option+A",
            "Alt+S",
            "Alt+W",
            "Alt+D",
            "Ctrl+Alt+D",
            "CmdOrCtrl+Shift+P",
        ] {
            assert!(parse(name).is_ok())
        }
    }
}
