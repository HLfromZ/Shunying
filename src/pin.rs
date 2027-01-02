use crate::{
    archive::Operation,
    desktop::{self, Screen, Surface},
    platform,
    scene::{Area, Scene},
    studio::trace,
};
use cpui::{Color, Frame, IconName as Icon, Key, Options, Rect, Ui, Window};
use std::sync::Arc;
const MENU_W: f32 = 386.;
const MENU_H: f32 = 282.;
pub fn popup() -> Window {
    Window::named("print-options")
}
use crate::archive::Pending;
pub struct Request {
    pub data: Arc<Scene>,
    pub surface: Surface,
    pub origin: Option<(Screen, Area)>,
    pub history: Option<Pending>,
}
impl Request {
    pub fn external(data: Scene, surface: Surface) -> Self {
        Self {
            data: Arc::new(data),
            surface,
            origin: None,
            history: None,
        }
    }
}
fn placement(
    displays: &[Screen],
    origin: Option<(Screen, Area)>,
    w: u32,
    h: u32,
) -> Option<(Screen, Area, bool)> {
    if let Some((source, mut area)) = origin
        && let Some(&s) = displays
            .iter()
            .find(|s| s.id == source.id && s.scale == source.scale && area.valid(s.w, s.h))
    {
        // A stitched image can exceed the original viewport. Pan inside it at 1:1.
        area.w = area.w.min(w);
        area.h = area.h.min(h);
        return Some((s, area, true));
    }
    let s = *displays.first()?;
    let scale = fit(s, w, h);
    let w = ((w as f32 * scale).round() as u32).max(1);
    let h = ((h as f32 * scale).round() as u32).max(1);
    Some((
        s,
        Area {
            x: (s.w - w) / 2,
            y: (s.h - h) / 2,
            w,
            h,
        },
        false,
    ))
}
fn fit(s: Screen, w: u32, h: u32) -> f32 {
    (s.w as f32 * 0.85 / w as f32)
        .min(s.h as f32 * 0.85 / h as f32)
        .min(1.)
}
pub struct Pin {
    area: Area,
    history: Option<Pending>,
    pub id: Window,
    pub data: Arc<Scene>,
    pub pass: bool,
    title: String,
    source: Option<Surface>,
    fallback: Option<Vec<u8>>,
    screen: Screen,
    factor: f32,
    fit: f32,
    opacity: f32,
    shown: Option<([f32; 6], f32, bool)>,
    x: f32,
    y: f32,
    resize: bool,
    close: bool,
    menu_focused: bool,
}
impl Pin {
    pub fn open(app: &mut cpui::AppControl<'_>, sequence: u32, request: Request) -> Option<Self> {
        let Request {
            data,
            surface,
            origin,
            history,
        } = request;
        let (s, area, anchored) = placement(&desktop::monitors(), origin, data.w, data.h)?;
        let id = Window::named(("print", sequence));
        let title = format!("Shunying | Pin {sequence}");
        let (x, y) = s.origin();
        let fit = fit(s, data.w, data.h);
        app.open_window(
            id,
            Options::new(&title)
                .size(area.w as f32 / s.scale, area.h as f32 / s.scale)
                .position(x + area.x as f32 / s.scale, y + area.y as f32 / s.scale)
                .transparent(true)
                .always_on_top(true)
                .theme(crate::studio::theme())
                .decorations(false)
                .skip_taskbar(true)
                .resizable(false),
        );
        Some(Self {
            id,
            title,
            data,
            history,
            area,
            source: Some(surface),
            fallback: None,
            screen: s,
            pass: false,
            factor: if anchored { 1. } else { fit },
            fit,
            opacity: 1.,
            shown: None,
            x: 0.,
            y: 0.,
            resize: false,
            close: false,
            menu_focused: false,
        })
    }
    pub fn initial(&self) -> bool {
        self.source.is_some()
    }
    fn zoom(&mut self, n: f32) {
        self.factor = n.clamp(self.fit.min(0.1), 5.);
        self.resize = true;
    }
    pub fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        tag: u32,
        menu: &mut Option<Window>,
        writer: &mut crate::archive::Writer,
    ) -> Option<Operation> {
        if let Some(s) = self.source.take() {
            unsafe extern "C" {
                fn sy_pin_frame(
                    title: *const std::ffi::c_char,
                    screen: Screen,
                    x: u32,
                    y: u32,
                    w: u32,
                    h: u32,
                );
            }
            let a = self.area;
            let title = std::ffi::CString::new(self.title.as_str()).unwrap();
            unsafe { sy_pin_frame(title.as_ptr(), self.screen, a.x, a.y, a.w, a.h) }
            self.fallback = s.present(&self.title, &self.data);
            let ok = self.fallback.is_none();
            trace(format!(
                "pin compositor={ok} screen={} rect={a:?}",
                self.screen.id
            ));
            if let Some(entry) = self.history.take() {
                writer.pin(entry, Arc::clone(&self.data))
            }
        }
        if ui.take_key(Key::Escape) || self.close {
            ui.close_window();
            return None;
        }
        if ui.input().secondary {
            let (x, y) = ui.window_position().unwrap_or((0., 0.));
            let p = ui.pointer().unwrap_or_default();
            let (l, t) = self.screen.origin();
            let scale = self.screen.scale;
            let xx = (x + p.0).clamp(l, l + (self.screen.w as f32 / scale - MENU_W).max(0.));
            let yy = (y + p.1).clamp(t, t + (self.screen.h as f32 / scale - MENU_H).max(0.));
            self.menu_focused = false;
            *menu = Some(self.id);
            ui.open_window(
                popup(),
                Options::new("Shunying | Pin Menu")
                    .size(MENU_W, MENU_H)
                    .position(xx, yy)
                    .theme(crate::studio::theme())
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .focused(true),
            );
        }
        let (w, h) = ui.window_size();
        let s = self.screen.scale;
        let dy = ui.input().scroll;
        let dx = ui.input().scroll_x;
        if !self.pass {
            if let Some(pinch) = ui.input().pinch {
                self.zoom(self.factor * pinch.factor)
            }
            let full = self.data.h as f32 / s * self.factor;
            let wide = self.data.w as f32 / s * self.factor;
            if dy != 0. || dx != 0. {
                if platform::mods().0 || (full <= h + 1. && wide <= w + 1.) {
                    self.zoom(self.factor * (-dy.clamp(-120., 120.) * 0.003).exp())
                } else {
                    self.y += dy / full;
                    self.x += dx / wide;
                    if full <= h + 1. {
                        self.x += dy / wide
                    }
                }
            }
            if ui.input().text.contains('0') {
                self.zoom(1.)
            }
            if ui.input().text.contains('+') || ui.input().text.contains('=') {
                self.zoom(self.factor * 1.2)
            }
            if ui.input().text.contains('-') {
                self.zoom(self.factor / 1.2)
            }
            if ui.input().pressed {
                ui.drag_window()
            }
        }
        if self.resize {
            let width = (self.data.w as f32 * self.factor).min(self.screen.w as f32 * 0.9) / s;
            let height = (self.data.h as f32 * self.factor).min(self.screen.h as f32 * 0.9) / s;
            let (l, t) = self.screen.origin();
            if let Some((x, y)) = ui.window_position() {
                ui.set_window_position(
                    (x + (w - width) / 2.).clamp(l, l + self.screen.w as f32 / s - width),
                    (y + (h - height) / 2.).clamp(t, t + self.screen.h as f32 / s - height),
                );
            }
            ui.set_window_size(width.max(1.), height.max(1.));
            self.resize = false;
            ui.request_repaint();
        }
        let fw = (w * s / (self.factor * self.data.w as f32)).clamp(0.001, 1.);
        let fh = (h * s / (self.factor * self.data.h as f32)).clamp(0.001, 1.);
        self.x = self.x.clamp(0., 1. - fw);
        self.y = self.y.clamp(0., 1. - fh);
        let viewport = [self.x, self.y, fw, fh, w, h];
        #[cfg(not(target_os = "linux"))]
        if self.shown.is_none_or(|v| v.0 != viewport) {
            platform::viewport(&self.title, self.x, self.y, fw, fh);
        }
        if self.shown.is_none_or(|v| v.1 != self.opacity) {
            platform::opacity(&self.title, self.opacity)
        }
        if self.shown.is_none_or(|v| v.2 != self.pass) {
            ui.set_click_through(self.pass);
            desktop::pin_pass(&self.title, self.pass);
        }
        self.shown = Some((viewport, self.opacity, self.pass));
        ui.custom_area(tag, cpui::Sizing::FILL, cpui::Sizing::FILL);
        if ui.take_key(Key::Copy) {
            Some(Operation::Copy)
        } else if crate::studio::shortcut(ui, 'w') {
            ui.close_window();
            None
        } else if crate::studio::shortcut(ui, 's') || ui.input().text.eq_ignore_ascii_case("s") {
            Some(Operation::Save)
        } else {
            None
        }
    }
    pub fn menu(&mut self, ui: &mut Ui<'_>) -> Option<Operation> {
        let mut choice = None;
        let focused = ui.window_focused();
        let mut close = ui.take_key(Key::Escape) || (self.menu_focused && !focused);
        self.menu_focused = focused;
        ui.column().w_fill().h_fill().p(16).gap(12).children(|ui| {
            ui.row().w_fill().items_center().gap(9).children(|ui| {
                ui.icon(Icon::Pin)
                    .text_color(Color::hex(crate::chrome::ACTIVE));
                ui.heading(crate::locale::t("贴图")).text_size(15);
                ui.text(format!("{} × {}", self.data.w, self.data.h))
                    .muted()
                    .text_size(12);
                ui.spacer();
                if ui
                    .button("收起")
                    .icon(Icon::Close)
                    .icon_only()
                    .small()
                    .ghost()
                    .tooltip("Esc")
                    .clicked()
                {
                    close = true
                }
            });
            crate::shell::rule(ui);
            ui.row().gap(6).w_fill().children(|ui| {
                for (label, icon, op) in [
                    ("复制", Icon::Copy, Operation::Copy),
                    ("保存", Icon::Save, Operation::Save),
                    ("编辑", Icon::Edit, Operation::Edit),
                    ("识别", Icon::WholeWord, Operation::Text),
                    ("扫码", Icon::Search, Operation::Scan),
                ] {
                    let b = ui
                        .button(crate::locale::t(label))
                        .icon(icon)
                        .small()
                        .w_fill();
                    let b = match op {
                        Operation::Copy => b.primary().tooltip(crate::shell::command('C')),
                        Operation::Save => b.tooltip(crate::shell::command('S')),
                        _ => b,
                    };
                    if b.clicked() {
                        choice = Some(op);
                        close = true
                    }
                }
            });
            ui.row().w_fill().gap(6).items_center().children(|ui| {
                if ui
                    .button("缩小")
                    .icon(Icon::Minus)
                    .icon_only()
                    .small()
                    .tooltip("−")
                    .clicked()
                {
                    self.zoom(self.factor / 1.25)
                }
                ui.text(format!("{:.0}%", self.factor * 100.)).w(44);
                if ui
                    .button("放大")
                    .icon(Icon::Plus)
                    .icon_only()
                    .small()
                    .tooltip("+")
                    .clicked()
                {
                    self.zoom(self.factor * 1.25)
                }
                ui.spacer();
                if ui
                    .button(crate::locale::t("原始大小"))
                    .small()
                    .tooltip("0")
                    .clicked()
                {
                    self.zoom(1.)
                }
                if ui
                    .button(crate::locale::t("适应屏幕"))
                    .icon(Icon::Expand)
                    .small()
                    .clicked()
                {
                    self.zoom(self.fit)
                }
            });
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.text(crate::locale::t("不透明度")).muted();
                self.opacity = crate::shell::level(
                    ui,
                    "不透明度",
                    (self.opacity * 100.).round() as u32,
                    15..=100,
                    true,
                ) as f32
                    / 100.;
                ui.text(format!("{:.0}%", self.opacity * 100.)).w(44);
            });
            ui.spacer();
            crate::shell::rule(ui);
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                if ui
                    .button(crate::locale::t("鼠标穿透"))
                    .icon(Icon::Mouse)
                    .tooltip("可在瞬影菜单里恢复")
                    .clicked()
                {
                    self.pass = true;
                    close = true
                }
                ui.spacer();
                if ui
                    .button(crate::locale::t("关闭贴图"))
                    .icon(Icon::Close)
                    .ghost()
                    .tooltip(crate::shell::command('W'))
                    .clicked()
                {
                    self.close = true;
                    close = true
                }
            });
        });
        if close {
            ui.close_window()
        }
        if close || ui.input().down || ui.input().released {
            ui.waker().wake()
        }
        choice
    }
    pub fn paint(&self, f: &mut Frame<'_>, r: Rect) {
        if let Some(data) = &self.fallback {
            let image = if let Some(([x, y, fw, fh, ..], _, _)) = self.shown {
                Rect::new(r.x - x * r.w / fw, r.y - y * r.h / fh, r.w / fw, r.h / fh)
            } else {
                r
            };
            f.pixels_scaled(image, self.data.w, self.data.h, data, r)
        }
    }
}

#[test]
fn source_viewport_does_not_follow_the_pointer_or_shrink() {
    let main = Screen {
        id: 1,
        w: 1920,
        h: 1080,
        scale: 1.,
        ..Default::default()
    };
    let side = Screen {
        id: 7,
        left: -3840,
        top: -103,
        w: 3840,
        h: 2160,
        scale: 1.5,
        ..Default::default()
    };
    let crop = Area {
        x: 151,
        y: 191,
        w: 3440,
        h: 1911,
    };
    for h in [1911, 8311] {
        let (target, area, anchored) =
            placement(&[main, side], Some((side, crop)), 3440, h).unwrap();
        assert!(anchored);
        assert_eq!(target.id, 7);
        assert_eq!(area, crop);
    }
    let (_, area, anchored) = placement(&[main], Some((side, crop)), 800, 600).unwrap();
    assert!(!anchored);
    assert_eq!((area.x, area.y), (560, 240));
}
