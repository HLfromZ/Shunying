//! A movable editor for finished images. Only the display transform changes
//! when navigating. The document, selection, and output stay in source pixels.
use crate::{
    chrome::{self, Canvas, hit},
    desktop::Screen,
    editor::{Editor, P, Tool},
    palette::Palette,
    platform,
    scene::Area,
};
use cpui::{CursorIcon, Rect, Ui};

const HEADER: f32 = 42.;
const MARGIN: f32 = 16.;

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Smaller,
    Larger,
    Actual,
    Fit,
}

pub struct Workspace {
    pub window: Rect,
    view: Rect,
    dpi: f32,
    fitted: bool,
    drag: Option<(P, P, bool)>,
    hover: Option<Button>,
    pressed: Option<Button>,
    shown: Option<(Rect, P)>,
}

impl Workspace {
    pub fn new(display: Screen, ed: &mut Editor) -> Self {
        let dpi = display.scale;
        let sw = display.w as f32 / dpi;
        let sh = display.h as f32 / dpi;
        let w = (ed.base.w as f32 / dpi + 2. * MARGIN)
            .min(sw * 0.88)
            .max(Palette::WIDTH + 2. * MARGIN)
            .min(sw)
            .floor();
        let h = (ed.base.h as f32 / dpi + HEADER + 2. * MARGIN + 107.)
            .max(460.)
            .min(sh * 0.84)
            .floor();
        let window = Rect::new(((sw - w) * 0.5).round(), ((sh - h) * 0.5).round(), w, h);
        let mut s = Self {
            window,
            view: Rect::new(0., 0., 0., 0.),
            dpi,
            fitted: true,
            drag: None,
            hover: None,
            pressed: None,
            shown: None,
        };
        s.layout(ed, (w, h), Palette::height(ed));
        s
    }
    pub fn layout(&mut self, ed: &mut Editor, size: P, bar: f32) {
        let view = Rect::new(0., HEADER, size.0, (size.1 - HEADER - bar - 16.).max(1.));
        if self.view != view {
            self.view = view;
            if self.fitted {
                self.fit(ed)
            } else {
                self.constrain(ed);
                ed.touch()
            }
        }
    }
    fn centre(&self) -> P {
        (self.view.w * 0.5, self.view.y + self.view.h * 0.5)
    }
    fn fit_zoom(&self, ed: &Editor) -> f32 {
        ((self.view.w - 2. * MARGIN).max(1.) / ed.base.w as f32)
            .min((self.view.h - 2. * MARGIN).max(1.) / ed.base.h as f32)
            .min(1. / self.dpi)
    }
    fn fit(&mut self, ed: &mut Editor) {
        self.fitted = true;
        ed.zoom = self.fit_zoom(ed);
        let (x, y) = self.centre();
        ed.offset = (
            (x - ed.base.w as f32 * ed.zoom / 2.).round(),
            (y - ed.base.h as f32 * ed.zoom / 2.).round(),
        );
        ed.touch()
    }
    fn constrain(&self, ed: &mut Editor) {
        let image = ed.image_rect();
        let keep_x = 48f32.min(image.w * 0.5);
        let keep_y = 48f32.min(image.h * 0.5);
        let max_x = (self.view.w - keep_x).max(keep_x - image.w);
        let max_y = (self.view.h - keep_y).max(keep_y - image.h);
        ed.offset = (
            image.x.clamp(keep_x - image.w, max_x),
            self.view.y + (image.y - self.view.y).clamp(keep_y - image.h, max_y),
        );
    }
    fn zoom_to(&mut self, ed: &mut Editor, anchor: P, zoom: f32) {
        let z = zoom.clamp(self.fit_zoom(ed) * 0.25, 8. / self.dpi);
        let k = z / ed.zoom;
        ed.offset = (
            anchor.0 + (ed.offset.0 - anchor.0) * k,
            anchor.1 + (ed.offset.1 - anchor.1) * k,
        );
        ed.zoom = z;
        self.fitted = false;
        self.constrain(ed);
        ed.touch()
    }
    fn buttons(&self) -> [(Button, Rect, &'static str); 4] {
        let w = self.view.w;
        [
            (Button::Smaller, Rect::new(w - 244., 6., 32., 30.), "−"),
            (Button::Larger, Rect::new(w - 147., 6., 32., 30.), "+"),
            (Button::Actual, Rect::new(w - 111., 6., 48., 30.), "1:1"),
            (Button::Fit, Rect::new(w - 58., 6., 50., 30.), "适应"),
        ]
    }
    pub fn sync(&mut self, ed: &Editor, _title: &str, size: P) {
        let rect = ed.image_rect();
        if self.shown != Some((rect, size)) {
            #[cfg(not(target_os = "linux"))]
            platform::image_frame(_title, rect, size);
            self.shown = Some((rect, size))
        }
    }
    pub fn contains(&self, p: P) -> bool {
        hit(self.view, p)
    }
    fn can_pan(&self, ed: &Editor, p: P) -> bool {
        if !hit(self.view, p) {
            return false;
        }
        let img = ed.image_rect();
        if !hit(img, p) {
            return true;
        }
        if ed.tool != Tool::Crop || ed.area != Some(Area::all(ed.base.w, ed.base.h)) {
            return false;
        }
        let q = ed.source_point(p);
        if ed.layer.hit(q).is_some() {
            return false;
        }
        let inset = |v: f32, span: f32| v.min(span - v) > 6f32.min(span * 0.2);
        inset(p.0 - img.x, img.w) && inset(p.1 - img.y, img.h)
    }
    pub fn input(&mut self, ed: &mut Editor, ui: &mut Ui<'_>, p: Option<P>, on_bar: bool) -> bool {
        let i = ui.input();
        if let Some((start, old, middle)) = self.drag {
            if let Some(q) = p {
                ed.offset = (old.0 + q.0 - start.0, old.1 + q.1 - start.1);
                self.fitted = false;
                self.constrain(ed);
                ed.touch()
            }
            if if middle {
                i.middle_released || !i.middle_down
            } else {
                i.released || !i.down
            } {
                self.drag = None;
            }
            ui.set_cursor(CursorIcon::Grabbing);
            return true;
        }
        if ed.dragging() {
            return false;
        }
        let hovered = p.filter(|_| !on_bar).and_then(|pt| {
            self.buttons()
                .into_iter()
                .find(|v| hit(v.1, pt))
                .map(|v| v.0)
        });
        if hovered != self.hover {
            self.hover = hovered;
            ed.touch()
        }
        if i.pressed {
            self.pressed = hovered
        }
        if i.released
            && let Some(key) = self.pressed.take()
        {
            if Some(key) == hovered {
                match key {
                    Button::Fit => self.fit(ed),
                    Button::Actual => self.zoom_to(ed, self.centre(), 1. / self.dpi),
                    Button::Smaller => self.zoom_to(ed, self.centre(), ed.zoom / 1.25),
                    Button::Larger => self.zoom_to(ed, self.centre(), ed.zoom * 1.25),
                }
            }
            return true;
        }
        if on_bar {
            return true;
        }
        let Some(p) = p else { return false };
        if p.1 < HEADER {
            let down = i.pressed;
            if hovered.is_some() {
                ui.set_cursor(CursorIcon::Pointer)
            } else {
                ui.set_cursor(CursorIcon::Grab);
                if down {
                    ui.drag_window()
                }
            }
            return true;
        }
        if !hit(self.view, p) {
            return true;
        }
        if let Some(zoom) = i.pinch {
            self.zoom_to(ed, zoom.center, ed.zoom * zoom.factor);
            return true;
        }
        if !i.scroll_notches && !platform::mods().0 && (i.scroll_x != 0. || i.scroll != 0.) {
            let image = ed.image_rect();
            if image.w > self.view.w || image.h > self.view.h {
                ed.offset = (ed.offset.0 - i.scroll_x, ed.offset.1 - i.scroll);
                self.constrain(ed);
                self.fitted = false;
                ed.touch();
                return true;
            }
        }
        if i.scroll != 0. {
            let step = if i.scroll_notches {
                -i.scroll.signum() * 0.18
            } else {
                (-i.scroll * 0.004).clamp(-0.5, 0.5)
            };
            let anchor = if hit(ed.image_rect(), p) {
                p
            } else {
                self.centre()
            };
            self.zoom_to(ed, anchor, ed.zoom * step.exp());
            return true;
        }
        if i.middle_pressed || self.can_pan(ed, p) {
            if i.middle_pressed || i.pressed {
                self.drag = Some((p, ed.offset, i.middle_pressed))
            }
            ui.set_cursor(CursorIcon::Grab);
            return true;
        }
        !hit(ed.image_rect(), p)
    }

    pub fn draw(&self, c: &mut Canvas, ed: &Editor) {
        let r = ed.image_rect().intersect(self.view);
        let w = c.clip.w;
        let bottom = self.view.y + self.view.h;
        let bg = 0x14191f;
        for strip in [
            Rect::new(0., HEADER, w, r.y - HEADER),
            Rect::new(0., r.y, r.x, r.h),
            Rect::new(r.x + r.w, r.y, w - r.x - r.w, r.h),
            Rect::new(0., r.y + r.h, w, bottom - r.y - r.h),
        ] {
            if strip.w > 0. && strip.h > 0. {
                c.tile(strip, bg)
            }
        }
        c.tile(Rect::new(0., 0., w, HEADER), chrome::BG);
        c.tile(Rect::new(0., bottom, w, c.clip.h - bottom), chrome::BG);
        c.tile(Rect::new(0., HEADER - 1., w, 1.), chrome::EDGE);
        c.tile(Rect::new(0., bottom, w, 1.), chrome::EDGE);
        c.outline(c.clip, chrome::EDGE);
        let area = ed.area.unwrap_or(Area::all(ed.base.w, ed.base.h));
        c.symbol(cpui::IconName::GripVertical, 14., 21., 16., chrome::QUIET);
        c.text(29., 21., "图片编辑", 15., chrome::LETTER);
        c.text(
            109.,
            21.,
            &format!("{} × {}", area.w, area.h),
            13.,
            chrome::ACTIVE,
        );
        if w >= 650. {
            c.text(
                229.,
                21.,
                if cfg!(target_os = "macos") {
                    "拖动平移 · 双指缩放"
                } else {
                    "拖动平移 · 滚轮缩放"
                },
                12.,
                chrome::QUIET,
            )
        }
        c.center(
            Rect::new(w - 212., 6., 65., 30.),
            &format!("{:.1}%", ed.zoom * self.dpi * 100.),
            12.,
            chrome::LETTER,
        );
        for (b, r, label) in self.buttons() {
            if self.hover == Some(b) {
                c.button(r, chrome::HOVER)
            } else if b == Button::Fit && self.fitted {
                c.button(r, chrome::CHOSEN)
            }
            if matches!(b, Button::Smaller | Button::Larger) {
                c.symbol(
                    if b == Button::Smaller {
                        cpui::IconName::Minus
                    } else {
                        cpui::IconName::Plus
                    },
                    r.x + r.w * 0.5,
                    r.y + r.h * 0.5,
                    17.,
                    chrome::LETTER,
                )
            } else {
                c.center(r, label, 13., chrome::LETTER)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use std::sync::Arc;
    #[test]
    fn narrow_and_wide_images_do_not_size_the_controls() {
        for (dpi, w, h) in [(1., 1280, 720), (1.5, 3840, 2160), (2., 4148, 2680)] {
            for (iw, ih) in [(90, 25000), (18000, 120), (8, 19)] {
                let s = Screen {
                    w,
                    h,
                    scale: dpi,
                    ..Default::default()
                };
                let mut ed = Editor::new(
                    Arc::new(Scene {
                        w: iw,
                        h: ih,
                        pixels: vec![],
                    }),
                    1. / dpi,
                );
                ed.all();
                let mut ws = Workspace::new(s, &mut ed);
                for tool in [Tool::Crop, Tool::Line, Tool::Text, Tool::Stamp] {
                    ed.choose(tool);
                    let bar = Palette::height(&ed);
                    ws.layout(&mut ed, (ws.window.w, ws.window.h), bar);
                    assert!(ws.window.w >= Palette::WIDTH + 16.);
                    assert!(ws.window.x > 0. && ws.window.y > 0.);
                    let r = ed.image_rect();
                    assert!(
                        r.y > HEADER
                            && r.x > 0.
                            && r.y + r.h < ws.window.h - bar
                            && r.x + r.w < ws.window.w
                    );
                    assert_eq!(ed.area, Some(Area::all(iw, ih)));
                }
            }
        }
    }
    #[test]
    fn zoom_and_translation_do_not_move_annotations_in_exports() {
        let s = Screen {
            w: 3840,
            h: 2160,
            scale: 1.5,
            ..Default::default()
        };
        let base = Arc::new(Scene::chart());
        let render = |navigate: bool| {
            let mut ed = Editor::new(base.clone(), 1. / s.scale);
            ed.all();
            let mut ws = Workspace::new(s, &mut ed);
            if navigate {
                let p = ws.centre();
                let a = ed.source_point(p);
                ws.zoom_to(&mut ed, p, 1.25);
                let b = ed.source_point(p);
                assert!((a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001);
                ed.offset = (82., 62.);
            }
            ed.choose(Tool::Box);
            for (x, y, start) in [(72., 54., true), (219., 177., false)] {
                ed.pointer(
                    (ed.offset.0 + x * ed.zoom, ed.offset.1 + y * ed.zoom),
                    start,
                    !start,
                );
            }
            ed.choose(Tool::Stamp);
            let img = ed.finish().unwrap();
            assert_eq!((img.w, img.h), (640, 320));
            assert!(img.headroom() > 2.95);
            img
        };
        let before = render(false);
        let after = render(true);
        assert!(
            before
                .pixels
                .iter()
                .zip(after.pixels)
                .all(|(p, q)| p.iter().zip(q).all(|(a, b)| (*a - b).abs() < 0.005))
        );
    }
}
