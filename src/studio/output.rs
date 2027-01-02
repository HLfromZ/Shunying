use super::{Job, Reply, ready};
use crate::{
    archive::{Operation, Pending},
    browser::SaveAs,
    desktop::{Screen, Surface},
    pin,
    scene::{Area, Scene},
    settings::Settings,
};
use std::{path::Path, sync::Arc, time::Instant};

/// Only unedited history output takes this shortcut. An edit or
/// an explicit format conversion always goes through the pixel pipeline.
pub(super) fn unchanged(bytes: &[u8], png: bool) -> Result<Option<(u32, u32)>, String> {
    let wanted = if png {
        image::ImageFormat::Png
    } else {
        image::ImageFormat::Jpeg
    };
    if image::guess_format(bytes).ok() != Some(wanted) {
        return Ok(None);
    }
    image::ImageReader::with_format(std::io::Cursor::new(bytes), wanted)
        .into_dimensions()
        .map(Some)
        .map_err(|e| e.to_string())
}

pub(super) fn save(
    home: &Path,
    p: &Settings,
    bytes: Vec<u8>,
    (w, h): (u32, u32),
    history: Option<Pending>,
) -> Job {
    let target = SaveAs::new(p.output(home), p.png, bytes, w, h)
        .suggest(&p.names.screenshot)?
        .with_history(history);
    if p.ask_name {
        Ok(Reply::SaveAs(target))
    } else {
        target.destination()?.write().map(Reply::Done)
    }
}

pub(super) fn copy(image: crate::clipboard::Image, history: Option<(Pending, Arc<Scene>)>) -> Job {
    #[cfg(any(windows, target_os = "linux"))]
    let image = {
        let mut image = image;
        image.publish()?;
        image
    };
    Ok(Reply::Copy(image, history))
}

pub(super) fn output(
    home: &Path,
    p: &Settings,
    op: Operation,
    img: Arc<Scene>,
    screen: Screen,
    remember: bool,
    origin: Option<Area>,
) -> Job {
    let history = || Pending::prepare(home, &img, p, remember);
    match op {
        Operation::Pin => Ok(Reply::Pin(pin::Request {
            surface: Surface::prepare(&img),
            origin: origin.map(|a| (screen, a)),
            history: history(),
            data: img,
        })),
        Operation::Save => {
            let bytes = if p.png {
                img.png()?
            } else {
                img.encode(p.quality)?
            };
            save(home, p, bytes, (img.w, img.h), history())
        }
        Operation::Copy => {
            let image = crate::clipboard::Image::prepare(home, p, &img)?;
            copy(image, history().map(|entry| (entry, img)))
        }
        Operation::Edit | Operation::Scan => {
            let mut session = ready(
                screen,
                Arc::unwrap_or_clone(img),
                false,
                None,
                Instant::now(),
            );
            if op == Operation::Scan {
                session.scan();
            }
            Ok(Reply::Editor(Box::new(session)))
        }
        Operation::Text => crate::recognition::read(&img, &p.ocr)
            .map(|t| Reply::Text(crate::recognition::plain(&t))),
        Operation::Close => unreachable!("handled by the library"),
    }
}

#[test]
fn unchanged_history_keeps_original_format() {
    let scene = Scene::chart();
    for png in [false, true] {
        let data = if png {
            scene.png().unwrap()
        } else {
            scene.encode(100).unwrap()
        };
        assert_eq!(unchanged(&data, png).unwrap(), Some((scene.w, scene.h)));
        assert_eq!(unchanged(&data, !png).unwrap(), None);
    }
}

#[test]
fn history_save_does_not_reencode_or_overwrite() {
    let root = crate::settings::file(&std::env::temp_dir(), "original-test");
    std::fs::create_dir_all(&root).unwrap();
    let image = Scene::chart();
    for png in [false, true] {
        let p = Settings {
            png,
            ask_name: false,
            quality: 50,
            ..Default::default()
        };
        let bytes = if png {
            image.png().unwrap()
        } else {
            image.encode(100).unwrap()
        };
        let dims = unchanged(&bytes, png).unwrap().unwrap();
        assert!(matches!(
            save(&root, &p, bytes.clone(), dims, None),
            Ok(Reply::Done(_))
        ));
        assert!(
            std::fs::read_dir(&root)
                .unwrap()
                .flatten()
                .any(|entry| std::fs::read(entry.path()).unwrap() == bytes)
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}
