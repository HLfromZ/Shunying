use crate::scene::{Area, Scene};
#[cfg(not(target_os = "linux"))]
use std::ffi::CStr;
use std::ffi::{CString, c_char, c_void};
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
    #[cfg(not(target_os = "linux"))]
    fn sy_ocr(p: *const u8, w: u32, h: u32, result: *mut c_char, limit: usize) -> bool;
    fn sy_paste(context: *mut c_void, allocate: Allocate, file: *mut bool) -> usize;
    fn sy_copy(path: *const c_char, data: *const u8, n: usize) -> bool;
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
    #[cfg(any(windows, target_os = "linux", test))]
    pub(crate) fn local_point(self, x: i32, y: i32) -> Option<(f32, f32)> {
        let x = x - self.left;
        let y = y - self.top;
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return None;
        }
        Some((x as f32 / self.scale, y as f32 / self.scale))
    }
    pub fn origin(self) -> (f32, f32) {
        let d = if !cfg!(target_os = "macos") {
            self.scale
        } else {
            1.
        };
        (self.left as f32 / d, self.top as f32 / d)
    }
    pub fn freeze(self, cursor: bool) -> Result<Scene, String> {
        self.freeze_area(cursor, Area::all(self.w, self.h))
    }
    pub fn freeze_area(self, cursor: bool, area: Area) -> Result<Scene, String> {
        if !area.valid(self.w, self.h) {
            return Err("选区不在屏幕范围内".into());
        }
        #[cfg(target_os = "linux")]
        {
            crate::linux::grab(self, cursor, area)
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
            #[cfg(target_os = "linux")]
            {
                unsafe extern "C" {
                    fn sy_place(name: *const c_char, screen: Screen, focus: bool);
                }
                sy_place(name.as_ptr(), self, focus);
            }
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
        if peak > 1.015 && !cfg!(target_os = "linux") {
            Self::Pq(frame.pq_frame(), peak)
        } else {
            Self::Rgb(frame.rgba_with_range(peak > 1.015))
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
                for (i, px) in buffer.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    if px[3] == 0 {
                        let v = crate::scene::srgb(tile(i));
                        *px = [v, v, v, 255]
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
    pub fn present(self, name: &str, image: &Scene) -> Option<Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            let _ = name;
            match self {
                Self::Rgb(data) => Some(data),
                Self::Pq(_, peak) => Some(image.rgba_with_range(peak > 1.015)),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            (!self.show(name, image.w, image.h)).then(|| image.rgba())
        }
    }
    #[cfg(not(target_os = "linux"))]
    fn show(self, name: &str, w: u32, h: u32) -> bool {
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
pub fn copy_image(path: &std::path::Path, png: &[u8]) -> bool {
    let Some(path) = path.to_str().and_then(|s| CString::new(s).ok()) else {
        return false;
    };
    unsafe { sy_copy(path.as_ptr(), png.as_ptr(), png.len()) }
}
pub fn copy_text(text: &str) -> bool {
    unsafe { sy_copy(std::ptr::null(), text.as_ptr(), text.len()) }
}
type Allocate = unsafe extern "C" fn(*mut c_void, usize) -> *mut u8;
const MAX_IMAGE: usize = 512 * 1024 * 1024;
unsafe extern "C" fn allocate_image(context: *mut c_void, size: usize) -> *mut u8 {
    let bytes = unsafe { &mut *context.cast::<Vec<u8>>() };
    if size == 0 || size > MAX_IMAGE || bytes.try_reserve_exact(size).is_err() {
        return std::ptr::null_mut();
    }
    bytes.as_mut_ptr()
}

pub struct Pasted {
    bytes: Vec<u8>,
    file: bool,
}
impl Pasted {
    fn read(get: impl FnOnce(*mut c_void, &mut bool) -> usize) -> Result<Self, String> {
        let mut bytes = Vec::<u8>::new();
        let mut file = false;
        let n = get(std::ptr::from_mut(&mut bytes).cast(), &mut file);
        if n == 0 || n > bytes.capacity() {
            return Err("剪贴板没有可用的图像".into());
        }
        // The synchronous native call filled exactly this prefix before unlocking.
        unsafe { bytes.set_len(n) }
        Ok(Self { bytes, file })
    }

    // The clipboard is closed by now. Keep file I/O and decoding off the UI thread.
    pub fn decode(self) -> Result<Scene, String> {
        use std::io::Read;
        if !self.file {
            return Scene::decode(&self.bytes);
        }
        let name = String::from_utf8(self.bytes).map_err(|_| "无法读取图片路径")?;
        let path = std::path::Path::new(&name);
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !path.is_absolute()
            || !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp")
            || !path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= MAX_IMAGE as u64)
        {
            return Err("剪贴板没有可用的图像".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_IMAGE as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > MAX_IMAGE {
            return Err("图片过大".into());
        }
        Scene::decode(&bytes)
    }
}
pub fn paste_image() -> Result<Pasted, String> {
    Pasted::read(|ctx, file| unsafe { sy_paste(ctx, allocate_image, file) })
}
#[cfg(target_os = "linux")]
pub use crate::linux::{cursor, ocr};
#[cfg(not(target_os = "linux"))]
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
#[cfg_attr(target_os = "linux", ignore = "requires an isolated graphical session")]
fn hdr_clipboard_roundtrip_isolated() {
    unsafe extern "C" {
        fn sy_test_board(
            path: *const c_char,
            data: *const u8,
            n: usize,
            ctx: *mut c_void,
            allocate: Allocate,
            file: *mut bool,
        ) -> usize;
    }
    let input = std::env::var_os("SHUNYING_TEST_HDR");
    let chart = if let Some(path) = &input {
        Scene::decode(&std::fs::read(path).unwrap()).unwrap()
    } else {
        Scene::chart()
    };
    assert!(chart.headroom() > 1.1);
    let dir = crate::settings::file(&std::env::temp_dir(), "board #1");
    for extra in [false, true] {
        let prefs = crate::settings::Settings {
            quality: 100,
            clipboard_png: extra,
            ..Default::default()
        };
        let copy = crate::clipboard::Image::prepare(&dir, &prefs, &chart).unwrap();
        let png = copy.png.as_deref().unwrap_or_default();
        assert_eq!(!png.is_empty(), extra);
        let path = std::fs::read_dir(dir.join("clipboard"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let jpeg = std::fs::read(&path).unwrap();
        assert_eq!(Some(&jpeg), copy.jpeg.as_ref());
        assert!(
            ultrahdr_rs::Decoder::new(&jpeg)
                .unwrap()
                .gainmap_jpeg()
                .is_some()
        );
        let name = CString::new(path.to_str().unwrap()).unwrap();
        let out = Pasted::read(|ctx, file| unsafe {
            sy_test_board(
                name.as_ptr(),
                png.as_ptr(),
                png.len(),
                ctx,
                allocate_image,
                file,
            )
        })
        .unwrap();
        assert_eq!(out.file, png.is_empty());
        if out.file {
            assert_eq!(out.bytes, name.as_bytes());
        } else {
            assert_eq!(&out.bytes[..png.len()], png);
        }
        let pic = out.decode().unwrap();
        assert_eq!((pic.w, pic.h), (chart.w, chart.h));
        if input.is_some() {
            eprintln!(
                "{}x{} jpg={} png={} gainmap=true source={:.4} paste={:.4}",
                pic.w,
                pic.h,
                jpeg.len(),
                png.len(),
                chart.headroom(),
                pic.headroom()
            );
            assert!(pic.headroom() > 1.1);
        } else {
            assert!((pic.pixels[160 * 640 + 624][1] - 3.).abs() < 0.05);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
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

#[cfg(windows)]
pub fn ink_white(title: &str) -> f32 {
    let name = CString::new(title).unwrap();
    let hwnd = unsafe { sy_hwnd(name.as_ptr()) };
    crate::dx::window_white_scale(windows::Win32::Foundation::HWND(hwnd)).unwrap_or(1.)
}

// The platform compositor copies the pixels synchronously. Alpha stays in
// [0, 1] even when Windows' display-specific SDR-white multiplier exceeds one.
#[cfg(not(target_os = "linux"))]
pub fn present_ink(
    title: &str,
    plane: Option<crate::editor::hdr::Plane>,
    white: f32,
    live: bool,
) -> bool {
    use half::{f16, slice::HalfFloatSliceExt};
    unsafe extern "C" {
        fn sy_present_ink(
            name: *const c_char,
            pixels: *const f16,
            x: u32,
            y: u32,
            w: u32,
            h: u32,
            live: bool,
        ) -> bool;
    }
    let name = CString::new(title).unwrap();
    let Some(mut plane) = plane else {
        return unsafe { sy_present_ink(name.as_ptr(), std::ptr::null(), 0, 0, 0, 0, live) };
    };
    if white != 1. {
        for p in &mut plane.pixels {
            for c in &mut p[..3] {
                *c *= white;
            }
        }
    }
    let mut fp16 = vec![f16::ZERO; plane.pixels.len() * 4];
    fp16.convert_from_f32_slice(plane.pixels.as_flattened());
    let a = plane.area;
    unsafe { sy_present_ink(name.as_ptr(), fp16.as_ptr(), a.x, a.y, a.w, a.h, live) }
}
