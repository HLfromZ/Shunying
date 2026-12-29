use crate::{chrome, desktop, platform, settings::Settings, shell};
use cpui::{Color, IconName as Icon};
use cpui::{Key, Ui};
use std::path::{Path, PathBuf};
pub enum Page {
    Home,
    Save(SaveAs),
    Library(crate::archive::Library),
    Prefs(Preferences),
    Text(Results),
}
pub struct Preferences {
    updates: crate::updates::Updates,
    pub other: bool,
    folder: String,
    start: bool,
    changed: String,
    download: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}
impl Preferences {
    pub fn new(p: &Settings) -> Self {
        Self {
            updates: Default::default(),
            other: false,
            download: None,
            folder: p.directory.to_string_lossy().into(),
            start: platform::login(None).unwrap_or(false),
            changed: String::new(),
        }
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>, s: &mut Settings, base: &Path) -> bool {
        let close = ui.take_key(Key::Escape);
        let old = (
            s.capture_cursor,
            s.all_displays,
            s.png,
            s.hdr,
            s.quality,
            s.history,
            s.history_days,
            s.silent_ocr,
            s.ask_name,
        );
        if let Some(rx) = &self.download
            && let Ok(status) = rx.try_recv()
        {
            self.download = None;
            self.changed = status
                .map(|_| "本地模型已就绪".to_owned())
                .unwrap_or_else(|e| e)
        }
        ui.column().w_fill().h_fill().p(24).gap(12).children(|ui| {
            shell::title(
                ui,
                if self.other {
                    "识别与语言"
                } else {
                    "截图与保存"
                },
            );
            if !self.other {
                shell::group(ui, "图像");
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(6)
                    .h(34)
                    .children(|ui| {
                        shell::label(ui, "图片格式");
                        for (png, label) in [(false, "JPEG"), (true, "PNG")] {
                            let b = ui.button(label).w(76);
                            if (if s.png == png { b.primary() } else { b }).clicked() {
                                s.png = png
                            }
                        }
                        ui.spacer();
                        ui.checkbox(&mut s.hdr, crate::locale::t("保留 HDR"));
                    });
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(6)
                    .h(32)
                    .disabled(s.png)
                    .children(|ui| {
                        shell::label(ui, "JPEG 质量");
                        ui.text(format!("{} %", s.quality))
                            .text_color(Color::hex(chrome::ACTIVE))
                            .w(70);
                        s.quality =
                            shell::level(ui, "JPEG 质量", s.quality as u32, 1..=100, !s.png) as u8;
                    });
                ui.row()
                    .w_fill()
                    .gap(24)
                    .items_center()
                    .h(30)
                    .children(|ui| {
                        ui.checkbox(&mut s.all_displays, crate::locale::t("同时定格多屏"));
                        ui.checkbox(
                            &mut s.capture_cursor,
                            crate::locale::t("截图时包含鼠标指针"),
                        );
                    });
                shell::group(ui, "保存位置");
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    let submit = ui
                        .text_input(&mut self.folder)
                        .w_fill()
                        .placeholder("留空时保存在瞬影目录")
                        .aria_label("保存位置")
                        .submitted();
                    let pick = ui
                        .button(crate::locale::t("选择"))
                        .icon(Icon::Folder)
                        .clicked();
                    let picked = if pick { platform::folder() } else { None };
                    if let Some(ref dir) = picked {
                        self.folder = dir.to_string_lossy().into_owned()
                    }
                    if ui
                        .button(crate::locale::t("应用"))
                        .disabled(self.folder == s.directory.to_string_lossy())
                        .clicked()
                        || submit
                        || picked.is_some()
                    {
                        let path = PathBuf::from(self.folder.trim());
                        if path.as_os_str().is_empty() || path.is_absolute() && path.is_dir() {
                            s.directory = path;
                            self.changed = s
                                .save(base)
                                .map(|_| "已更新保存位置".into())
                                .unwrap_or_else(|v| v);
                        } else {
                            self.changed = "请选择已有文件夹".into()
                        }
                    }
                });
                ui.checkbox(
                    &mut s.ask_name,
                    crate::locale::t("每次保存图片前选择位置和文件名"),
                );
                ui.row().w_fill().gap(10).items_center().children(|ui| {
                    ui.checkbox(&mut s.history, crate::locale::t("保存截图历史"));
                    if s.history {
                        ui.spacer();
                        ui.text("自动清理").muted().text_size(12);
                        let periods = [
                            (0u16, "不自动清理"),
                            (7, "保留 7 天"),
                            (30, "保留 30 天"),
                            (90, "保留 90 天"),
                        ];
                        if ui.combobox(&mut s.history_days, &periods).w(148).changed() {
                            self.changed = if s.history_days == 0 {
                                "已关闭自动清理"
                            } else {
                                "下次启动或写入历史时清理过期副本，另存的图片不受影响。"
                            }
                            .into()
                        }
                    }
                });
                shell::group(ui, "启动");
                let was = self.start;
                ui.checkbox(&mut self.start, crate::locale::t("登录系统时在后台启动"));
                if was != self.start
                    && let Err(e) = platform::login(Some(self.start))
                {
                    self.start = was;
                    self.changed = e
                }
            } else {
                shell::group(ui, "文字识别");
                ui.row()
                    .gap(6)
                    .items_center()
                    .w_fill()
                    .h(36)
                    .children(|ui| {
                        shell::label(ui, "识别引擎");
                        for (v, txt) in ["自动", "系统", "PP-OCR", "FrankenOCR"].iter().enumerate()
                        {
                            let select = if s.ocr.external {
                                3
                            } else if s.ocr.automatic {
                                0
                            } else if s.ocr.local {
                                2
                            } else {
                                1
                            };
                            if shell::segment(ui, txt, select == v) {
                                s.ocr.external = v == 3;
                                s.ocr.automatic = v == 0;
                                s.ocr.local = v == 2;
                                if let Err(e) = s.save(base) {
                                    self.changed = e;
                                }
                            }
                        }
                    });
                if s.ocr.external {
                    ui.text(crate::locale::t(
                        "只选择可信的本地程序。识别时会把选区图片传给它。",
                    ))
                    .muted()
                    .text_size(12);
                    ui.text_input(&mut s.ocr.executable)
                        .placeholder("focr 程序完整路径")
                        .w_fill();
                    ui.text_input(&mut s.ocr.weights)
                        .placeholder("可选的 .focrq 模型完整路径")
                        .w_fill();
                    if ui.button(crate::locale::t("应用")).small().clicked() {
                        self.changed = s
                            .save(base)
                            .map(|_| "已保存识别设置".into())
                            .unwrap_or_else(|e| e);
                    }
                } else if s.ocr.local || s.ocr.automatic {
                    ui.row().gap(10).items_center().children(|ui| {
                        if ui.button(crate::locale::t("模型目录")).small().clicked()
                            && let Some(path) = platform::folder()
                        {
                            s.ocr.directory = path;
                            let _ = s.save(base);
                        }
                        if s.ocr.installed() {
                            ui.text(crate::locale::t("已就绪")).text_size(12);
                        } else if ui
                            .button(crate::locale::t("下载模型"))
                            .small()
                            .disabled(self.download.is_some())
                            .clicked()
                        {
                            let dir = s.ocr.dir();
                            let (tx, rx) = std::sync::mpsc::channel();
                            let wake = ui.waker();
                            self.download = Some(rx);
                            self.changed = "正在下载 PP-OCRv6 识别模型…".into();
                            std::thread::spawn(move || {
                                let _ = tx.send(crate::recognition::install(&dir));
                                wake.wake()
                            });
                        }
                    });
                    if s.ocr.automatic {
                        ui.text(crate::locale::t(
                            "优先使用系统，识别失败后尝试已下载的 PP-OCR。",
                        ))
                        .muted()
                        .text_size(12);
                    }
                }
                ui.checkbox(&mut s.silent_ocr, crate::locale::t("静默识别选区文字"));
                ui.text(crate::locale::t("按 O 后拖选文字，或双击静默识别的行。"))
                    .muted()
                    .text_size(12);
                shell::gap(ui, 6);
                shell::group(ui, "界面");
                ui.row().gap(6).items_center().children(|ui| {
                    shell::label(ui, "语言");
                    let options = crate::locale::LANGUAGES;
                    let mut code = s.language.as_str();
                    if ui.combobox(&mut code, &options).w(210).changed() {
                        crate::locale::select(code);
                        s.language = code.to_owned();
                        if let Err(e) = s.save(base) {
                            self.changed = e
                        }
                        ui.request_repaint();
                    }
                });
            }

            ui.spacer();
            if !self.changed.is_empty() {
                ui.text(&self.changed)
                    .text_color(Color::hex(chrome::ACTIVE))
                    .text_size(13);
            }
            self.updates.ui(ui);
        });
        if old
            != (
                s.capture_cursor,
                s.all_displays,
                s.png,
                s.hdr,
                s.quality,
                s.history,
                s.history_days,
                s.silent_ocr,
                s.ask_name,
            )
            && let Err(e) = s.save(base)
        {
            self.changed = e
        }
        close
    }
}
#[derive(Default)]
pub struct Results {
    pub text: String,
    selection: String,
    note: String,
    lines: bool,
}
impl Results {
    pub fn new(text: String) -> Self {
        Self {
            text,
            ..Default::default()
        }
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let mut close = ui.take_key(Key::Escape);
        ui.column().w_fill().h_fill().p(24).gap(16).children(|ui| {
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                shell::title(ui, "识别结果");
                ui.text(format!("{} 行", self.text.lines().count())).muted();
                ui.spacer();
                if ui
                    .button(crate::locale::t(if self.lines {
                        "文本面板"
                    } else {
                        "逐行复制"
                    }))
                    .ghost()
                    .clicked()
                {
                    self.lines = !self.lines
                }
                if ui.button(crate::locale::t("返回")).clicked() {
                    close = true
                }
            });
            let mut copy = None;
            let rows = ((ui.window_size().1 - 185.) / 22.).floor().clamp(7., 46.) as u32;
            if self.lines {
                ui.scroll().w_fill().h_fill().children(|ui| {
                    for line in self.text.lines() {
                        if ui.button(line).w_fill().ghost().clicked() {
                            copy = Some(line.to_owned())
                        }
                    }
                });
            } else {
                let response = ui
                    .text_input(&mut self.text)
                    .multiline(rows)
                    .w_fill()
                    .response();
                if response.changed() {
                    self.selection.clear()
                }
                if let Some(sel) = ui.text_selection(&response)
                    && let Some(slice) = self.text.get(sel.range())
                    && !slice.is_empty()
                {
                    self.selection = slice.to_owned()
                }
            }
            ui.row().items_center().gap(12).children(|ui| {
                if ui
                    .button(crate::locale::t("复制全部"))
                    .icon(Icon::Copy)
                    .primary()
                    .clicked()
                {
                    copy = Some(self.text.clone())
                }
                if ui
                    .button(crate::locale::t("复制选中"))
                    .disabled(self.selection.is_empty())
                    .clicked()
                {
                    copy = Some(self.selection.clone())
                }
                ui.text(&self.note).muted();
            });
            if let Some(payload) = copy {
                self.note = if desktop::copy_text(&payload) {
                    "已复制"
                } else {
                    "剪贴板正忙"
                }
                .into()
            }
        });
        close
    }
}

pub struct SaveAs {
    history: Option<crate::archive::Pending>,
    root: PathBuf,
    ext: &'static str,
    stem: String,
    bytes: Vec<u8>,
    dimensions: (u32, u32),
    note: String,
}
pub struct WriteImage {
    history: Option<crate::archive::Pending>,
    path: PathBuf,
    bytes: Vec<u8>,
    dimensions: (u32, u32),
}
impl SaveAs {
    pub fn new(root: PathBuf, png: bool, bytes: Vec<u8>, w: u32, h: u32) -> Self {
        let ext = if png { "png" } else { "jpg" };
        let stem = crate::settings::file(&root, ext)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        Self {
            root,
            history: None,
            stem,
            ext,
            bytes,
            dimensions: (w, h),
            note: String::new(),
        }
    }
    pub(crate) fn with_history(mut self, history: Option<crate::archive::Pending>) -> Self {
        self.history = history;
        self
    }
    fn path(&self) -> Result<PathBuf, String> {
        let stem = self.stem.trim();
        if stem.is_empty()
            || stem.contains(['/', '\\', '\0', '<', '>', ':', '"', '|', '?', '*'])
            || stem.ends_with('.')
        {
            return Err("文件名无效".into());
        }
        let name = if stem
            .to_ascii_lowercase()
            .ends_with(&format!(".{}", self.ext))
        {
            stem.to_owned()
        } else {
            format!("{stem}.{}", self.ext)
        };
        let p = self.root.join(name);
        if p.exists() {
            return Err("已有同名文件，请换一个名字".into());
        }
        Ok(p)
    }
    pub fn destination(self) -> Result<WriteImage, String> {
        Ok(WriteImage {
            path: self.path()?,
            history: self.history,
            bytes: self.bytes,
            dimensions: self.dimensions,
        })
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>) -> Option<Option<WriteImage>> {
        let mut exit = ui.take_key(Key::Escape).then_some(None);
        ui.column().w_fill().p(25).gap(16).children(|ui| {
            shell::title(ui, "保存图片");
            ui.text(format!(
                "{} × {}   ·   {}",
                self.dimensions.0,
                self.dimensions.1,
                self.ext.to_uppercase()
            ))
            .muted();
            ui.row().gap(8).w_fill().items_center().children(|ui| {
                if ui
                    .button(crate::locale::t("选择位置"))
                    .icon(Icon::Folder)
                    .clicked()
                    && let Some(path) = platform::folder()
                {
                    self.root = path
                }
                ui.text(self.root.to_string_lossy().to_string())
                    .w_fill()
                    .text_size(13);
            });
            shell::group(ui, "文件名");
            let submit = ui
                .text_input(&mut self.stem)
                .w_fill()
                .aria_label("文件名")
                .submitted();
            ui.row().gap(10).items_center().children(|ui| {
                if ui
                    .button(crate::locale::t("保存"))
                    .icon(Icon::Save)
                    .primary()
                    .clicked()
                    || submit
                {
                    match self.path() {
                        Ok(path) => {
                            exit = Some(Some(WriteImage {
                                path,
                                bytes: std::mem::take(&mut self.bytes),
                                history: self.history.take(),
                                dimensions: self.dimensions,
                            }))
                        }
                        Err(e) => self.note = e,
                    }
                }
                if ui.button(crate::locale::t("取消")).clicked() {
                    exit = Some(None)
                }
                ui.text(&self.note).muted();
            });
        });
        exit
    }
}
impl WriteImage {
    pub fn write(self) -> Result<String, String> {
        use std::{fs::File, io::Write};
        let path = &self.path;
        let mut target = File::create_new(path).map_err(|e| e.to_string())?;
        if let Err(error) = target.write_all(&self.bytes).and_then(|_| target.flush()) {
            drop(target);
            let _ = std::fs::remove_file(path);
            return Err(error.to_string());
        }
        drop(target);
        if let Some(entry) = self.history
            && let Err(e) = entry.commit(&self.bytes)
        {
            crate::studio::trace(format!("history write failed {e}"));
            return Ok(format!("图片已保存，历史副本写入失败 · {}", path.display()));
        }
        Ok(format!(
            "已保存  {} × {}   {}",
            self.dimensions.0,
            self.dimensions.1,
            path.display()
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_is_created_only_after_success() {
        let home = std::env::temp_dir().join(format!(
            "sy-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&home).unwrap();
        let img = crate::scene::Scene::chart();
        let prefs = Settings::default();
        let pending = |prefs| crate::archive::Pending::prepare(&home, &img, prefs, true);
        assert!(pending(&prefs).is_none());
        let prefs = Settings {
            history: true,
            ..Settings::default()
        };
        let form = || {
            SaveAs::new(home.clone(), false, vec![1, 2, 3], img.w, img.h)
                .with_history(pending(&prefs))
        };
        drop(form());
        let out = form().destination().unwrap();
        std::fs::write(&out.path, b"existing").unwrap();
        assert!(out.write().is_err());
        let folder = home.join("history");
        assert!(!folder.exists());
        let mut success = form();
        success.stem = "saved".to_owned();
        success.destination().unwrap().write().unwrap();
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn save_name_and_collision() {
        let home = std::env::temp_dir();
        let mut form = SaveAs::new(home.clone(), true, vec![11, 2, 3], 1, 1);
        let expected = form.path().unwrap();
        form.stem = "../other".into();
        assert!(form.path().is_err());
        form.stem = expected.file_name().unwrap().to_string_lossy().into_owned();
        let mut other = SaveAs::new(home, true, vec![4], 1, 1);
        other.stem = form.stem.clone();
        form.destination().unwrap().write().unwrap();
        assert!(other.destination().is_err());
        assert_eq!(std::fs::read(&expected).unwrap(), [11, 2, 3]);
        std::fs::remove_file(expected).unwrap()
    }
}
