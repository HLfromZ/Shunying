//! Controller lives outside the selected viewport. Frame matching never
//! blocks a button or wheel event on the user interface thread.
use crate::{
    chrome::{self},
    desktop::Screen,
    platform,
    scene::{Area, Scene},
    stitch::Panorama,
    studio::Intent,
};
use cpui::{AppControl, Bitmap, Key, Options, Rect, Ui, Waker, Window};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
pub const NAME: &str = "Shunying | Panorama";
pub const FRAME: &str = "Shunying | Scroll Frame";
pub const FRAME_TAG: u32 = 10003;
pub fn frame_id() -> Window {
    Window::named("scroll-frame")
}
fn frame_bounds(s: Screen, a: Area) -> Rect {
    // Keep the stroke outside the crop wherever there is space.
    let k = s.scale;
    let l = (a.x as f32 / k - 3.).floor().max(0.);
    let t = (a.y as f32 / k - 3.).floor().max(0.);
    let r = ((a.x + a.w) as f32 / k + 3.).ceil().min(s.w as f32 / k);
    let b = ((a.y + a.h) as f32 / k + 3.).ceil().min(s.h as f32 / k);
    Rect::new(l, t, r - l, b - t)
}
pub fn outline(f: &mut cpui::Frame<'_>, r: Rect) {
    for (inset, thickness, rgb) in [(0., 1., 0x14222d), (1., 2., 0x87d7ff)] {
        let w = r.w - 2. * inset;
        let h = r.h - 2. * inset;
        let x = r.x + inset;
        let y = r.y + inset;
        for strip in [
            Rect::new(x, y, w, thickness),
            Rect::new(x, y + h - thickness, w, thickness),
            Rect::new(x, y, thickness, h),
            Rect::new(x + w - thickness, y, thickness, h),
        ] {
            f.rect(strip, cpui::Color::hex(rgb))
        }
    }
}
pub fn id() -> Window {
    Window::named("panorama")
}
#[derive(Default)]
struct State {
    direction: (i32, i32),
    reset: bool,
    step: bool,
    changed: u64,
    note: String,
    mini: Option<(u32, u32, Vec<u8>)>,
    finish: Option<Intent>,
}
#[derive(Clone, Default)]
pub struct Port(Arc<Mutex<State>>);
pub struct Control {
    pub port: Port,
    screen: Screen,
    r: Rect,
    placed: bool,
    frame: Rect,
    attached: bool,
    preview: bool,
    down: Option<(f32, f32)>,
    stamp: u64,
    bitmap: Option<Bitmap>,
}
const HEIGHT: f32 = 366.;
const WIDTH: f32 = 358.;
impl Control {
    pub fn new(app: &mut AppControl<'_>, s: Screen, a: Area) -> Self {
        let (w, h) = (s.w as f32 / s.scale, s.h as f32 / s.scale);
        let (left, top) = s.origin();
        let (x, y) = (a.x as f32 / s.scale, a.y as f32 / s.scale);
        let right = (a.x + a.w) as f32 / s.scale;
        let bottom = (a.y + a.h) as f32 / s.scale;
        let (cx, cy) = if w - right >= WIDTH + 10. {
            (right + 9., y)
        } else if x >= WIDTH + 10. {
            (x - WIDTH - 10., y)
        } else if h - bottom >= HEIGHT + 10. {
            (x, bottom + 8.)
        } else if y >= HEIGHT + 10. {
            (x, y - HEIGHT - 8.)
        } else {
            (w - WIDTH - 12., h - HEIGHT - 28.)
        };
        let r = Rect::new(
            cx.clamp(4., (w - WIDTH - 4.).max(4.)),
            cy.clamp(4., (h - HEIGHT - 4.).max(4.)),
            WIDTH,
            HEIGHT,
        );
        let frame = frame_bounds(s, a);
        app.open_window(
            frame_id(),
            Options::new(FRAME)
                .size(frame.w, frame.h)
                .position(left + frame.x, top + frame.y)
                .decorations(false)
                .transparent(true)
                .click_through(true)
                .always_on_top(true)
                .resizable(false)
                .skip_taskbar(true)
                .focused(false),
        );
        app.open_window(
            id(),
            Options::new(NAME)
                .size(r.w, r.h)
                .position(left + r.x, top + r.y)
                .theme(crate::studio::theme())
                .decorations(false)
                .always_on_top(true)
                .resizable(false)
                .skip_taskbar(true)
                .focused(false),
        );
        Self {
            screen: s,
            port: Port::default(),
            r,
            placed: false,
            frame,
            attached: false,
            down: None,
            stamp: 0,
            bitmap: None,
            preview: true,
        }
    }
    pub fn attach_frame(&mut self, ui: &mut Ui<'_>) -> bool {
        if !self.attached {
            self.attached = platform::place(FRAME, 4, self.screen, self.frame, false);
        }
        ui.custom_area(FRAME_TAG, cpui::Sizing::FILL, cpui::Sizing::FILL)
            .revision(1);
        self.attached
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        if !self.placed {
            self.placed = platform::place(NAME, 3, self.screen, self.r, false);
            if !self.placed {
                self.port.0.lock().unwrap().finish = Some(Intent::Cancel);
                return true;
            }
        }
        let mut state = self.port.0.lock().unwrap();
        let pointer = platform::local(NAME, ui.pointer());
        if ui.input().pressed {
            self.down = pointer
        }
        let start = self.down;
        let release = ui.input().released;
        if release {
            self.down = None
        }
        // A newly placed native palette can receive a click before the first cursor-moved event.
        let clicked = |button: cpui::Response| {
            button.clicked()
                || release
                    && start.is_some_and(|p| chrome::hit(button.rect(), p))
                    && pointer.is_some_and(|p| chrome::hit(button.rect(), p))
        };
        if self.stamp != state.changed {
            self.stamp = state.changed;
            if let Some((w, h, p)) = state.mini.take() {
                self.bitmap = Bitmap::from_rgba(w, h, p)
            }
        }
        if ui.take_key(Key::Escape) {
            state.finish = Some(Intent::Cancel)
        }
        ui.column().w_fill().h_fill().gap(10).p(14).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                ui.icon(cpui::IconName::GripVertical)
                    .text_color(cpui::Color::hex(chrome::QUIET));
                ui.heading(crate::locale::t("滚动截图")).text_size(16);
                ui.spacer();
                let shown = self.preview;
                if clicked(
                    ui.checkbox(&mut self.preview, crate::locale::t("预览"))
                        .response(),
                ) {
                    self.preview = !shown
                }
                if clicked(
                    ui.button(crate::locale::t("取消"))
                        .icon(cpui::IconName::Close)
                        .icon_only()
                        .tooltip("Esc")
                        .ghost()
                        .small()
                        .response(),
                ) {
                    state.finish = Some(Intent::Cancel)
                }
            });
            if ui.input().pressed && pointer.is_some_and(|p| p.1 < 40. && p.0 < 132.) {
                ui.drag_window()
            }
            crate::shell::rule(ui);
            ui.text(&state.note)
                .text_size(12)
                .text_color(cpui::Color::hex(chrome::ACTIVE));
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.column().gap(3).children(|ui| {
                    for (y, labels) in [["↖", "↑", "↗"], ["←", "■", "→"], ["↙", "↓", "↘"]]
                        .iter()
                        .enumerate()
                    {
                        ui.row().gap(3).children(|ui| {
                            for (x, label) in labels.iter().enumerate() {
                                let d = (x as i32 - 1, y as i32 - 1);
                                let tooltip = match (x, y) {
                                    (0, 0) => "左上",
                                    (1, 0) => "向上",
                                    (2, 0) => "右上",
                                    (0, 1) => "向左",
                                    (1, 1) => "停止自动滚动",
                                    (2, 1) => "向右",
                                    (0, 2) => "左下",
                                    (1, 2) => "向下",
                                    _ => "右下",
                                };
                                let b =
                                    ui.button(*label).w(49).aria_label(tooltip).tooltip(tooltip);
                                let key = if state.direction == d { b.primary() } else { b };
                                let res = key.response();
                                if clicked(res) {
                                    state.direction = if state.direction == d { (0, 0) } else { d };
                                    crate::studio::trace(format!(
                                        "pan direction {:?}",
                                        state.direction
                                    ));
                                }
                            }
                        });
                    }
                });
                ui.column()
                    .w_fill()
                    .h(111)
                    .bg_surface()
                    .rounded_md()
                    .items_center()
                    .children(|ui| {
                        ui.spacer();
                        if self.preview
                            && let Some(b) = &self.bitmap
                        {
                            let (w, h) = b.size();
                            ui.image(b).size(w as f32, h as f32);
                        } else {
                            ui.text(crate::locale::t("手动滚动或点箭头"))
                                .text_size(12)
                                .muted();
                        }
                        ui.spacer();
                    });
            });
            ui.row().gap(8).children(|ui| {
                if clicked(
                    ui.button(crate::locale::t("捕获下一屏"))
                        .icon(cpui::IconName::Camera)
                        .w_fill()
                        .small()
                        .response(),
                ) {
                    state.step = true
                }
                if clicked(
                    ui.button(crate::locale::t("重新开始"))
                        .icon(cpui::IconName::RotateCcw)
                        .w_fill()
                        .small()
                        .response(),
                ) {
                    state.reset = true;
                    state.direction = (0, 0)
                }
            });
            ui.text(crate::locale::t(
                "再次按截图键完成，Esc 取消。拖动标题移动面板。",
            ))
            .muted()
            .text_size(12);
            ui.spacer();
            crate::shell::rule(ui);
            ui.row().gap(6).w_fill().children(|ui| {
                for (label, op) in [
                    ("编辑", Intent::Scroll),
                    ("保存", Intent::Save),
                    ("贴图", Intent::Pin),
                    ("复制", Intent::Copy),
                ] {
                    let icon = match op {
                        Intent::Scroll => cpui::IconName::Edit,
                        Intent::Save => cpui::IconName::Save,
                        Intent::Pin => cpui::IconName::Pin,
                        _ => cpui::IconName::Copy,
                    };
                    let b = ui.button(crate::locale::t(label)).icon(icon).w_fill();
                    if clicked(
                        (if op == Intent::Scroll {
                            b.primary()
                        } else {
                            b.ghost()
                        })
                        .response(),
                    ) {
                        state.finish = Some(op)
                    }
                }
            });
            ui.text(crate::locale::t("棋盘格是未截到的区域，滚回去可补齐。"))
                .muted()
                .text_size(12);
        });
        state.finish.is_some()
    }
}
impl Port {
    fn show(&self, pan: &Panorama, notice: &str, wake: &Waker) {
        let mut thumb = crate::archive::thumb(&pan.canvas, 134, 108);
        for (x, y, pixel) in thumb.enumerate_pixels_mut() {
            if pixel[3] == 0 {
                let c = if (x / 5 + y / 5) % 2 == 0 { 120 } else { 75 };
                *pixel = image::Rgba([c, c, c, 255]);
            }
        }
        let (w, h) = thumb.dimensions();
        let mut s = self.0.lock().unwrap();
        s.mini = Some((w, h, thumb.into_raw()));
        s.changed += 1;
        s.note = format!(
            "{} × {} · {} 帧   {notice}",
            pan.canvas.w, pan.canvas.h, pan.accepted
        );
        drop(s);
        wake.wake()
    }
    pub fn cancel(&self) {
        self.0.lock().unwrap().finish = Some(Intent::Cancel)
    }
    #[cfg_attr(target_os = "linux", allow(clippy::too_many_arguments))]
    pub fn collect(
        self,
        screen: Screen,
        area: Area,
        base: Scene,
        stop: &AtomicBool,
        wake: Waker,
        hdr: bool,
        #[cfg(target_os = "linux")] mut portal: Option<crate::linux::Source>,
    ) -> Result<(Scene, Intent), String> {
        let mut pan = Panorama::start(base);
        self.show(&pan, "手动滚动", &wake);
        thread::sleep(Duration::from_millis(175));
        let point = platform::global(
            screen,
            (
                (area.x + area.w / 2) as f32 / screen.scale,
                (area.y + area.h / 2) as f32 / screen.scale,
            ),
        );
        let target = || {
            platform::windows(false)
                .into_iter()
                .find(|w| {
                    point.0 >= w.x && point.1 >= w.y && point.0 < w.x + w.w && point.1 < w.y + w.h
                })
                .map(|w| w.handle)
        };
        #[cfg(target_os = "linux")]
        let source = crate::linux::Source::resume(&mut portal, screen, false)?;
        let mut origin = None;
        let mut stalled = 0;
        let mut step_time = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let (dir, reset, step) = {
                let mut s = self.0.lock().unwrap();
                (
                    s.direction,
                    std::mem::take(&mut s.reset),
                    std::mem::take(&mut s.step),
                )
            };
            if dir != (0, 0) && step_time.elapsed() >= Duration::from_millis(230) {
                let hit = target();
                let prev = origin.get_or_insert(hit);
                crate::studio::trace(format!("scroll target {hit:?} {point:?}"));
                if hit.is_none() || hit != *prev || !platform::scroll(point, dir) {
                    self.0.lock().unwrap().direction = (0, 0);
                    self.show(&pan, "已暂停，请手动滚动", &wake);
                } else {
                    thread::sleep(Duration::from_millis(125))
                }
                step_time = Instant::now();
            } else if dir == (0, 0) {
                origin = None;
                stalled = 0
            }
            if stop.load(Ordering::Relaxed) {
                break;
            }
            #[cfg(target_os = "linux")]
            let mut part = match source.snapshot(area, 140)? {
                Some(img) => img,
                None => continue,
            };
            #[cfg(not(target_os = "linux"))]
            let mut part = screen.freeze_area(false, area)?;
            if !hdr {
                part.sdr()
            }
            let old = pan.missed;
            if reset {
                pan = Panorama::start(part);
                self.show(&pan, "已重置", &wake);
            } else if pan.add(part)? {
                stalled = 0;
                self.show(&pan, "拼接中", &wake)
            } else {
                stalled += 1;
                if pan.missed != old {
                    self.show(&pan, "请回退并慢滚", &wake)
                } else if step {
                    self.show(&pan, "画面未变化", &wake)
                }
                if stalled > 8 && dir != (0, 0) {
                    self.0.lock().unwrap().direction = (0, 0);
                    self.show(&pan, "已停止自动滚动", &wake)
                }
                thread::sleep(Duration::from_millis(88))
            }
        }
        let choice = self.0.lock().unwrap().finish.unwrap_or(Intent::Scroll);
        crate::studio::trace(format!(
            "stitch accepted={} missed={}",
            pan.accepted, pan.missed
        ));
        Ok((pan.canvas, choice))
    }
}

#[cfg(test)]
mod rendering {
    use super::*;
    use crate::{
        chrome::Canvas,
        editor::{Editor, Tool},
        palette::Palette,
        studio::theme,
    };
    use cpui::{App, Context, Frame, Offscreen, Sizing};
    struct Board(Control);
    impl App for Board {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.0.ui(ui);
        }
    }
    struct Bar {
        palette: Palette,
        editor: Editor,
    }
    impl App for Bar {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.palette.input(&mut self.editor, ui, None, None, false);
            ui.custom_area(0, Sizing::FILL, Sizing::FILL);
        }
        fn paint(&mut self, _: u32, f: &mut Frame<'_>, clip: Rect) {
            self.palette
                .draw(&mut Canvas { f, clip }, &self.editor, false, false);
        }
    }
    fn render<A: App>(name: &str, app: &mut A, w: f32, h: f32) {
        let mut ui = Context::new(theme());
        let scale = if cfg!(windows) { 1.5 } else { 2. };
        let mut off = Offscreen::new(w, h, scale).unwrap();
        for _ in 0..5 {
            ui.frame(&mut off, app);
        }
        let snap = off.snapshot();
        assert!(snap.pixels.windows(2).filter(|c| c[0] != c[1]).count() > 150);
        if let Some(dir) = std::env::var_os("SHUNYING_TEST_PANEL") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let data: Vec<u8> = snap
                .pixels
                .iter()
                .flat_map(|n| [(n >> 16) as u8, (n >> 8) as u8, *n as u8])
                .collect();
            image::save_buffer(
                dir.join(format!("{name}.png")),
                &data,
                snap.width,
                snap.height,
                image::ColorType::Rgb8,
            )
            .unwrap()
        }
    }
    #[test]
    fn control_and_property_rows() {
        let port = Port::default();
        let chart = Arc::new(Scene::chart());
        let img = crate::archive::thumb(&chart, 130, 104);
        let (w, h) = img.dimensions();
        let mut board = Board(Control {
            port,
            screen: Default::default(),
            r: Rect::new(0., 0., WIDTH, HEIGHT),
            placed: true,
            frame: Rect::new(0., 0., 100., 100.),
            attached: true,
            preview: true,
            down: None,
            stamp: 0,
            bitmap: Bitmap::from_rgba(w, h, img.into_raw()),
        });
        {
            let mut state = board.0.port.0.lock().unwrap();
            state.note = "640 × 320 · 4 帧   拼接中".into();
            state.direction = (1, 1);
        }
        render("scroll", &mut board, WIDTH, HEIGHT);
        for (tool, file) in [
            (Tool::Box, "box"),
            (Tool::Line, "line"),
            (Tool::Pen, "pen"),
            (Tool::Text, "label"),
            (Tool::Light, "spotlight"),
            (Tool::Stamp, "stamp"),
        ] {
            let mut editor = Editor::new(chart.clone(), 1.);
            editor.live = true;
            editor.all();
            editor.sticky = true;
            editor.choose(tool);
            if tool == Tool::Text {
                editor.style.text = "瞬影".into();
                editor.style.fill = true;
                editor.style.outline = Some(0xffffff)
            }
            let height = Palette::height(&editor);
            let mut bar = Bar {
                palette: Palette::default(),
                editor,
            };
            render(file, &mut bar, Palette::WIDTH, height);
        }
    }
}

#[test]
fn frame_visible_throughout_scroll_with_clear_center() {
    for scale in [1., 1.25, 1.5, 2.] {
        let screen = Screen {
            w: 1920,
            h: 1080,
            scale,
            ..Default::default()
        };
        let a = Area {
            x: 310,
            y: 220,
            w: 260,
            h: 510,
        };
        let r = frame_bounds(screen, a);
        assert!(r.x + 3. <= 310. / scale && r.y + 3. <= 220. / scale);
        assert!(r.x + r.w - 3. >= 570. / scale && r.y + r.h - 3. >= 730. / scale);
        let all = frame_bounds(screen, Area::all(screen.w, screen.h));
        assert_eq!(
            (all.x, all.y, all.w, all.h),
            (0., 0., 1920. / scale, 1080. / scale)
        );
        let mut renderer =
            cpui_render::Renderer::offscreen(1., 1., scale, cpui::Color::hex(0)).unwrap();
        let image = renderer.draw_transparent(r.w, r.h, |f| outline(f, f.bounds()));
        let (w, h) = (image.width as usize, image.height as usize);
        for (x, y) in [(w / 2, 1), (w / 2, h - 2), (1, h / 2), (w - 2, h / 2)] {
            assert_ne!(image.pixels[y * w + x] >> 24, 0);
        }
        assert_eq!(image.pixels[(h / 2) * w + w / 2], 0);
    }
}
