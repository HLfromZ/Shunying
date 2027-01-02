//! Linux desktop integration. Screen pixels always come from a portal session.
//! Only this process's window backend changes when XWayland is available.
mod capture;
mod commands;
use crate::{desktop::Screen, scene::Scene};
pub use capture::{MaskInput, Source, forget_screen, freeze, grab, mask_snapshot};
pub use commands::{Controls, dispatch};
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub fn prepare() -> Result<(), String> {
    // Keep the real Wayland session for portals. XWayland can place a pin
    // at a desktop coordinate, unlike a regular xdg_toplevel.
    if let Some(socket) = std::env::var_os("WAYLAND_DISPLAY")
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("SHUNYING_NATIVE_WAYLAND").is_none()
        && std::env::var_os("WAYLAND_SOCKET").is_none()
    {
        use std::os::unix::process::CommandExt;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let err = Command::new(exe)
            .args(std::env::args_os().skip(1))
            .env("SHUNYING_WAYLAND_DISPLAY", socket)
            .env_remove("WAYLAND_DISPLAY")
            .exec();
        return Err(err.to_string());
    }
    Ok(())
}

pub fn shutdown() {
    unsafe extern "C" {
        fn sy_linux_shutdown();
    }
    unsafe { sy_linux_shutdown() }
}

pub fn cursor(s: Screen) -> Option<(f32, f32)> {
    unsafe extern "C" {
        fn sy_pointer(x: *mut i32, y: *mut i32) -> bool;
    }
    let (mut x, mut y) = (0, 0);
    if unsafe { sy_pointer(&mut x, &mut y) } {
        s.local_point(x, y)
    } else {
        None
    }
}

pub fn ocr(scene: &Scene) -> Result<String, String> {
    let mut cmd = Command::new("tesseract");
    let dir = crate::settings::profile().join("tessdata");
    if dir.is_dir() {
        cmd.env("TESSDATA_PREFIX", &dir);
    }
    let list = cmd
        .arg("--list-langs")
        .output()
        .map_err(|_| "请安装 Tesseract 和语言包，或选择离线识别")?;
    let languages = String::from_utf8_lossy(&list.stdout);
    let langs = ["chi_sim", "chi_tra", "eng", "jpn", "kor"]
        .into_iter()
        .filter(|n| languages.lines().any(|v| v == *n))
        .collect::<Vec<_>>()
        .join("+");
    if langs.is_empty() {
        return Err(
            "未找到可用的识别语言包，请安装 tesseract-data-chi_sim 或 tesseract-data-eng".into(),
        );
    }
    let mut cmd = Command::new("tesseract");
    if dir.is_dir() {
        cmd.env("TESSDATA_PREFIX", &dir);
    }
    let mut child = cmd
        .args([
            "stdin",
            "stdout",
            "-l",
            &langs,
            "-c",
            "tessedit_create_tsv=1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut input = child.stdin.take().unwrap();
    let pixels = scene.rgba();
    let (w, h) = (scene.w, scene.h);
    let write = std::thread::spawn(move || {
        write!(input, "P6\n{w} {h}\n255\n")?;
        let rgb: Vec<u8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|v| [v[0], v[1], v[2]])
            .collect();
        input.write_all(&rgb)
    });
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() || !matches!(write.join(), Ok(Ok(()))) {
        return Err("Tesseract 识别失败".into());
    }
    tsv_lines(&String::from_utf8_lossy(&output.stdout))
}

// Level 4 provides the line box. Level 5 may be a single ideograph.
// Keep the line geometry for text selection and join adjacent CJK tokens.
fn tsv_lines(text: &str) -> Result<String, String> {
    fn cjk(c: char) -> bool {
        matches!(c as u32, 0x3000..=0x30ff | 0x3400..=0x9fff | 0xf900..=0xfaff | 0xff01..=0xff65 | 0x20000..=0x323af)
    }
    let mut lines: Vec<(String, String)> = Vec::new();
    for row in text.lines().skip(1) {
        let v: Vec<_> = row.splitn(12, '\t').collect();
        if v.len() != 12 {
            continue;
        }
        if v[0] == "4" {
            lines.push((v[6..10].join(","), String::new()));
        } else if v[0] == "5"
            && let Some((_, line)) = lines.last_mut()
        {
            let word = v[11].trim();
            if let Some(first) = word.chars().next() {
                if let Some(last) = line.chars().next_back()
                    && !(cjk(last) && cjk(first))
                    && !",.!?:;)]}".contains(first)
                    && !"([{".contains(last)
                {
                    line.push(' ');
                }
                line.push_str(word);
            }
        }
    }
    let mut out = String::new();
    for (bbox, line) in lines {
        if !line.is_empty() {
            out += &format!("{bbox}\t{line}\n");
        }
    }
    if out.is_empty() {
        return Err("未识别到文字".into());
    }
    Ok(out)
}

#[test]
fn ocr_groups_words_for_line_selection() {
    let mut tsv = String::from("header\n");
    for (row, words) in [
        (1, vec!["瞬", "影", "2027"]),
        (2, vec!["Test", "line", "!"]),
    ] {
        tsv += &format!("4\t1\t1\t1\t{row}\t0\t0\t{row}\t60\t20\t-1\t\n");
        for word in words {
            tsv += &format!("5\t1\t1\t1\t{row}\t1\t0\t0\t10\t10\t98\t{word}\n");
        }
    }
    assert_eq!(
        tsv_lines(&tsv).unwrap(),
        "0,1,60,20\t瞬影 2027\n0,2,60,20\tTest line!\n"
    );
    assert!(tsv_lines("header\n").is_err());
}
