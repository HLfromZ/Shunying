use crate::{desktop::Screen, scene::Area};
use std::ffi::{CStr, CString, c_char};
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Target {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub handle: u64,
    pub pid: u32,
}
unsafe extern "C" {
    #[cfg(windows)]
    fn sy_local(title: *const c_char, pos: *mut f32) -> bool;
    fn sy_list(out: *mut Target, limit: i32, include_app: bool) -> i32;
    fn sy_elements(top: Target, x: i32, y: i32, out: *mut Target, limit: i32) -> i32;
    fn sy_modifiers() -> i32;
    fn sy_scroll(x: i32, y: i32, dx: i32, dy: i32) -> bool;
    fn sy_overlay(
        name: *const c_char,
        mode: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        active: bool,
    ) -> bool;
    #[cfg(not(target_os = "linux"))]
    fn sy_unfocus();
    fn sy_opacity(name: *const c_char, alpha: f32);
    fn sy_choose(out: *mut c_char, n: usize) -> bool;
}
pub fn windows(include_app: bool) -> Vec<Target> {
    let mut data = [Target::default(); 256];
    let n = unsafe { sy_list(data.as_mut_ptr(), 256, include_app) };
    data[..n as usize].to_vec()
}
#[cfg(windows)]
pub fn native_controls(win: Target, p: (i32, i32)) -> impl Iterator<Item = Target> {
    unsafe extern "C" {
        fn sy_controls(top: Target, x: i32, y: i32, out: *mut Target, limit: i32) -> i32;
    }
    let mut controls = [Target::default(); 16];
    let n = unsafe { sy_controls(win, p.0, p.1, controls.as_mut_ptr(), controls.len() as i32) };
    controls.into_iter().take(n as usize)
}
pub fn children(win: Target, p: (i32, i32)) -> Vec<Target> {
    let mut data = [Target::default(); 18];
    let n = unsafe { sy_elements(win, p.0, p.1, data.as_mut_ptr(), 18) };
    data[..n as usize].to_vec()
}
pub fn mods() -> (bool, bool) {
    let m = unsafe { sy_modifiers() };
    (m & 1 != 0, m & 2 != 0)
}
pub fn scale(s: Screen) -> f32 {
    if !cfg!(target_os = "macos") {
        s.scale
    } else {
        1.
    }
}
pub fn global(s: Screen, p: (f32, f32)) -> (i32, i32) {
    let k = scale(s);
    (
        s.left + (p.0 * k).round() as i32,
        s.top + (p.1 * k).round() as i32,
    )
}
impl Target {
    pub fn area(self, s: Screen) -> Option<Area> {
        let k = s.scale / scale(s);
        let x = |v: i32| (((v - s.left) as f32 * k).round().max(0.) as u32).min(s.w);
        let y = |v: i32| (((v - s.top) as f32 * k).round().max(0.) as u32).min(s.h);
        let a = Area {
            x: x(self.x),
            y: y(self.y),
            w: x(self.x + self.w).saturating_sub(x(self.x)),
            h: y(self.y + self.h).saturating_sub(y(self.y)),
        };
        (a.w >= 4 && a.h >= 4).then_some(a)
    }
}
pub fn scroll(p: (i32, i32), d: (i32, i32)) -> bool {
    unsafe { sy_scroll(p.0, p.1, d.0 * 84, d.1 * 84) }
}
pub fn place(name: &str, mode: i32, s: Screen, r: cpui::Rect, active: bool) -> bool {
    let k = scale(s);
    let (x, y) = global(s, (r.x, r.y));
    unsafe {
        sy_overlay(
            CString::new(name).unwrap().as_ptr(),
            mode,
            x,
            y,
            (r.w * k).round() as i32,
            (r.h * k).round() as i32,
            active,
        )
    }
}
pub fn hide(name: &str) {
    unsafe {
        sy_overlay(CString::new(name).unwrap().as_ptr(), 0, 0, 0, 0, 0, false);
    }
}
pub fn unfocus() {
    #[cfg(not(target_os = "linux"))]
    unsafe {
        sy_unfocus()
    }
}
pub fn opacity(name: &str, a: f32) {
    unsafe { sy_opacity(CString::new(name).unwrap().as_ptr(), a) }
}
pub fn folder() -> Option<std::path::PathBuf> {
    let mut buf = vec![0i8; 32768];
    if !unsafe { sy_choose(buf.as_mut_ptr(), buf.len()) } {
        return None;
    }
    Some(std::path::PathBuf::from(
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .as_ref(),
    ))
}

pub fn local(title: &str, reported: Option<(f32, f32)>) -> Option<(f32, f32)> {
    #[cfg(windows)]
    {
        let mut p = [0f32; 2];
        if unsafe { sy_local(CString::new(title).unwrap().as_ptr(), p.as_mut_ptr()) } {
            return Some((p[0], p[1]));
        }
    }
    #[cfg(not(windows))]
    let _ = title;
    reported
}

pub fn login(enabled: Option<bool>) -> Result<bool, String> {
    unsafe extern "C" {
        fn sy_login(enable: i32) -> i32;
    }
    match unsafe { sy_login(enabled.map(i32::from).unwrap_or(-1)) } {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("无法访问登录启动设置".into()),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn viewport(name: &str, x: f32, y: f32, w: f32, h: f32) {
    unsafe extern "C" {
        fn sy_viewport(name: *const c_char, x: f32, y: f32, w: f32, h: f32);
    }
    unsafe { sy_viewport(CString::new(name).unwrap().as_ptr(), x, y, w, h) }
}

pub fn place_editor(name: &str, mut screen: Screen, r: cpui::Rect) {
    let (x, y) = global(screen, (r.x, r.y));
    screen.left = x;
    screen.top = y;
    screen.w = (r.w * screen.scale).round() as u32;
    screen.h = (r.h * screen.scale).round() as u32;
    #[cfg(target_os = "macos")]
    screen.place(name, true);
    #[cfg(target_os = "linux")]
    screen.place(name, false);
    #[cfg(windows)]
    {
        unsafe extern "C" {
            fn sy_place_editor(title: *const c_char, x: i32, y: i32, w: i32, h: i32);
        }
        unsafe {
            sy_place_editor(
                CString::new(name).unwrap().as_ptr(),
                x,
                y,
                screen.w as i32,
                screen.h as i32,
            )
        }
    }
}
#[cfg(not(target_os = "linux"))]
pub fn image_frame(title: &str, r: cpui::Rect, size: (f32, f32)) {
    unsafe extern "C" {
        fn sy_image_frame(title: *const c_char, x: f32, y: f32, w: f32, h: f32);
    }
    if size.0 > 0. && size.1 > 0. {
        unsafe {
            sy_image_frame(
                CString::new(title).unwrap().as_ptr(),
                r.x / size.0,
                r.y / size.1,
                r.w / size.0,
                r.h / size.1,
            )
        }
    }
}

pub fn open_path(path: &std::path::Path, reveal: bool) -> Result<(), String> {
    let full = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !full.try_exists().map_err(|e| e.to_string())? {
        return Err("文件或目录已移动".into());
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let ok = {
        unsafe extern "C" {
            fn sy_open_path(path: *const c_char, reveal: bool) -> bool;
        }
        let name = CString::new(full.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
        unsafe { sy_open_path(name.as_ptr(), reveal) }
    };
    #[cfg(windows)]
    let ok = {
        use std::os::windows::ffi::OsStrExt;
        unsafe extern "C" {
            fn sy_open_path(path: *const u16, reveal: bool) -> bool;
        }
        let name: Vec<_> = full
            .as_os_str()
            .encode_wide()
            .map(|ch| if ch == b'/' as u16 { b'\\' as u16 } else { ch })
            .chain([0])
            .collect();
        unsafe { sy_open_path(name.as_ptr(), reveal) }
    };
    if ok {
        Ok(())
    } else {
        Err("无法打开，请检查默认应用".into())
    }
}
