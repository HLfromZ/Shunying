//! User authored names, paths, OCR text and marks are always passed through.
use std::{cell::Cell, collections::HashMap, sync::OnceLock};
pub const LANGUAGES: [(&str, &str); 12] = [
    ("system", "系统 · System"),
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
    ("en-US", "English"),
    ("ja-JP", "日本語"),
    ("de-DE", "Deutsch"),
    ("fr-FR", "Français"),
    ("ko-KR", "한국어"),
    ("pt-BR", "Português"),
    ("es-ES", "Español"),
    ("it-IT", "Italiano"),
    ("ru-RU", "Русский"),
];
thread_local! {static LANGUAGE:Cell<usize>=const{Cell::new(0)}}
fn column(locale: &str) -> usize {
    let locale = locale.to_lowercase().replace('_', "-");
    if locale.starts_with("zh")
        && ["tw", "hk", "mo", "hant"]
            .iter()
            .any(|v| locale.contains(v))
    {
        return 1;
    }
    LANGUAGES[1..]
        .iter()
        .position(|v| locale.starts_with(&v.0[..2]))
        .unwrap_or(2)
}
pub fn select(locale: &str) {
    let mut locale = locale.to_owned();
    if locale == "system" {
        unsafe extern "C" {
            fn sy_language(dst: *mut u8, n: i32);
        }
        let mut data = [0u8; 128];
        unsafe { sy_language(data.as_mut_ptr(), 128) }
        locale = String::from_utf8_lossy(&data)
            .trim_end_matches('\0')
            .to_owned()
    }
    LANGUAGE.set(column(&locale))
}
fn dictionary() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static TEXT: OnceLock<HashMap<&str, Vec<&str>>> = OnceLock::new();
    TEXT.get_or_init(|| {
        include_str!("translations.psv")
            .lines()
            .map(|row| {
                let fields: Vec<_> = row.split('|').collect();
                (fields[0], fields)
            })
            .collect()
    })
}
pub fn t(s: &str) -> &str {
    let i = LANGUAGE.get();
    if i == 0 {
        return s;
    }
    let key = match s {
        "开始截图" | "截取屏幕" => "截图",
        "退出实验版" => "退出瞬影",
        "剪贴板贴图" => "贴出剪贴板图片",
        "显示或隐藏录制标注工具栏" => "录制标注工具栏",
        "贴图 T" => "贴图",
        "识别文字 O" => "识别",
        "全向拼接" => "滚动截图",
        "调整范围" => "截图",
        "鼠标穿透" => "贴图穿透",
        "复制 ↵" => "复制",
        "取消  Esc" => "取消",
        "快捷键设置" => "快捷键",
        _ => s,
    };
    dictionary()
        .get(key)
        .and_then(|items| items.get(i))
        .copied()
        .unwrap_or(s)
}
#[test]
fn languages_have_consistent_columns() {
    assert_eq!(column("zh_Hant_HK"), 1);
    let data = dictionary();
    assert_eq!(data.len(), include_str!("translations.psv").lines().count());
    for choices in data.values() {
        assert_eq!(choices.len(), LANGUAGES.len() - 1);
        assert!(choices.iter().all(|v| !v.is_empty()))
    }
    for (i, (locale, _)) in LANGUAGES.iter().skip(1).enumerate() {
        select(locale);
        assert_eq!(t("截图"), data["截图"][i]);
    }
    select("zh-CN")
}
