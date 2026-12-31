use crate::scene::{Area, Scene};
use std::ffi::{CStr, CString, c_char, c_void};
#[derive(Default, Clone, Copy, Debug)]
#[repr(C)]
pub struct Screen {
    pub id: u32,
    pub left: i32,
    pub top: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
    pub range: f32,
}
unsafe extern "C" {
    fn sy_screens(screen: *mut Screen, count: i32) -> i32;
    fn sy_ocr(p: *const u8, w: u32, h: u32, result: *mut c_char, limit: usize) -> bool;
    fn sy_paste(context: *mut c_void, allocate: Allocate) -> usize;
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn sy_place(name: *const c_char, s: Screen, focus: bool);
    fn sy_picker_point(s: Screen, xy: *mut f32) -> bool;
    fn sy_snapshot(s: Screen, cursor: bool, p: *mut View) -> i32;
    fn sy_warm();
    pub fn sy_authorized() -> bool;
    pub fn sy_request() -> bool;
    fn sy_unlock(owner: *mut c_void);
    fn sy_copy(data: *const u8, len: usize, text: bool) -> bool;
    fn shunying_show_pq(
        name: *const c_char,
        samples: *const u16,
        w: usize,
        h: usize,
        peak: f32,
        storage: *mut c_void,
        done: unsafe extern "C" fn(*mut c_void, *const c_void, usize),
    ) -> bool;
    fn shunying_show_sdr(name: *const c_char, samples: *const u8, w: usize, h: usize) -> bool;
}
#[cfg(windows)]
unsafe extern "C" {
    pub fn sy_init();
    fn sy_hwnd(name: *const c_char) -> *mut c_void;
    fn shunying_place_capture(
        handle: *mut c_void,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        focus: bool,
    ) -> bool;
    fn shunying_show_windows_image(
        handle: *mut c_void,
        pixels: *const c_void,
        w: u32,
        h: u32,
        hdr: bool,
        white: f32,
    ) -> bool;
    fn sy_copy_win(data: *const u8, n: usize, dib: *const u8, len_dib: usize) -> bool;
    fn shunying_windows_passthrough(handle: *mut c_void, on: bool);
}
#[cfg(target_os = "macos")]
#[derive(Default)]
#[repr(C)]
struct View {
    owner: *mut c_void,
    base: *const u8,
    pitch: usize,
}
#[cfg(target_os = "macos")]
impl Drop for View {
    fn drop(&mut self) {
        unsafe { sy_unlock(self.owner) }
    }
}

#[cfg(target_os = "macos")]
pub fn early(display: u32) -> bool {
    unsafe extern "C" {
        fn sy_early(display: u32) -> bool;
    }
    unsafe { sy_early(display) }
}
pub fn warm() {
    #[cfg(target_os = "macos")]
    unsafe {
        sy_warm()
    }
    #[cfg(windows)]
    if let Some(monitor) = monitors().first() {
        crate::dx::prepare(monitor.id)
    }
}
pub fn monitors() -> Vec<Screen> {
    let mut list = [Screen::default(); 32];
    let n = unsafe { sy_screens(list.as_mut_ptr(), 32) };
    list[..n as usize].to_vec()
}
#[cfg(target_os = "macos")]
pub fn cursor(screen: Screen) -> Option<(f32, f32)> {
    let mut xy = [0.; 2];
    unsafe { sy_picker_point(screen, xy.as_mut_ptr()) }.then_some((xy[0], xy[1]))
}
#[cfg(windows)]
pub fn cursor(screen: Screen) -> Option<(f32, f32)> {
    use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt) }.ok()?;
    screen.local_point(pt.x, pt.y)
}
impl Screen {
    #[cfg(any(windows, test))]
    fn local_point(self, x: i32, y: i32) -> Option<(f32, f32)> {
        let x = x - self.left;
        let y = y - self.top;
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return None;
        }
        Some((x as f32 / self.scale, y as f32 / self.scale))
    }
    pub fn origin(self) -> (f32, f32) {
        let d = if cfg!(windows) { self.scale } else { 1. };
        (self.left as f32 / d, self.top as f32 / d)
    }
    pub fn freeze(self, cursor: bool) -> Result<Scene, String> {
        self.freeze_area(cursor, Area::all(self.w, self.h))
    }
    pub fn freeze_area(self, cursor: bool, area: Area) -> Result<Scene, String> {
        if !area.valid(self.w, self.h) {
            return Err("选区不在屏幕范围内".into());
        }
        #[cfg(windows)]
        {
            crate::dx::capture(self, cursor, area)
                .ok_or_else(|| "屏幕布局已改变或显卡未返回画面".into())
        }
        #[cfg(target_os = "macos")]
        {
            let mut view = View::default();
            match unsafe { sy_snapshot(self, cursor, &mut view) } {
                0 => {
                    // The retained image data owns every row until View is dropped.
                    let bytes = unsafe {
                        std::slice::from_raw_parts(view.base, view.pitch * self.h as usize)
                    };
                    Scene::from_fp16(area, view.pitch, bytes, 1.)
                }
                1 => Err("请在系统设置中允许当前程序录制屏幕".into()),
                n => Err(format!("无法采集屏幕（{n}）")),
            }
        }
    }
    pub fn place(self, name: &str, focus: bool) {
        let name = CString::new(name).unwrap();
        unsafe {
            #[cfg(target_os = "macos")]
            sy_place(name.as_ptr(), self, focus);
            #[cfg(windows)]
            {
                let hwnd = sy_hwnd(name.as_ptr());
                if !hwnd.is_null() {
                    shunying_place_capture(
                        hwnd,
                        self.left,
                        self.top,
                        self.w as i32,
                        self.h as i32,
                        focus,
                    );
                }
            }
        }
    }
}

pub enum Surface {
    Rgb(Vec<u8>),
    Pq(Vec<[u16; 4]>, f32),
}
impl Surface {
    pub fn prepare(frame: &Scene) -> Self {
        let peak = frame.headroom();
        if peak > 1.015 {
            Self::Pq(frame.pq_frame(), peak)
        } else {
            Self::Rgb(frame.rgba_with_range(false))
        }
    }
    /// A checkerboard belongs to the preview only. The edit buffer keeps GAP.
    pub fn checkerboard(&mut self, width: u32) {
        let w = width as usize;
        let tile = |i: usize| {
            if ((i % w) / 16 + (i / w) / 16).is_multiple_of(2) {
                0.18
            } else {
                0.09
            }
        };
        match self {
            Self::Rgb(buffer) => {
                for (i, px) in buffer.chunks_exact_mut(4).enumerate() {
                    if px[3] == 0 {
                        let v = crate::scene::srgb(tile(i));
                        px.copy_from_slice(&[v, v, v, 255])
                    }
                }
            }
            Self::Pq(buffer, _) => {
                for (i, px) in buffer.iter_mut().enumerate() {
                    if px[3] == 0 {
                        let v = crate::scene::pq_word(tile(i));
                        *px = [v, v, v, u16::MAX]
                    }
                }
            }
        }
    }
    pub fn show(self, name: &str, w: u32, h: u32) -> bool {
        let name = CString::new(name).unwrap();
        #[cfg(target_os = "macos")]
        unsafe {
            unsafe extern "C" fn finished(ptr: *mut c_void, _bytes: *const c_void, _n: usize) {
                drop(unsafe { Box::from_raw(ptr.cast::<Vec<[u16; 4]>>()) });
            }
            match self {
                Self::Rgb(rgb) => {
                    shunying_show_sdr(name.as_ptr(), rgb.as_ptr(), w as usize, h as usize)
                }
                Self::Pq(buf, peak) => {
                    let ptr = buf.as_ptr().cast();
                    let owner = Box::into_raw(Box::new(buf)).cast();
                    shunying_show_pq(
                        name.as_ptr(),
                        ptr,
                        w as usize,
                        h as usize,
                        peak,
                        owner,
                        finished,
                    )
                }
            }
        }
        #[cfg(windows)]
        unsafe {
            let hwnd = sy_hwnd(name.as_ptr());
            if hwnd.is_null() {
                return false;
            }
            let white =
                crate::dx::window_white_scale(windows::Win32::Foundation::HWND(hwnd)).unwrap_or(1.);
            match self {
                Self::Rgb(v) => {
                    shunying_show_windows_image(hwnd, v.as_ptr().cast(), w, h, false, white)
                }
                Self::Pq(v, headroom) => {
                    shunying_show_windows_image(hwnd, v.as_ptr().cast(), w, h, headroom > 1., white)
                }
            }
        }
    }
}
pub fn pin_pass(name: &str, on: bool) {
    #[cfg(windows)]
    unsafe {
        shunying_windows_passthrough(sy_hwnd(CString::new(name).unwrap().as_ptr()), on)
    }
    #[cfg(not(windows))]
    let _ = (name, on);
}
// Windows prepares and publishes both representations off the UI thread.
#[cfg(windows)]
pub fn copy_image(bytes: &[u8], image: &Scene) -> bool {
    let dib = image.dib();
    unsafe { sy_copy_win(bytes.as_ptr(), bytes.len(), dib.as_ptr(), dib.len()) }
}
#[cfg(target_os = "macos")]
pub fn copy_image(bytes: &[u8]) -> bool {
    unsafe { sy_copy(bytes.as_ptr(), bytes.len(), false) }
}
pub fn copy_text(text: &str) -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        sy_copy(text.as_ptr(), text.len(), true)
    }
    #[cfg(windows)]
    unsafe {
        sy_copy_win(text.as_ptr(), text.len(), std::ptr::null(), 0)
    }
}
type Allocate = unsafe extern "C" fn(*mut c_void, usize) -> *mut u8;
unsafe extern "C" fn allocate_image(context: *mut c_void, size: usize) -> *mut u8 {
    let bytes = unsafe { &mut *context.cast::<Vec<u8>>() };
    if size == 0 || size > 512 * 1024 * 1024 || bytes.try_reserve_exact(size).is_err() {
        return std::ptr::null_mut();
    }
    bytes.as_mut_ptr()
}
pub fn paste_bytes() -> Result<Vec<u8>, String> {
    let mut bytes = Vec::<u8>::new();
    let n = unsafe { sy_paste(std::ptr::from_mut(&mut bytes).cast(), allocate_image) };
    if n == 0 || n > bytes.capacity() {
        return Err("剪贴板没有可用的图像".into());
    }
    // The synchronous native call filled exactly this prefix before unlocking.
    unsafe { bytes.set_len(n) }
    Ok(bytes)
}
pub fn ocr(scene: &Scene) -> Result<String, String> {
    let mut out = vec![0u8; 1024 * 1024];
    let rgba = scene.rgba();
    if !unsafe {
        sy_ocr(
            rgba.as_ptr(),
            scene.w,
            scene.h,
            out.as_mut_ptr().cast(),
            out.len(),
        )
    } {
        return Err("文字识别失败，请检查系统识别语言包及图片大小".into());
    }
    let text = unsafe { CStr::from_ptr(out.as_ptr().cast()) }
        .to_string_lossy()
        .trim()
        .to_owned();
    if text.is_empty() {
        Err("未识别到文字".into())
    } else {
        Ok(text)
    }
}

#[test]
#[cfg_attr(windows, ignore = "requires an empty noninteractive test session")]
fn hdr_clipboard_roundtrip_isolated() {
    unsafe extern "C" {
        fn sy_test_board(
            input: *const u8,
            n: usize,
            dib: *const u8,
            dib_len: usize,
            ctx: *mut c_void,
            allocate: Allocate,
        ) -> usize;
    }
    let chart = Scene::chart();
    let dib = chart.dib();
    {
        let data = chart.clipboard_png().unwrap();
        assert_eq!(data[25], 6);
        let mut out = Vec::<u8>::new();
        let len = unsafe {
            sy_test_board(
                data.as_ptr(),
                data.len(),
                dib.as_ptr(),
                dib.len(),
                std::ptr::from_mut(&mut out).cast(),
                allocate_image,
            )
        };
        assert!(len <= out.capacity());
        unsafe { out.set_len(len) };
        assert!(
            len >= data.len(),
            "format unavailable or session is interactive"
        );
        assert_eq!(&out[..data.len()], &data);
        let pic = Scene::decode(&out[..len]).unwrap();
        assert!((pic.pixels[160 * 640 + 624][1] - 3.).abs() < 0.03)
    }
}

#[test]
fn cursor_belongs_to_one_physical_screen_at_a_mixed_scale_boundary() {
    let a = Screen {
        left: -1920,
        top: -120,
        w: 1920,
        h: 1080,
        scale: 1.,
        ..Default::default()
    };
    let b = Screen {
        left: 0,
        top: 0,
        w: 3840,
        h: 2160,
        scale: 1.5,
        ..Default::default()
    };
    assert_eq!(a.local_point(-1, 180), Some((1919., 300.)));
    assert_eq!(a.local_point(0, 180), None);
    assert_eq!(b.local_point(-1, 180), None);
    assert_eq!(b.local_point(0, 180), Some((0., 120.)));
    assert_eq!(b.local_point(99, 2160), None);
}
