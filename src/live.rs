//! Independent palette and click-through canvas for desktop and video.
use crate::{
    chrome::Canvas,
    desktop::Screen,
    editor::{Editor, Layer, Tool},
    movie_ink::Feed,
    palette::Palette,
    platform,
    scene::{Area, Scene},
    studio::Intent,
};
use cpui::{AppControl, CursorIcon, Frame, Options, Rect, Sizing, Ui, Window};
#[cfg(not(target_os = "linux"))]
use std::rc::Rc;
#[cfg(any(not(target_os = "linux"), test))]
use std::{cell::RefCell, ffi::c_void};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
pub const SHEET: &str = "Shunying | Ink";
pub const BAR: &str = "Shunying | Tools";
pub fn canvas() -> Window {
    Window::named("pen-board")
}
pub fn bar() -> Window {
    Window::named("pen-tools")
}
pub fn is_live(w: Window) -> bool {
    w == canvas() || w == bar()
}
pub fn close(app: &mut AppControl<'_>) {
    for id in [bar(), canvas()] {
        if app.windows().contains(&id) {
            app.close_window(id)
        }
    }
}
#[cfg(any(not(target_os = "linux"), test))]
struct Routing {
    size: (u32, u32),
    layer: Option<Layer>,
    wake: cpui::Waker,
    armed: Option<u64>,
    erase: Vec<u64>,
    scroll: f32,
    slider: bool,
    brightness: Option<Rect>,
    brightness_steps: f32,
}
#[cfg(not(target_os = "linux"))]
unsafe extern "C" {
    fn shunying_input_create(
        ctx: *const c_void,
        wheel: extern "C" fn(*const c_void, f32, f32, f32) -> bool,
        erase: extern "C" fn(*const c_void, f32, f32, bool) -> bool,
    ) -> *mut c_void;
    fn shunying_input_update(state: *mut c_void, drawing: bool, tools: bool, listen: bool) -> bool;
    fn shunying_input_close(state: *mut c_void);
}
// All native callbacks and disconnection run on the window thread. Keep
// their state distinct from the current CPUI frame and its editor borrow.
#[cfg(any(not(target_os = "linux"), test))]
extern "C" fn wheel(ctx: *const c_void, x: f32, y: f32, d: f32) -> bool {
    let Ok(mut route) = unsafe { &*ctx.cast::<RefCell<Routing>>() }.try_borrow_mut() else {
        return false;
    };
    if !route.slider {
        return false;
    }
    if route
        .brightness
        .is_some_and(|r| crate::chrome::hit(r, (x, y)))
    {
        route.brightness_steps += d;
    } else if crate::palette::over_slider(x, y) {
        route.scroll += d;
    } else {
        return false;
    }
    route.wake.wake();
    true
}
#[cfg(any(not(target_os = "linux"), test))]
extern "C" fn right(ctx: *const c_void, x: f32, y: f32, down: bool) -> bool {
    let Ok(mut route) = unsafe { &*ctx.cast::<RefCell<Routing>>() }.try_borrow_mut() else {
        return false;
    };
    if down {
        route.armed = route
            .layer
            .as_ref()
            .and_then(|l| l.hit((x * route.size.0 as f32, y * route.size.1 as f32)));
        route.armed.is_some()
    } else if let Some(id) = route.armed.take() {
        route.erase.push(id);
        route.wake.wake();
        true
    } else {
        false
    }
}
#[cfg(not(target_os = "linux"))]
struct Native {
    handle: *mut c_void,
    state: Rc<RefCell<Routing>>,
}
#[cfg(not(target_os = "linux"))]
impl Drop for Native {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { shunying_input_close(self.handle) }
        }
    }
}
#[cfg(not(target_os = "linux"))]
impl Native {
    fn new(wake: cpui::Waker, area: Area) -> Self {
        let state = Rc::new(RefCell::new(Routing {
            wake,
            size: (area.w, area.h),
            layer: None,
            armed: None,
            erase: vec![],
            scroll: 0.,
            slider: false,
            brightness: None,
            brightness_steps: 0.,
        }));
        let handle = unsafe { shunying_input_create(Rc::as_ptr(&state).cast(), wheel, right) };
        Native { handle, state }
    }
    fn events(&self, ed: &mut Editor) {
        let mut state = self.state.borrow_mut();
        for id in state.erase.drain(..) {
            ed.remove(id);
        }
        let light = state.brightness_steps.trunc();
        if light != 0. {
            ed.adjust_brightness(light as i32);
            ed.restyle(false);
            state.brightness_steps -= light;
        }
        let steps = state.scroll.trunc();
        if steps != 0. {
            ed.adjust(steps);
            ed.restyle(false);
            state.scroll -= steps
        }
    }
    fn configure(&self, ed: &Editor, toolbar: bool) {
        let drawing = ed.tool != Tool::Crop;
        let passive = !drawing
            && ed
                .layer
                .marks
                .iter()
                .any(|m| m.released.is_none() && !m.tiled());
        {
            let mut state = self.state.borrow_mut();
            state.slider = drawing && toolbar;
            state.brightness = Palette::brightness_track(ed);
            if passive {
                if state
                    .layer
                    .as_ref()
                    .is_none_or(|l| l.revision != ed.layer.revision)
                {
                    state.layer = Some(ed.layer.clone())
                }
            } else {
                state.layer = None
            }
        }
        if !self.handle.is_null() {
            unsafe {
                shunying_input_update(self.handle, drawing, toolbar, passive);
            }
        }
    }
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn shunying_recording_anchor() -> *mut c_void;
    fn shunying_release_anchor(h: *mut c_void);
}
pub struct Ink {
    pub screen: Screen,
    area: Area,
    pub ed: Editor,
    tools: Palette,
    pub toolbar: bool,
    pub feed: Feed,
    pushed: u64,
    placed: Option<bool>,
    bar_height: f32,
    #[cfg(not(target_os = "linux"))]
    inbound: Option<Native>,
    #[cfg(target_os = "linux")]
    mask_source: Option<crate::linux::MaskInput>,
    preview: Option<mpsc::Receiver<Layer>>,
    last: Instant,
    pub suspended: bool,
    #[cfg(target_os = "macos")]
    anchor: *mut c_void,
}
impl Drop for Ink {
    fn drop(&mut self) {
        #[cfg(not(target_os = "linux"))]
        {
            self.inbound = None;
        }
        #[cfg(target_os = "macos")]
        if !self.anchor.is_null() {
            unsafe { shunying_release_anchor(self.anchor) }
        }
    }
}
impl Ink {
    pub fn new(s: Screen, area: Area, record: bool) -> Self {
        let mut ed = Editor::new(
            Arc::new(Scene {
                w: area.w,
                h: area.h,
                pixels: vec![],
            }),
            1. / s.scale,
        );
        ed.live = true;
        ed.all();
        Self {
            screen: s,
            area,
            ed,
            tools: Palette::default(),
            toolbar: !record,
            feed: Feed::default(),
            pushed: 0,
            placed: None,
            bar_height: 0.,
            #[cfg(not(target_os = "linux"))]
            inbound: None,
            #[cfg(target_os = "linux")]
            mask_source: None,
            preview: None,
            last: Instant::now(),
            suspended: false,
            #[cfg(target_os = "macos")]
            anchor: if record {
                unsafe { shunying_recording_anchor() }
            } else {
                std::ptr::null_mut()
            },
        }
    }
    pub fn toggle(&mut self) {
        self.tools.cancel_color(&mut self.ed);
        self.toolbar = !self.toolbar;
        self.suspended = false;
        self.bar_height = 0.
    }
    pub fn pause(&mut self) {
        self.tools.cancel_color(&mut self.ed);
        #[cfg(not(target_os = "linux"))]
        {
            self.inbound = None;
        }
        self.suspended = true;
        self.toolbar = false;
        self.placed = None;
        #[cfg(target_os = "linux")]
        {
            self.mask_source = None;
        }
        self.bar_height = 0.;
        self.ed.choose(Tool::Crop);
        platform::hide(BAR);
        platform::hide(SHEET);
    }
    fn bounds(&self) -> Rect {
        let k = self.ed.zoom;
        let a = self.area;
        Rect::new(
            a.x as f32 * k,
            a.y as f32 * k,
            a.w as f32 * k,
            a.h as f32 * k,
        )
    }
    fn tool_bounds(&self) -> Rect {
        let b = self.bounds();
        let (w, h) = (
            self.screen.w as f32 * self.ed.zoom,
            self.screen.h as f32 * self.ed.zoom,
        );
        let tallest = Palette::MAX_HEIGHT;
        let y = if b.y + b.h + tallest + 16. < h {
            b.y + b.h + 12.
        } else if b.y > tallest + 14. {
            b.y - tallest - 12.
        } else {
            h - tallest - 19.
        };
        Rect::new(
            (b.x + b.w * 0.5 - Palette::WIDTH / 2.).clamp(0., (w - Palette::WIDTH).max(0.)),
            y.max(0.),
            Palette::WIDTH,
            Palette::height(&self.ed),
        )
    }
    pub fn sync(&mut self, app: &mut AppControl<'_>) {
        self.ed.expire();
        let draw = self.ed.tool != Tool::Crop;
        let need = !self.suspended && (draw || !self.ed.layer.marks.is_empty());
        for (id, title, show, r) in [
            (canvas(), SHEET, need, self.bounds()),
            (
                bar(),
                BAR,
                self.toolbar && !self.suspended,
                self.tool_bounds(),
            ),
        ] {
            let exists = app.windows().contains(&id);
            if show && !exists {
                if id == canvas() {
                    self.ed.reset_ink();
                    self.placed = None
                } else {
                    self.bar_height = 0.
                }
                let (x, y) = self.screen.origin();
                app.open_window(
                    id,
                    Options::new(title)
                        .position(x + r.x, y + r.y)
                        .size(r.w, r.h)
                        .always_on_top(true)
                        .focused(id == canvas() && draw)
                        .theme(crate::studio::theme())
                        .decorations(false)
                        .transparent(true)
                        .resizable(false)
                        .skip_taskbar(true)
                        .click_through(id == canvas() && !draw),
                );
            } else if !show && exists {
                platform::hide(title);
                app.close_window(id);
                if id == canvas() {
                    self.placed = None
                } else {
                    self.bar_height = 0.
                }
            }
        }
        if !need && !self.toolbar {
            #[cfg(not(target_os = "linux"))]
            {
                self.inbound = None;
            }
        }
        self.share();
    }
    fn share(&mut self) {
        // A portal monitor stream already includes the visible ink sheet.
        if !cfg!(target_os = "linux") && self.pushed != self.ed.layer.revision {
            self.feed.post(&self.ed.layer);
            self.pushed = self.ed.layer.revision;
        }
    }
    fn masks(&mut self, ui: &mut Ui<'_>) {
        if !self.ed.layer.needs_mask() {
            #[cfg(target_os = "linux")]
            {
                self.mask_source = None;
            }
            self.preview = None;
            return;
        }
        if let Some(rx) = &self.preview {
            match rx.try_recv() {
                Ok(frame) => {
                    self.ed.layer.accept_preview(frame);
                    self.ed.touch();
                    self.preview = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.preview = None,
                _ => {}
            }
        }
        if self.preview.is_none() && self.last.elapsed() > Duration::from_millis(90) {
            self.last = Instant::now();
            let (tx, rx) = mpsc::sync_channel(1);
            let s = self.screen;
            let a = self.area;
            let mut layer = self.ed.layer.clone();
            #[cfg(target_os = "linux")]
            let input = self.mask_source.get_or_insert_default().clone();
            std::thread::spawn(move || {
                #[cfg(target_os = "linux")]
                let frame = crate::linux::mask_snapshot(&input, s, a);
                #[cfg(not(target_os = "linux"))]
                let frame = s.freeze_area(false, a);
                if let Ok(frame) = frame {
                    layer.refresh_regions(a.w, a.h, |rect| frame.crop(rect).ok(), &mut Vec::new());
                    let _ = tx.send(layer);
                }
            });
            self.preview = Some(rx);
        }
        ui.request_repaint_after(Duration::from_millis(33));
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>, keys: &str) {
        let toolbar = ui.window() == bar();
        if self.suspended {
            ui.close_window();
            return;
        }
        let last = self.ed.layer.revision;
        let before = (self.ed.tool, self.toolbar, self.ed.revision);
        #[cfg(not(target_os = "linux"))]
        let native = self
            .inbound
            .get_or_insert_with(|| Native::new(ui.waker(), self.area));
        #[cfg(not(target_os = "linux"))]
        native.events(&mut self.ed);
        if toolbar {
            if !self.toolbar {
                ui.close_window();
                return;
            }
            let r = self.tool_bounds();
            if self.tools.bindings != keys {
                keys.clone_into(&mut self.tools.bindings)
            }
            if self.bar_height == 0. {
                if !platform::place(BAR, 2, self.screen, r, false) {
                    self.pause();
                    ui.close_window();
                    return;
                }
                self.bar_height = r.h;
            }
            let p = platform::local(BAR, ui.pointer());
            if let (Some(Intent::Cancel), _) = self.tools.input(&mut self.ed, ui, p, None, false) {
                self.toggle()
            }
            if !self.tools.typing && !self.tools.choosing() {
                self.ed.delete_selection_key(ui);
            }
            if self.bar_height != Palette::height(&self.ed) {
                self.bar_height = Palette::height(&self.ed);
                ui.set_window_size(Palette::WIDTH, self.bar_height);
                ui.request_repaint()
            }
            if ui.take_key(cpui::Key::Escape) {
                self.ed.choose(Tool::Crop)
            }
            if self.ed.tool != Tool::Crop && !self.ed.tool.entry() && ui.input().released {
                self.placed = None;
            }
            ui.custom_area(10002, Sizing::FILL, Sizing::FILL)
                .track_pointer();
        } else {
            self.ed.expire();
            let draw = self.ed.tool != Tool::Crop;
            if self.placed != Some(draw) {
                if !platform::place(SHEET, 1, self.screen, self.bounds(), draw) {
                    self.pause();
                    ui.close_window();
                    return;
                }
                if draw {
                    ui.focus_window()
                } else if self.placed == Some(true) {
                    platform::unfocus()
                }
                self.placed = Some(draw);
            }
            ui.set_click_through(!draw);
            if draw {
                ui.set_cursor(CursorIcon::Crosshair);
                let p = platform::local(SHEET, ui.pointer());
                #[cfg(any(windows, target_os = "linux"))]
                let p = p.or_else(|| {
                    crate::desktop::cursor(self.screen)
                        .map(|p| (p.0 - self.bounds().x, p.1 - self.bounds().y))
                });
                if self.tools.choosing() {
                    self.tools
                        .live_color(&mut self.ed, ui, p, self.screen, self.area);
                } else if !self.ed.commands(ui, keys)
                    && let Some(p) = p
                {
                    let input = ui.input();
                    if input.secondary {
                        self.ed.remove_at(p)
                    } else if input.pressed
                        || self.ed.building
                        || self.ed.dragging() && (input.released || input.down)
                    {
                        self.ed.pointer(p, input.pressed, input.released)
                    }
                }
            }
            self.masks(ui);
            #[cfg(not(target_os = "linux"))]
            if self.ed.native_ink() || self.ed.has_adjusted_ink() {
                self.ed.sync_ink(SHEET, ui.window_size(), ui.scale_factor());
            }
            let moving = self.ed.layer.dynamic();
            if moving {
                ui.request_repaint_after(Duration::from_millis(16))
            }
            let area = ui
                .custom_area(10001, Sizing::FILL, Sizing::FILL)
                .focusable();
            let _ = if moving {
                area
            } else {
                area.revision(self.ed.revision)
            }
            .response();
        }
        #[cfg(not(target_os = "linux"))]
        if let Some(n) = &self.inbound {
            n.configure(&self.ed, self.toolbar && !self.tools.choosing())
        }
        self.share();
        if ui.input().released && std::env::var_os("SHUNYING_TRACE").is_some() {
            crate::studio::trace(format!(
                "ink tool={:?} sticky={} marks={} toolbar={toolbar}",
                self.ed.tool,
                self.ed.sticky,
                self.ed.layer.marks.len()
            ))
        }
        if self.ed.focus_text && self.ed.pending_text.is_some() && !self.toolbar {
            self.toggle()
        }
        if self.ed.focus_text
            || before.0 != self.ed.tool
            || before.1 != self.toolbar
            || toolbar && before.2 != self.ed.revision
            || last != self.ed.layer.revision
        {
            ui.waker().wake();
        }
    }
    pub fn paint(&self, frame: &mut Frame<'_>, r: Rect, toolbar: bool) {
        if toolbar {
            self.tools
                .draw(&mut Canvas { f: frame, clip: r }, &self.ed, false, false);
        } else {
            #[cfg(windows)]
            if self.ed.tool != Tool::Crop {
                frame.rect(r, cpui::Color::hex(0).alpha(1. / 255.))
            }
            if !self.ed.native_ink() {
                self.ed
                    .layer
                    .draw(frame, r, self.ed.zoom, (0., 0.), Instant::now(), false);
            }
            self.ed.handles(frame, r);
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn route_only_visible_strokes_and_slider() {
        let mut ed = Editor::new(Arc::new(Scene::chart()), 1.);
        ed.live = true;
        ed.all();
        ed.sticky = true;
        ed.choose(Tool::Box);
        ed.pointer((80., 40.), true, false);
        ed.pointer((560., 280.), false, true);
        let id = ed.layer.marks[0].id;
        let track = Palette::brightness_track(&ed).unwrap();
        let ctx = RefCell::new(Routing {
            size: (640, 320),
            layer: Some(ed.layer),
            wake: cpui::Waker::new(|| {}),
            armed: None,
            erase: vec![],
            scroll: 0.,
            slider: true,
            brightness: None,
            brightness_steps: 0.,
        });
        let ptr = std::ptr::from_ref(&ctx).cast();
        assert!(!right(ptr, 0.5, 0.5, true));
        assert!(!right(ptr, 0.5, 0.5, false));
        assert!(right(ptr, 0.125, 0.5, true));
        assert!(right(ptr, 0.125, 0.5, false));
        assert_eq!(ctx.borrow().erase, [id]);
        assert!(!wheel(ptr, 95., 63., 2.));
        assert!(!wheel(ptr, 185., 86., 4.));
        assert!(wheel(ptr, 188., 62., 0.5));
        assert_eq!(ctx.borrow().scroll, 0.5);
        ctx.borrow_mut().brightness = Some(track);
        assert!(wheel(ptr, track.x + 5., track.y + 5., 2.));
        assert_eq!(ctx.borrow().brightness_steps, 2.);
        assert_eq!(ctx.borrow().scroll, 0.5);
        assert!(!wheel(ptr, track.x - 5., track.y + 5., 2.));
        ctx.borrow_mut().slider = false;
        assert!(!wheel(ptr, track.x + 5., track.y + 5., 2.));
        assert!(!wheel(ptr, 188., 62., 2.));
    }
}
