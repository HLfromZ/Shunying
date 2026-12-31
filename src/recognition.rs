//! Recognition is local. Model downloads are explicit, fixed inputs only.
use crate::{
    chrome, desktop,
    scene::{Area, Scene},
    settings,
};
use cpui::{Color, Frame, Key, Place, Rect, Style, Ui};
use pure_onnx_ocr::OcrEngineBuilder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};
// Keep the old TOML keys on disk so that a rollback reads the same profile.
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "OcrFlags", into = "OcrFlags")]
pub enum OcrMode {
    Automatic,
    #[default]
    System,
    Local,
    External,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct OcrFlags {
    local: bool,
    external: bool,
    automatic: bool,
}
impl From<OcrFlags> for OcrMode {
    fn from(flags: OcrFlags) -> Self {
        if flags.external {
            Self::External
        } else if flags.automatic {
            Self::Automatic
        } else if flags.local {
            Self::Local
        } else {
            Self::System
        }
    }
}
impl From<OcrMode> for OcrFlags {
    fn from(mode: OcrMode) -> Self {
        Self {
            automatic: mode == OcrMode::Automatic,
            local: mode == OcrMode::Local,
            external: mode == OcrMode::External,
        }
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OcrConfig {
    #[serde(flatten)]
    pub mode: OcrMode,
    pub directory: PathBuf,
    pub executable: String,
    pub weights: String,
}
impl OcrConfig {
    pub fn dir(&self) -> PathBuf {
        if self.directory.as_os_str().is_empty() {
            settings::profile().join("models")
        } else {
            self.directory.clone()
        }
    }
    pub fn installed(&self) -> bool {
        let d = self.dir();
        ["det", "rec"].iter().all(|m| {
            ["inference.onnx", "inference.yml"]
                .iter()
                .all(|n| d.join(m).join(n).is_file())
        })
    }
}
const MODELS: [(&str, &str, &str); 4] = [
    (
        "det",
        "yml",
        "3ac018be6f97499a08faa3bbdeb33640968d9307f6736d152902747a9f259593",
    ),
    (
        "det",
        "onnx",
        "193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8",
    ),
    (
        "rec",
        "yml",
        "66170210bad538e83fff3c4a3867e547d6bf20b50d64b20347c4b913f3034ea1",
    ),
    (
        "rec",
        "onnx",
        "9ef676d6ed3c88256a2d92c640c44f25b0c40947e111b14b8be8f594091563e6",
    ),
];
pub fn install(folder: &Path) -> Result<(), String> {
    for (part, ext, digest) in MODELS {
        let path = folder.join(part);
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let name = format!("inference.{ext}");
        let file = path.join(&name);
        let valid =
            |f: &Path| std::fs::read(f).is_ok_and(|v| format!("{:x}", Sha256::digest(v)) == digest);
        if file.exists() {
            if valid(&file) {
                continue;
            }
            return Err("路径已有其他模型，请选择空目录".into());
        }
        let tmp = path.join(format!("{name}-{}.tmp", std::process::id()));
        let rev = match part {
            "det" => "2ba1506c0380b8f0b03dd142459aac66d4421f6c",
            "rec" => "2612ab37152ae0a677521bae4e1e3d4fb4cf7c30",
            _ => return Err("未知的模型类型".into()),
        };
        let url = format!(
            "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_{part}_onnx/resolve/{rev}/{name}"
        );
        let mut cmd = std::process::Command::new(if cfg!(windows) {
            r"C:\Windows\System32\curl.exe"
        } else {
            "/usr/bin/curl"
        });
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let result = cmd
            .args([
                "-q",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "80",
                "--max-filesize",
                "12582912",
                "-fsSL",
                &url,
                "-o",
            ])
            .arg(&tmp)
            .status();
        if !result.is_ok_and(|c| c.success()) || !valid(&tmp) {
            let _ = std::fs::remove_file(tmp);
            return Err("下载失败或文件已更新，请检查网络和模型版本".into());
        }
        std::fs::rename(tmp, file).map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[derive(Clone)]
pub struct Line {
    pub area: Rect,
    pub text: String,
}
pub fn plain(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn read(src: &Scene, cfg: &OcrConfig) -> Result<Vec<Line>, String> {
    match cfg.mode {
        OcrMode::External => crate::reader_process::read(src, cfg),
        OcrMode::System => system(src),
        OcrMode::Local => local(src, cfg),
        OcrMode::Automatic => match system(src) {
            Err(_) if cfg.installed() => local(src, cfg),
            result => result,
        },
    }
}

fn local(src: &Scene, cfg: &OcrConfig) -> Result<Vec<Line>, String> {
    static MODEL: OnceLock<Mutex<Option<(PathBuf, pure_onnx_ocr::OcrEngine)>>> = OnceLock::new();
    let dir = cfg.dir();
    if !cfg.installed() {
        return Err("请先在偏好设置中下载或选择离线模型".into());
    }
    let mut current = MODEL
        .get_or_init(|| Mutex::new(None))
        .lock()
        .map_err(|_| "识别引擎未就绪")?;
    if current.as_ref().is_none_or(|v| v.0 != dir) {
        let engine = OcrEngineBuilder::new()
            .det_model_dir(dir.join("det"))
            .rec_model_dir(dir.join("rec"))
            .inference_threads(3)
            .build()
            .map_err(|e| e.to_string())?;
        *current = Some((dir, engine))
    }
    let img = image::RgbaImage::from_raw(src.w, src.h, src.rgba()).ok_or("图片为空")?;
    let lines = current
        .as_ref()
        .unwrap()
        .1
        .run_from_image(&image::DynamicImage::ImageRgba8(img))
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter_map(|item| {
            if item.text.trim().is_empty() {
                return None;
            }
            let (mut x, mut y, mut u, mut v) = (src.w as f32, src.h as f32, 0f32, 0f32);
            for p in &item.bounding_box.exterior().0 {
                x = x.min(p.x as f32);
                y = y.min(p.y as f32);
                u = u.max(p.x as f32);
                v = v.max(p.y as f32);
            }
            Some(Line {
                area: Rect::new(x, y, u - x, v - y),
                text: item.text,
            })
        })
        .collect();
    nonempty(lines)
}

fn system(src: &Scene) -> Result<Vec<Line>, String> {
    let factor = if cfg!(windows) {
        (3500. / src.w.max(src.h) as f32).min(1.)
    } else {
        1.
    };
    let small;
    let img = if factor < 1. {
        let (w, h) = (
            (src.w as f32 * factor).max(1.) as u32,
            (src.h as f32 * factor).max(1.) as u32,
        );
        let pixels = (0..w * h)
            .map(|i| {
                src.pixels[(((i / w) as f32 / factor) as usize) * src.w as usize
                    + ((i % w) as f32 / factor) as usize]
            })
            .collect();
        small = Scene { w, h, pixels };
        &small
    } else {
        src
    };
    let lines = desktop::ocr(img)?
        .lines()
        .filter_map(|line| {
            let (numbers, text) = line.split_once('\t')?;
            let [x, y, w, h]: [f32; 4] = numbers
                .split(',')
                .filter_map(|v| v.parse::<f32>().ok())
                .collect::<Vec<_>>()
                .try_into()
                .ok()?;
            Some(Line {
                area: Rect::new(x / factor, y / factor, w / factor, h / factor),
                text: text.to_owned(),
            })
        })
        .collect();
    nonempty(lines)
}
fn nonempty(lines: Vec<Line>) -> Result<Vec<Line>, String> {
    if lines.is_empty() {
        Err("没有识别到文字".into())
    } else {
        Ok(lines)
    }
}
struct PendingRead {
    area: Area,
    result: mpsc::Receiver<Result<Vec<Line>, String>>,
}
#[derive(Default)]
pub struct Selection {
    requested: Option<Area>,
    pending: Option<PendingRead>,
    lines: Vec<Line>,
    pub active: bool,
    from: Option<usize>,
    end: Option<usize>,
    info: String,
    last: Option<((f32, f32), Instant)>,
    pointer: Option<usize>,
    button: Option<Rect>,
    down: Option<(f32, f32)>,
}
impl Selection {
    pub fn leave(&mut self) {
        self.active = false;
        self.from = None;
        self.end = None;
        self.button = None;
    }
    pub fn show(&mut self) {
        self.active = true;
    }
    fn selected(&self, i: usize) -> bool {
        self.from
            .zip(self.end)
            .is_some_and(|(a, b)| (a.min(b)..=a.max(b)).contains(&i))
    }
    fn rect(&self, l: &Line, z: f32, offset: (f32, f32)) -> Rect {
        let a = self.requested.unwrap();
        Rect::new(
            (a.x as f32 + l.area.x) * z + offset.0,
            (a.y as f32 + l.area.y) * z + offset.1,
            l.area.w * z,
            l.area.h * z,
        )
    }
    pub fn update(
        &mut self,
        ui: &mut Ui<'_>,
        base: &Arc<Scene>,
        area: Area,
        transform: (f32, (f32, f32)),
        cfg: &OcrConfig,
        p: Option<(f32, f32)>,
    ) -> Option<String> {
        let (zoom, offset) = transform;
        let changed = self.requested != Some(area);
        if changed {
            self.requested = Some(area);
            self.lines.clear();
            self.from = None;
            self.end = None;
            self.last = None;
            self.info = "正在识别…".into();
        }
        let mut start = changed && self.pending.is_none();
        if let Some(active) = &self.pending {
            let result = match active.result.try_recv() {
                Ok(value) => Some(value),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("识别未完成".into())),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                // While a model is running, only retain the latest requested area.
                start = active.area != area;
                self.pending = None;
                if !start {
                    match result {
                        Ok(lines) => {
                            self.info = format!("{} 行", lines.len());
                            self.lines = lines;
                        }
                        Err(msg) => self.info = msg,
                    }
                }
            }
        }
        if start {
            let (tx, result) = mpsc::sync_channel(1);
            let base = Arc::clone(base);
            let config = cfg.clone();
            let wake = ui.waker();
            self.pending = Some(PendingRead { area, result });
            std::thread::spawn(move || {
                let value = if area == Area::all(base.w, base.h) {
                    read(&base, &config)
                } else {
                    base.crop(area).and_then(|part| read(&part, &config))
                };
                let _ = tx.send(value);
                wake.wake();
            });
        }
        self.pointer = p.and_then(|pt| {
            self.lines
                .iter()
                .position(|l| chrome::hit(self.rect(l, zoom, offset), pt))
        });
        if let Some(point) = p
            && ui.input().pressed
        {
            let double = self.last.is_some_and(|(q, t)| {
                t.elapsed() < Duration::from_millis(370)
                    && (point.0 - q.0).hypot(point.1 - q.1) < 6.
            });
            self.last = Some((point, Instant::now()));
            if double && self.pointer.is_some() {
                self.show()
            }
            if self.active && !self.button.is_some_and(|r| chrome::hit(r, point)) {
                self.from = self.pointer;
                self.end = self.pointer
            }
        }
        if !self.active {
            return None;
        }
        if ui.input().down && self.pointer.is_some() {
            self.end = self.pointer
        }
        if ui.take_key(Key::Escape) || ui.input().secondary {
            self.leave();
            return None;
        }
        let mut result = None;
        let mut copy = ui.take_key(Key::Copy) || ui.take_key(Key::Enter);
        let (w, h) = ui.window_size();
        let width = 506.;
        let x = ((area.x as f32 + area.w as f32 * 0.5) * zoom + offset.0 - width / 2.)
            .clamp(4., (w - width - 4.).max(4.));
        let top = area.y as f32 * zoom + offset.1;
        let bottom = (area.y + area.h) as f32 * zoom + offset.1;
        let y = if bottom + 65. < h {
            bottom + 10.
        } else if top > 66. {
            top - 60.
        } else {
            (h - 56.).max(4.)
        };
        self.button = Some(Rect::new(x, y, width, 50.));
        if ui.input().pressed {
            self.down = p
        }
        let start = self.down;
        let release = ui.input().released;
        if release {
            self.down = None
        }
        let clicked = |b: cpui::Response| {
            b.clicked()
                || release
                    && start.is_some_and(|v| chrome::hit(b.rect(), v))
                    && p.is_some_and(|v| chrome::hit(b.rect(), v))
        };
        ui.overlay(Place::At(x, y))
            .style(Style::row().p(9).gap(7).w(width).items_center())
            .bg_surface()
            .children(|ui| {
                ui.icon(cpui::IconName::WholeWord)
                    .text_color(Color::hex(chrome::ACTIVE));
                ui.text(self.info.chars().take(10).collect::<String>())
                    .text_size(12);
                ui.spacer();
                let ready = !self.lines.is_empty();
                if clicked(
                    ui.button(crate::locale::t("文本面板"))
                        .icon(cpui::IconName::FileText)
                        .small()
                        .disabled(!ready)
                        .response(),
                ) && ready
                {
                    result = Some(plain(&self.lines));
                }
                if clicked(
                    ui.button(crate::locale::t("复制全部"))
                        .small()
                        .disabled(!ready)
                        .response(),
                ) && ready
                {
                    self.from = None;
                    copy = true
                }
                if clicked(
                    ui.button(crate::locale::t("复制选中"))
                        .icon(cpui::IconName::Copy)
                        .primary()
                        .small()
                        .disabled(self.from.is_none())
                        .response(),
                ) && self.from.is_some()
                {
                    copy = true
                }
                if clicked(
                    ui.button(crate::locale::t("返回"))
                        .icon(cpui::IconName::Close)
                        .icon_only()
                        .ghost()
                        .small()
                        .tooltip("Esc")
                        .response(),
                ) {
                    self.leave()
                }
            });
        if copy && !self.lines.is_empty() {
            let content = self
                .lines
                .iter()
                .enumerate()
                .filter(|(i, _)| self.from.is_none() || self.selected(*i))
                .map(|(_, l)| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            self.info = if desktop::copy_text(&content) {
                "已复制"
            } else {
                "剪贴板正忙"
            }
            .into()
        }
        result
    }
    pub fn paint(&self, f: &mut Frame<'_>, z: f32, offset: (f32, f32)) {
        if self.active {
            for (i, line) in self.lines.iter().enumerate() {
                let rect = self.rect(line, z, offset);
                f.rect(
                    rect,
                    Color::hex(0x79b6d7).alpha(if self.selected(i) { 0.48 } else { 0.12 }),
                );
                f.rect(
                    Rect::new(rect.x, rect.y + rect.h, rect.w, 1.5),
                    Color::hex(chrome::ACTIVE),
                );
            }
        }
    }
}

#[test]
fn ocr_profile_remains_compatible() {
    for (options, mode) in [
        ("", OcrMode::System),
        ("local = true", OcrMode::Local),
        ("automatic = true\nlocal = true", OcrMode::Automatic),
        ("external = true\nautomatic = true", OcrMode::External),
    ] {
        let cfg: OcrConfig = toml::from_str(options).unwrap();
        assert_eq!(cfg.mode, mode);
        let stored = toml::to_string(&cfg).unwrap();
        assert_eq!(toml::from_str::<OcrConfig>(&stored).unwrap(), cfg);
        assert!(
            stored.contains("local = ")
                && stored.contains("external = ")
                && stored.contains("automatic = ")
        );
    }
}
