//! Paste targets such as QQ keep the file URL until the draft is sent.
//! History and the clipboard must therefore own different files.
use crate::{
    archive, desktop,
    scene::Scene,
    settings::{self, Settings},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub struct Image {
    path: PathBuf,
    pub jpeg: Option<Vec<u8>>,
    pub png: Option<Vec<u8>>,
    published: bool,
}

impl Image {
    pub fn prepare(home: &Path, prefs: &Settings, image: &Scene) -> Result<Self, String> {
        // A panorama can exceed the JPEG dimension limit. Keep it full-size.
        if !image.fits_jpeg() {
            return Self::stage(home, None, Some(image.clipboard_png()?));
        }
        let (jpeg, png) = if prefs.clipboard_png {
            let (jpeg, png) = rayon::join(|| image.encode(prefs.quality), || image.clipboard_png());
            (jpeg?, Some(png?))
        } else {
            (image.encode(prefs.quality)?, None)
        };
        Self::stage(home, Some(jpeg), png)
    }

    pub fn from_jpeg(home: &Path, jpeg: Vec<u8>, extra: bool) -> Result<Self, String> {
        let png = if extra {
            Some(Scene::decode(&jpeg)?.clipboard_png()?)
        } else {
            None
        };
        Self::stage(home, Some(jpeg), png)
    }

    fn stage(home: &Path, jpeg: Option<Vec<u8>>, png: Option<Vec<u8>>) -> Result<Self, String> {
        let dir = home.join("clipboard");
        let mut options = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            options.mode(0o700);
        }
        options
            .recursive(true)
            .create(&dir)
            .map_err(|e| e.to_string())?;
        if !archive::real_directory(&dir) {
            return Err("剪贴板缓存目录不可用".into());
        }
        // A tray process can run for weeks. Sweep at most once an hour on copy.
        use std::sync::atomic::{AtomicU64, Ordering};
        static LAST_HOUR: AtomicU64 = AtomicU64::new(0);
        let hour = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / 3600;
        if LAST_HOUR.swap(hour, Ordering::Relaxed) != hour {
            expire(home)
        }
        let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
        let (ext, bytes) = match (&jpeg, &png) {
            (Some(j), _) => ("jpg", j),
            (None, Some(p)) => ("png", p),
            _ => return Err("图片为空".into()),
        };
        let path = settings::file(&dir, ext);
        let mut file = fs::File::create_new(&path).map_err(|e| e.to_string())?;
        if let Err(err) = file.write_all(bytes) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(err.to_string());
        }
        Ok(Self {
            path,
            jpeg,
            png,
            published: false,
        })
    }

    pub fn publish(&mut self) -> Result<(), String> {
        if !desktop::copy_image(&self.path, self.png.as_deref().unwrap_or_default()) {
            return Err("剪贴板正在使用".into());
        }
        self.published = true;
        Ok(())
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        if !self.published {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub fn expire(home: &Path) {
    let dir = home.join("clipboard");
    if !archive::real_directory(&dir) {
        return;
    }
    let Ok(files) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for item in files.flatten() {
        let path = item.path();
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("jpg" | "png")
        ) {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("瞬影_"))
        else {
            continue;
        };
        if id.len() != 19 || !id.bytes().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if item.file_type().is_ok_and(|t| t.is_file())
            && let Ok(modified) = item.metadata().and_then(|m| m.modified())
            && now
                .duration_since(modified)
                .is_ok_and(|age| age > Duration::from_secs(86400))
        {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_files_survive_history_deletion_and_expire_selectively() {
        let home = settings::file(&std::env::temp_dir(), "cache-check");
        let scene = Scene::chart();
        let prefs = Settings {
            png: true,
            ..Default::default()
        };
        let copy = Image::prepare(&home, &prefs, &scene).unwrap();
        let path = copy.path.clone();
        assert!(copy.png.is_none());
        let jpg = fs::read(&path).unwrap();
        assert_eq!(Some(&jpg), copy.jpeg.as_ref());
        assert!(Scene::decode(&jpg).unwrap().headroom() > 2.9);
        drop(copy);
        assert!(!path.exists());
        let history = home.join("history.jpg");
        fs::write(&history, &jpg).unwrap();
        let mut offered = Image::from_jpeg(&home, fs::read(&history).unwrap(), true).unwrap();
        assert!(
            Scene::decode(offered.png.as_ref().unwrap())
                .unwrap()
                .headroom()
                > 2.9
        );
        let path = offered.path.clone();
        offered.published = true;
        drop(offered);
        fs::remove_file(history).unwrap();
        expire(&home);
        assert_eq!(fs::read(&path).unwrap(), jpg);
        let own = path.with_file_name("personal.jpg");
        fs::write(&own, &jpg).unwrap();
        for f in [&own, &path] {
            fs::File::options()
                .write(true)
                .open(f)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(90000))
                .unwrap();
        }
        expire(&home);
        assert!(own.exists() && !path.exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn extra_long_panorama_keeps_png_dimensions() {
        let home = settings::file(&std::env::temp_dir(), "long-copy");
        let image = Scene {
            w: 1,
            h: 65536,
            pixels: vec![[2.; 3]; 65536],
        };
        let prefs = Settings {
            history: true,
            ..Default::default()
        };
        let mut copy = Image::prepare(&home, &prefs, &image).unwrap();
        assert!(copy.jpeg.is_none());
        assert_eq!(copy.path.extension().unwrap(), "png");
        let result = Scene::decode(&fs::read(&copy.path).unwrap()).unwrap();
        assert_eq!((result.w, result.h), (1, 65536));
        let entry = archive::Pending::prepare(&home, &image, &prefs, true).unwrap();
        let mut writer = archive::Writer::default();
        writer.copy(entry, std::sync::Arc::new(image), &mut copy);
        drop(writer);
        let png = fs::read_dir(home.join("history"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "png"))
            .unwrap();
        assert_eq!(fs::read(png).unwrap(), fs::read(&copy.path).unwrap());
        drop(copy);
        fs::remove_dir_all(home).unwrap();
    }
}
