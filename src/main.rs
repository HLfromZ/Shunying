#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod archive;
mod browser;
mod chrome;
mod clipboard;
mod controls;
mod desktop;
#[cfg(windows)]
mod dx;
mod editor;
#[cfg(target_os = "linux")]
mod linux;
mod live;
mod locale;
mod media;
#[cfg(feature = "installed")]
mod migration;
mod movie_ink;
mod naming;
mod palette;
mod panorama;
mod picker;
mod pin;
mod platform;
mod png_output;
mod reader_process;
mod recognition;
mod saved;
mod scanner;
mod scene;
mod settings;
mod shell;
pub const PRODUCT: &str = if cfg!(feature = "installed") {
    "瞬影"
} else {
    "瞬影 · 实验版"
};
mod stitch;
mod studio;
mod updates;
mod workspace;
use scene::{Area, Scene};
use std::{
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn main() {
    let result = entry();
    #[cfg(target_os = "linux")]
    linux::shutdown();
    let code = if result.is_ok() { 0 } else { 1 };
    let text = match result {
        Ok(v) => v,
        Err(e) => format!("ERROR: {e}"),
    };
    if !text.is_empty() {
        println!("{text}");
        if let Some(log) = std::env::var_os("SHUNYING_REPORT") {
            let _ = std::fs::write(log, text);
        }
    }
    if code != 0 {
        std::process::exit(code)
    }
}

fn entry() -> Result<String, String> {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        return Ok(format!("Shunying {}", env!("CARGO_PKG_VERSION")));
    }
    #[cfg(target_os = "linux")]
    if !matches!(
        std::env::args().nth(1).as_deref(),
        Some("--chart" | "--levels" | "--inspect" | "--ocr" | "--scan" | "--import-039")
    ) {
        linux::prepare()?;
    }
    #[cfg(windows)]
    unsafe {
        desktop::sy_init()
    }
    #[cfg(windows)]
    let _runtime = dx::CaptureRuntime::start().map_err(|e| e.to_string())?;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(5)
        .build_global();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("");
    let dir = settings::profile();
    #[cfg(feature = "installed")]
    if command == "--import-039" {
        let source = args.get(1).ok_or("请指定原配置文件夹")?;
        return migration::import(std::path::Path::new(source), &dir);
    }
    let prefs = settings::Settings::load(&dir)?;
    let path = || {
        args.get(1)
            .map(PathBuf::from)
            .ok_or_else(|| "需要路径".to_string())
    };
    if command == "--chart" {
        return save(&Scene::chart(), path()?);
    }
    if command == "--levels" {
        let img = Scene::decode(&std::fs::read(path()?).map_err(|e| e.to_string())?)?;
        let row = (img.h / 2 * img.w) as usize;
        return Ok((0..20)
            .map(|i| {
                format!(
                    "{:.3}",
                    img.pixels[row + ((i * 2 + 1) * img.w / 40) as usize][1]
                )
            })
            .collect::<Vec<_>>()
            .join(" "));
    }
    if matches!(command, "--inspect" | "--ocr" | "--scan") {
        let bytes = std::fs::read(path()?).map_err(|e| e.to_string())?;
        let img = Scene::decode(&bytes)?;
        if command == "--scan" {
            return scanner::scan_file(&img);
        }
        return if command == "--ocr" {
            recognition::read(&img, &prefs.ocr).map(|t| recognition::plain(&t))
        } else {
            Ok(format!(
                "{}x{} headroom {:.4}",
                img.w,
                img.h,
                img.headroom()
            ))
        };
    }
    #[cfg(target_os = "linux")]
    if let Some(result) = linux::dispatch(command, &dir, &prefs) {
        return result;
    }
    let screens = desktop::monitors();
    if command == "--screens" {
        return Ok(format!("{screens:?}"));
    }
    if command.is_empty() || command == "--background" || command == "--pin" {
        let pin = if command == "--pin" {
            Some(Scene::decode(
                &std::fs::read(path()?).map_err(|e| e.to_string())?,
            )?)
        } else {
            None
        };
        return studio::launch(dir, prefs, !command.is_empty(), pin);
    }
    let screen = *screens.first().ok_or("没有可用屏幕")?;
    let region = |v: &str| -> Result<Area, String> {
        let ns = v
            .split(',')
            .map(|s| s.parse::<u32>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "坐标格式应为 x,y,w,h")?;
        let [x, y, w, h] = ns.try_into().map_err(|_| "需要四个整数")?;
        Ok(Area { x, y, w, h })
    };
    match command {
        "--bench" => {
            let mut lines = vec![format!("{screen:?}")];
            for n in 0..args
                .get(1)
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(5)
                .min(30)
            {
                let t = Instant::now();
                let frame = screen.freeze(false)?;
                let read = t.elapsed();
                let prepared = desktop::Surface::prepare(&frame);
                lines.push(format!(
                    "{} read={:.1} ready={:.1} ms peak={:.3}",
                    n,
                    read.as_secs_f32() * 1000.,
                    t.elapsed().as_secs_f32() * 1000.,
                    frame.headroom()
                ));
                drop(prepared);
            }
            Ok(lines.join("\n"))
        }
        "--capture" => {
            let scene = screen.freeze(prefs.capture_cursor)?;
            if let Some(s) = args.get(2) {
                save(&scene.crop(region(s)?)?, path()?)
            } else {
                save(&scene, path()?)
            }
        }
        "--record" => {
            let a = region(args.get(2).ok_or("缺少区域")?)?;
            let secs = args
                .get(3)
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|s| (1..=300).contains(s))
                .ok_or("缺少时长")?;
            media::run(
                screen,
                a,
                prefs.recording,
                path()?,
                &AtomicBool::new(false),
                Some(Duration::from_secs(secs)),
                Default::default(),
                #[cfg(target_os = "linux")]
                None,
            )
            .and_then(|saved| match saved.warning {
                Some(warning) => Err(format!("{warning} · {}", saved.path.display())),
                None => Ok(saved.message),
            })
        }
        _ => Err(
            "支持 --screens、--bench、--capture、--record、--chart、--ocr、--scan 和 --inspect"
                .into(),
        ),
    }
}
fn save(scene: &Scene, path: PathBuf) -> Result<String, String> {
    use std::io::Write;
    let bytes = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        scene.png()?
    } else {
        scene.encode(97)?
    };
    let mut f = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    Ok(format!(
        "{}x{} {:.3}x {}",
        scene.w,
        scene.h,
        scene.headroom(),
        path.display()
    ))
}
