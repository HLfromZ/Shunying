//! Per-profile history. Only managed entries can be removed by the UI.
use crate::{locale::t, shell};
use crate::{scene::Scene, settings::Settings};
use cpui::{Bitmap, IconName as Icon, Key, Ui};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Copy, Clone, PartialEq)]
pub enum Operation {
    Copy,
    Save,
    Pin,
    Edit,
    Scan,
    Text,
    Close,
}
struct Entry {
    file: PathBuf,
    preview: Option<Bitmap>,
    detail: String,
}
#[derive(Default)]
pub struct Library {
    entries: Vec<Entry>,
    page: usize,
    confirm: Option<usize>,
    note: String,
}
fn root(dir: &Path) -> PathBuf {
    dir.join("history")
}
#[cfg(test)]
pub fn store(dir: &Path, img: &Scene, settings: &Settings, binary: &[u8]) -> Result<(), String> {
    if let Some(entry) = Pending::prepare(dir, img, settings, true) {
        entry.commit(binary)?;
    }
    Ok(())
}

/// Preparing an output has no filesystem side effects. Only a successful
/// destination consumes this ticket. Cancelling simply drops it.
pub(crate) struct Pending {
    directory: PathBuf,
    preview: image::RgbaImage,
    extension: &'static str,
    days: u16,
    quality: u8,
}
impl Pending {
    pub fn prepare(dir: &Path, img: &Scene, settings: &Settings, remember: bool) -> Option<Self> {
        (remember && settings.history).then(|| Self {
            directory: dir.to_owned(),
            preview: thumb(img, 120, 76),
            extension: if settings.png || !img.fits_jpeg() {
                "png"
            } else {
                "jpg"
            },
            days: settings.history_days,
            quality: settings.quality,
        })
    }
    pub fn commit(self, bytes: &[u8]) -> Result<(), String> {
        let folder = root(&self.directory);
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        if !real_directory(&folder) {
            return Err("历史目录不可用".into());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        write_pair(&folder, now, self.extension, &self.preview, bytes)?;
        expire(&self.directory, self.days);
        Ok(())
    }
    fn store_image(self, image: &Scene) -> Result<(), String> {
        let bytes = if self.extension == "png" {
            image.png()?
        } else {
            image.encode(self.quality)?
        };
        self.commit(&bytes)
    }
}

// One encoder, at most two waiting captures. Draining on exit prevents
// successful copies and pins from losing their history when quitting.
enum Source {
    Image(std::sync::Arc<Scene>),
    Encoded(Vec<u8>),
}
type EntryJob = (Pending, Source);
#[derive(Default)]
pub struct Writer {
    send: Option<std::sync::mpsc::SyncSender<EntryJob>>,
    handle: Option<std::thread::JoinHandle<()>>,
}
impl Writer {
    fn push(&mut self, entry: Pending, source: Source) {
        let sender = self.send.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<EntryJob>(2);
            self.handle = Some(std::thread::spawn(move || {
                for (entry, source) in rx {
                    let result = match source {
                        Source::Image(img) => entry.store_image(&img),
                        Source::Encoded(bytes) => entry.commit(&bytes),
                    };
                    if let Err(e) = result {
                        crate::studio::trace(format!("history write failed {e}"))
                    }
                }
            }));
            tx
        });
        if sender.send((entry, source)).is_err() {
            crate::studio::trace("history thread stopped".into());
        }
    }
    pub fn pin(&mut self, entry: Pending, scene: std::sync::Arc<Scene>) {
        self.push(entry, Source::Image(scene))
    }
    pub fn copy(
        &mut self,
        entry: Pending,
        scene: std::sync::Arc<Scene>,
        image: &mut crate::clipboard::Image,
    ) {
        let bytes = if entry.extension == "png" {
            image.png.take()
        } else {
            image.jpeg.take()
        };
        self.push(
            entry,
            bytes.map(Source::Encoded).unwrap_or(Source::Image(scene)),
        )
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.send.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub(crate) fn real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return false;
            }
        }
        m.is_dir()
    })
}
/// Never traverse links or delete standalone exports. Both image and
/// thumbnail must be regular files belonging to this application's history.
pub fn expire(dir: &Path, days: u16) {
    if !matches!(days, 7 | 30 | 90) {
        return;
    }
    let Some(cutoff) =
        SystemTime::now().checked_sub(std::time::Duration::from_secs(u64::from(days) * 86400))
    else {
        return;
    };
    let folder = root(dir);
    if !real_directory(&folder) {
        return;
    }
    let Ok(files) = fs::read_dir(&folder) else {
        return;
    };
    for file in files.flatten() {
        let path = file.path();
        if !is_entry(&path) || !file.file_type().is_ok_and(|f| f.is_file()) {
            continue;
        }
        if !file
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < cutoff)
        {
            continue;
        }
        let thumbnail = path.with_extension("thumb");
        if fs::symlink_metadata(thumbnail).is_ok_and(|m| m.is_file())
            && let Err(e) = remove(&path)
        {
            crate::studio::trace(format!("history expiry failed {e}"))
        }
    }
}
#[cfg(feature = "installed")]
pub(crate) fn write_entry(
    folder: &Path,
    stamp: u128,
    ext: &str,
    img: &Scene,
    binary: &[u8],
) -> Result<PathBuf, String> {
    write_pair(folder, stamp, ext, &thumb(img, 120, 76), binary)
}
fn write_pair(
    folder: &Path,
    stamp: u128,
    ext: &str,
    small: &image::RgbaImage,
    binary: &[u8],
) -> Result<PathBuf, String> {
    let prefix = format!("shot-{stamp}");
    let file = folder.join(format!("{prefix}.{ext}"));
    let mut buf = Vec::new();
    use image::ImageEncoder;
    image::codecs::png::PngEncoder::new(&mut buf)
        .write_image(
            small.as_raw(),
            small.width(),
            small.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    let thumbnail = folder.join(format!("{prefix}.thumb"));
    write_new(&thumbnail, &buf)?;
    write_new(&file, binary).inspect_err(|_| {
        let _ = fs::remove_file(thumbnail);
    })?;
    Ok(file)
}
fn write_new(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut f = fs::File::create_new(path).map_err(|e| e.to_string())?;
    if let Err(e) = f.write_all(data) {
        let _ = fs::remove_file(path);
        return Err(e.to_string());
    }
    Ok(())
}
pub fn thumb(img: &Scene, width: u32, height: u32) -> image::RgbaImage {
    let zoom = (width as f32 / img.w as f32).min(height as f32 / img.h as f32);
    let (w, h) = (
        (img.w as f32 * zoom).round().max(1.) as u32,
        (img.h as f32 * zoom).round().max(1.) as u32,
    );
    image::RgbaImage::from_fn(w, h, |x, y| {
        let (sx, sy) = (
            (x as u64 * img.w as u64 / w as u64) as u32,
            (y as u64 * img.h as u64 / h as u64) as u32,
        );
        let p = img.pixels[(sy * img.w + sx) as usize];
        if p == crate::scene::GAP {
            return image::Rgba([0; 4]);
        }
        let [r, g, b] = p.map(crate::scene::srgb);
        image::Rgba([r, g, b, 255])
    })
}
fn is_entry(p: &Path) -> bool {
    let Some(stem) = p
        .file_stem()
        .and_then(|v| v.to_str())
        .and_then(|s| s.strip_prefix("shot-"))
    else {
        return false;
    };
    stem.len() >= 12
        && stem.bytes().all(|v| v.is_ascii_digit())
        && matches!(p.extension().and_then(|s| s.to_str()), Some("png" | "jpg"))
}
fn remove(file: &Path) -> std::io::Result<()> {
    if is_entry(file) {
        fs::remove_file(file)?;
        let _ = fs::remove_file(file.with_extension("thumb"));
    }
    Ok(())
}
impl Library {
    pub fn open(dir: &Path) -> Self {
        let mut entries = vec![];
        if real_directory(&root(dir))
            && let Ok(files) = fs::read_dir(root(dir))
        {
            for f in files.flatten() {
                let path = f.path();
                if is_entry(&path) && f.file_type().is_ok_and(|t| t.is_file()) {
                    let size = f.metadata().map_or(0, |v| v.len()) / 1024;
                    let time = f
                        .metadata()
                        .ok()
                        .and_then(|d| d.modified().ok())
                        .and_then(|t| t.elapsed().ok())
                        .map(|t| {
                            let secs = t.as_secs();
                            if secs < 60 {
                                "刚刚".to_owned()
                            } else if secs < 3600 {
                                format!("{} 分钟前", secs / 60)
                            } else if secs < 86400 {
                                format!("{} 小时前", secs / 3600)
                            } else {
                                format!("{} 天前", secs / 86400)
                            }
                        })
                        .unwrap_or_default();
                    entries.push(Entry {
                        file: path,
                        preview: None,
                        detail: format!("{time}  ·  {size} KB"),
                    });
                }
            }
        }
        entries.sort_by(|a, b| b.file.cmp(&a.file));
        Self {
            entries,
            ..Default::default()
        }
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>, dir: &Path) -> Option<(Operation, PathBuf)> {
        let mut action = None;
        let mut delete = None;
        if ui.take_key(Key::Escape) {
            return Some((Operation::Close, PathBuf::new()));
        }
        let count = self.entries.len();
        let per_page = ((ui.window_size().1 - 146.) / 95.).floor().max(3.) as usize;
        self.page = self.page.min(count.max(1).div_ceil(per_page) - 1);
        let mut step = 0i32;
        if ui.take_key(Key::PageUp) {
            step = -1
        }
        if ui.take_key(Key::PageDown) {
            step = 1
        }
        ui.column().w_fill().h_fill().gap(9).p(24).children(|ui| {
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                shell::title(ui, "截图历史");
                ui.text(format!("{count}")).muted();
                ui.spacer();
                if ui
                    .button(t("打开目录"))
                    .icon(Icon::Folder)
                    .ghost()
                    .small()
                    .clicked()
                {
                    let path = root(dir);
                    if fs::create_dir_all(&path).is_ok() {
                        crate::studio::open_dir(&path)
                    }
                }
                if ui
                    .button(t(if self.confirm == Some(usize::MAX) {
                        "确认清空"
                    } else {
                        "清空"
                    }))
                    .icon(Icon::Trash)
                    .small()
                    .disabled(count == 0)
                    .clicked()
                {
                    delete = Some(usize::MAX)
                }
            });
            shell::rule(ui);
            if count == 0 {
                ui.spacer();
                ui.column().w_fill().gap(10).items_center().children(|ui| {
                    ui.icon(Icon::FileImage)
                        .text_color(cpui::Color::hex(crate::chrome::ACTIVE));
                    ui.heading("暂无截图");
                    ui.text("复制、保存或贴图后会在这里留下记录。可在「截图与保存」中关闭。")
                        .muted()
                        .text_size(12);
                });
            }
            for (i, entry) in self
                .entries
                .iter_mut()
                .enumerate()
                .skip(self.page * per_page)
                .take(per_page)
            {
                if entry.preview.is_none()
                    && let Ok(data) = fs::read(entry.file.with_extension("thumb"))
                    && let Ok(im) = image::load_from_memory(&data)
                {
                    let img = im.into_rgba8();
                    entry.preview = Bitmap::from_rgba(img.width(), img.height(), img.into_raw())
                }
                ui.row()
                    .w_fill()
                    .h(84)
                    .items_center()
                    .gap(16)
                    .children(|ui| {
                        ui.column()
                            .w(120)
                            .h(80)
                            .items_center()
                            .bg_surface()
                            .rounded_md()
                            .children(|ui| {
                                ui.spacer();
                                if let Some(img) = &entry.preview {
                                    let (w, h) = img.size();
                                    if ui
                                        .image(img)
                                        .size(w as f32, h as f32)
                                        .tooltip("编辑截图")
                                        .clicked()
                                    {
                                        action = Some((Operation::Edit, entry.file.clone()))
                                    }
                                } else {
                                    ui.icon(Icon::Image);
                                }
                                ui.spacer();
                            });
                        ui.column().w_fill().gap(10).children(|ui| {
                            ui.row().items_center().w_fill().gap(9).children(|ui| {
                                let fmt = if entry.file.extension().is_some_and(|v| v == "png") {
                                    "PNG"
                                } else {
                                    "JPEG"
                                };
                                ui.text(fmt)
                                    .text_size(12)
                                    .text_color(cpui::Color::hex(crate::chrome::ACTIVE));
                                ui.text(&entry.detail).text_size(12).muted();
                                ui.spacer();
                                let armed = self.confirm == Some(i);
                                let button = ui
                                    .button(t(if armed { "确认删除" } else { "删除" }))
                                    .small()
                                    .icon(Icon::Trash)
                                    .ghost();
                                if (if armed {
                                    button
                                } else {
                                    button.icon_only().tooltip(t("删除"))
                                })
                                .clicked()
                                {
                                    delete = Some(i)
                                }
                            });
                            ui.row().gap(6).items_center().children(|ui| {
                                for (label, icon, op) in [
                                    ("编辑", Icon::Edit, Operation::Edit),
                                    ("复制", Icon::Copy, Operation::Copy),
                                    ("贴图", Icon::Pin, Operation::Pin),
                                    ("另存", Icon::Save, Operation::Save),
                                    ("识别", Icon::WholeWord, Operation::Text),
                                    ("扫码", Icon::Search, Operation::Scan),
                                ] {
                                    let b = ui.button(t(label)).icon(icon).small();
                                    if (if crate::locale::t(label).chars().count() > 3 {
                                        b.icon_only().tooltip(t(label))
                                    } else {
                                        b
                                    })
                                    .clicked()
                                    {
                                        action = Some((op, entry.file.clone()))
                                    }
                                }
                            });
                        });
                    });
            }
            ui.spacer();
            shell::rule(ui);
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.text(&self.note).muted();
                ui.spacer();
                if ui
                    .button(t("上一页"))
                    .icon(Icon::ChevronLeft)
                    .small()
                    .ghost()
                    .disabled(self.page == 0)
                    .clicked()
                {
                    step = -1
                }
                ui.text(format!(
                    "{} / {}",
                    self.page + 1,
                    count.max(1).div_ceil(per_page)
                ))
                .muted();
                if ui
                    .button(t("下一页"))
                    .icon_end(Icon::ChevronRight)
                    .small()
                    .ghost()
                    .disabled((self.page + 1) * per_page >= count)
                    .clicked()
                {
                    step = 1
                }
            });
        });
        if step != 0 {
            self.page = (self.page as i32 + step)
                .clamp(0, count.max(1).div_ceil(per_page) as i32 - 1)
                as usize;
            self.confirm = None;
            ui.request_repaint()
        }
        if let Some(index) = delete {
            if self.confirm == Some(index) {
                let mut failed = 0;
                for (i, e) in self.entries.iter().enumerate() {
                    if (index == usize::MAX || i == index) && remove(&e.file).is_err() {
                        failed += 1
                    }
                }
                *self = Self::open(dir);
                if failed > 0 {
                    self.note = format!("{failed} 项未能删除")
                }
            } else {
                self.confirm = Some(index)
            }
        }
        action
    }
}

#[cfg(test)]
mod history_test {
    use super::*;
    #[test]
    fn deleting_managed_entries_keeps_unrelated_files() {
        let base = std::env::temp_dir().join(format!(
            "shunying-archive-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let pic = Scene::chart();
        let mut settings = Settings {
            history: false,
            ..Default::default()
        };
        let bytes = pic.encode(93).unwrap();
        store(&base, &pic, &settings, &bytes).unwrap();
        assert!(!root(&base).exists());
        settings.history = true;
        store(&base, &pic, &settings, &bytes).unwrap();
        let other = root(&base).join("personal.jpg");
        write_new(&other, b"sentinel").unwrap();
        let library = Library::open(&base);
        assert_eq!(library.entries.len(), 1);
        let path = &library.entries[0].file;
        assert_eq!(fs::read(path).unwrap(), bytes);
        assert!(path.with_extension("thumb").exists());
        remove(path).unwrap();
        remove(&other).unwrap();
        assert!(other.is_file());
        assert_eq!(fs::read_dir(root(&base)).unwrap().count(), 1);
        fs::remove_dir_all(base).unwrap()
    }
}

#[test]
fn expiry_only_removes_managed_pairs_after_opt_in() {
    let base = std::env::temp_dir().join(format!(
        "shunying-retention-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&base).unwrap();
    let folder = root(&base);
    fs::create_dir(&folder).unwrap();
    let managed = folder.join("shot-123456789012.jpg");
    let other = folder.join("source.png");
    let lone = folder.join("shot-123456789013.jpg");
    let fresh = folder.join("shot-123456789014.jpg");
    let external = base.join("shot-123456789015.jpg");
    for p in [&managed, &other, &lone, &fresh, &external] {
        let file = fs::File::create_new(p).unwrap();
        if p != &fresh {
            file.set_modified(SystemTime::now() - std::time::Duration::from_secs(9 * 86400))
                .unwrap();
        }
        if p != &lone {
            fs::write(p.with_extension("thumb"), b"test").unwrap();
        }
    }
    for days in [0, 1, 30, 90] {
        expire(&base, days);
        assert!(managed.exists());
    }
    expire(&base, 7);
    assert!(!managed.exists() && !managed.with_extension("thumb").exists());
    for p in [&other, &lone, &fresh, &external] {
        assert!(p.exists());
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn queued_pin_and_copy_history_drain_on_exit() {
    let dir = crate::settings::file(&std::env::temp_dir(), "queue-test");
    let image = std::sync::Arc::new(Scene::chart());
    let settings = Settings {
        history: true,
        png: false,
        quality: 100,
        ..Default::default()
    };
    let ticket = || Pending::prepare(&dir, &image, &settings, true).unwrap();
    let mut queue = Writer::default();
    queue.pin(ticket(), image.clone());
    let mut copy = crate::clipboard::Image::prepare(&dir, &settings, &image).unwrap();
    let jpg = copy.jpeg.clone().unwrap();
    queue.copy(ticket(), image.clone(), &mut copy);
    assert!(copy.jpeg.is_none());
    let png_settings = Settings {
        png: true,
        clipboard_png: true,
        ..settings.clone()
    };
    let mut compatible = crate::clipboard::Image::prepare(&dir, &png_settings, &image).unwrap();
    let png = compatible.png.clone().unwrap();
    queue.copy(
        Pending::prepare(&dir, &image, &png_settings, true).unwrap(),
        image,
        &mut compatible,
    );
    assert!(compatible.png.is_none());
    drop(queue);
    let files = Library::open(&dir).entries;
    assert_eq!(files.len(), 3);
    assert!(
        files
            .iter()
            .any(|entry| fs::read(&entry.file).unwrap() == jpg)
    );
    for entry in &files {
        let bytes = std::fs::read(&entry.file).unwrap();
        if entry.file.extension().unwrap() == "png" {
            assert_eq!(bytes, png);
        } else {
            assert!(bytes.starts_with(&[255, 216]));
        }
        assert!(Scene::decode(&bytes).unwrap().headroom() > 2.95);
        assert!(entry.file.with_extension("thumb").is_file());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
