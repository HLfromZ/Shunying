use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RecordingFormat {
    #[default]
    Mp4,
    Gif,
    Avif,
}
impl RecordingFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Gif => "gif",
            Self::Avif => "avif",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingConfig {
    pub format: RecordingFormat,
    pub quality: u8,
    pub mp4_fps: u32,
    pub gif_fps: u32,
    pub avif_fps: u32,
    #[serde(skip)]
    pub window: Option<u32>,
    pub hdr: bool,
    pub cursor: bool,
    pub system_audio: bool,
    pub microphone: bool,
}
impl Default for RecordingConfig {
    fn default() -> Self {
        Self {
            format: RecordingFormat::Mp4,
            quality: 90,
            mp4_fps: 60,
            gif_fps: 15,
            avif_fps: 15,
            window: None,
            hdr: true,
            cursor: false,
            system_audio: false,
            microphone: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub capture: String,
    pub record: String,
    pub pin_clipboard: String,
    pub screen_ink: String,
    pub record_ink: String,
    pub tools: String,
}
impl Default for Keys {
    fn default() -> Self {
        if cfg!(feature = "installed") {
            return Self {
                capture: "Alt+A".into(),
                record: "Alt+W".into(),
                pin_clipboard: if !cfg!(target_os = "macos") {
                    "Ctrl+Shift+P"
                } else {
                    "Alt+S"
                }
                .into(),
                screen_ink: "Ctrl+Alt+D".into(),
                record_ink: if !cfg!(target_os = "macos") {
                    "Ctrl+Alt+D"
                } else {
                    "Alt+D"
                }
                .into(),
                tools: "1234567890".into(),
            };
        }
        Self {
            capture: "Ctrl+Alt+Shift+D".into(),
            record: "Ctrl+Alt+Shift+E".into(),
            pin_clipboard: "Ctrl+Alt+Shift+P".into(),
            screen_ink: "Ctrl+Alt+Shift+I".into(),
            record_ink: "Ctrl+Alt+Shift+I".into(),
            tools: "1234567890".into(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkeys: Keys,
    pub capture_cursor: bool,
    pub recording: RecordingConfig,
    pub ask_name: bool,
    pub all_displays: bool,
    pub hdr: bool,
    pub quality: u8,
    pub png: bool,
    pub clipboard_png: bool,
    pub saved_seconds: u32,
    pub names: crate::naming::Names,
    pub annotations: crate::editor::Preferences,
    pub history: bool,
    pub history_days: u16,
    pub silent_ocr: bool,
    pub directory: PathBuf,
    pub language: String,
    pub ocr: crate::recognition::OcrConfig,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: Keys::default(),
            capture_cursor: false,
            recording: RecordingConfig::default(),
            ask_name: false,
            all_displays: true,
            hdr: true,
            quality: 97,
            png: false,
            clipboard_png: false,
            saved_seconds: 3,
            names: Default::default(),
            annotations: Default::default(),
            history: false,
            history_days: 0,
            silent_ocr: false,
            directory: PathBuf::new(),
            language: "zh-CN".into(),
            ocr: Default::default(),
        }
    }
}
impl RecordingConfig {
    pub fn rate(&self) -> u32 {
        match self.format {
            RecordingFormat::Mp4 => self.mp4_fps,
            RecordingFormat::Gif => self.gif_fps,
            RecordingFormat::Avif => self.avif_fps,
        }
        .clamp(1, 60)
    }
    pub fn set_rate(&mut self, v: u32) {
        match self.format {
            RecordingFormat::Mp4 => self.mp4_fps = v,
            RecordingFormat::Gif => self.gif_fps = v,
            RecordingFormat::Avif => self.avif_fps = v,
        }
    }
}
impl Settings {
    pub fn output(&self, base: &std::path::Path) -> PathBuf {
        if self.directory.as_os_str().is_empty() {
            base.to_path_buf()
        } else {
            self.directory.clone()
        }
    }

    pub fn load(dir: &std::path::Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let file = dir.join("profile.toml");
        if !file.exists() {
            let s = Self::default();
            s.save(dir)?;
            return Ok(s);
        }
        let mut v: Self =
            toml::from_str(&std::fs::read_to_string(file).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        v.saved_seconds = v.saved_seconds.min(60);
        v.annotations.normalize();
        v.recording.quality = v.recording.quality.clamp(1, 100);
        v.recording.mp4_fps = v.recording.mp4_fps.clamp(1, 60);
        v.quality = v.quality.clamp(1, 100);
        if !matches!(v.history_days, 0 | 7 | 30 | 90) {
            v.history_days = 0;
        }
        Ok(v)
    }
    pub fn save(&self, dir: &std::path::Path) -> Result<(), String> {
        use std::io::Write;
        let bytes = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!(
            ".profile-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(&tmp).map_err(|e| e.to_string())?;
        let result = f.write_all(bytes.as_bytes()).and_then(|_| f.flush());
        drop(f);
        result
            .and_then(|_| std::fs::rename(&tmp, dir.join("profile.toml")))
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })
            .map_err(|e| e.to_string())
    }
}
pub fn profile() -> PathBuf {
    let installed = cfg!(feature = "installed");
    std::env::var_os(if installed {
        "SHUNYING_HOME"
    } else {
        "SHUNYING_LAB_HOME"
    })
    .map(PathBuf::from)
    .unwrap_or_else(|| {
        if cfg!(target_os = "linux") {
            return std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| {
                    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
                })
                .join(if installed {
                    "shunying"
                } else {
                    "shunying-lab"
                });
        }
        let path = if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        };
        PathBuf::from(std::env::var_os(path).unwrap_or_default()).join(if cfg!(windows) {
            if installed {
                "Shunying/UserData"
            } else {
                "ShunyingLab02"
            }
        } else {
            if installed {
                "Library/Application Support/Shunying"
            } else {
                "Library/Application Support/ShunyingLab02"
            }
        })
    })
}
pub fn file(dir: &std::path::Path, ext: &str) -> PathBuf {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    dir.join(format!("瞬影_{n}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_and_animation_rates_are_independent() {
        let mut p = RecordingConfig::default();
        p.set_rate(50);
        p.format = RecordingFormat::Gif;
        p.set_rate(23);
        p.format = RecordingFormat::Avif;
        p.set_rate(60);
        for (f, rate) in [
            (RecordingFormat::Avif, 60),
            (RecordingFormat::Gif, 23),
            (RecordingFormat::Mp4, 50),
        ] {
            p.format = f;
            assert_eq!(p.rate(), rate)
        }
    }
}

#[test]
fn profile_roundtrip_preserves_mode_and_keys() {
    let path = file(&std::env::temp_dir(), "profile-test");
    let mut s = Settings::load(&path).unwrap();
    s.ocr.mode = crate::recognition::OcrMode::External;
    s.quality = 100;
    assert!(
        !toml::from_str::<Settings>("png = true")
            .unwrap()
            .clipboard_png
    );
    s.clipboard_png = true;
    s.history = true;
    s.hotkeys.record_ink = s.hotkeys.screen_ink.clone();
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), s);
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 1);
    std::fs::remove_file(path.join("profile.toml")).unwrap();
    std::fs::remove_dir(path).unwrap();
}
