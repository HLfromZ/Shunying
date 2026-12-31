//! Shared control surfaces. All coordinates here are in logical points
use cpui::{Color, Rect};
use cpui_render::{Font, Frame, Stroke, StrokeStyle};
pub const W: f32 = 844.;
pub const H: f32 = 562.;
pub const BG: u32 = 0x161b23;
pub const FIELD: u32 = 0x242c37;
pub const EDGE: u32 = 0x323e4b;
pub const HOVER: u32 = 0x344352;
pub const ACTIVE: u32 = 0x8adacc;
pub const LETTER: u32 = 0xedf2f7;
pub const QUIET: u32 = 0xa6b5c5;
pub const INK: u32 = 0x102e30;
pub const CHOSEN: u32 = 0x233e42;

pub const CORNER: f32 = 6.;
pub const PANEL_RADIUS: f32 = 9.;
pub const ACCENT_HOVER: u32 = 0xa8e9dd;
pub const ACCENT_PRESSED: u32 = 0x71bfb3;
pub const BAR_EDGE: u32 = 0x43505f;

pub struct Canvas<'p, 'a> {
    pub f: &'p mut Frame<'a>,
    pub clip: Rect,
}
impl Canvas<'_, '_> {
    pub fn tile(&mut self, r: Rect, c: u32) {
        self.f.rect(r, Color::hex(c))
    }
    pub fn button(&mut self, r: Rect, c: u32) {
        self.f.rounded(r, CORNER, Color::hex(c));
    }
    pub fn outline(&mut self, r: Rect, c: u32) {
        self.f
            .stroke_rounded(r, 0., StrokeStyle::new(1.), Color::hex(c), self.clip)
    }
    pub fn text(&mut self, x: f32, y: f32, s: &str, size: f32, c: u32) {
        let s = crate::locale::t(s);
        let font = if size >= 16. {
            Font::ui(size).bold()
        } else {
            Font::ui(size)
        };
        self.f
            .text(font, (x, y + size * 0.36), s, Color::hex(c), self.clip);
    }
    pub fn center(&mut self, r: Rect, s: &str, size: f32, c: u32) {
        let s = crate::locale::t(s);
        let width = self.f.measure(Font::ui(size), s);
        let size = size.min(size * (r.w - 6.) / width.max(1.));
        let w = self.f.measure(Font::ui(size), s);
        self.text(r.x + (r.w - w) * 0.5, r.y + r.h / 2., s, size, c)
    }
    pub fn path(&mut self, x: f32, y: f32, pts: &[(f32, f32)], size: f32, c: u32) {
        let lines: Vec<_> = pts
            .windows(2)
            .map(|p| Stroke::Line(p[0].0 + x, p[0].1 + y, p[1].0 + x, p[1].1 + y))
            .collect();
        self.f.stroke(&lines, size, Color::hex(c), self.clip);
    }
    pub fn icon(&mut self, kind: Glyph, x: f32, y: f32, c: u32) {
        use Glyph::*;
        let stroke = 1.55;
        match kind {
            FrameBox => {
                for (dx, dy) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
                    self.path(
                        x,
                        y,
                        &[(dx * 4., dy * 9.), (dx * 10., dy * 9.), (dx * 10., dy * 3.)],
                        stroke,
                        c,
                    );
                }
                self.path(x, y, &[(-4., 0.), (4., 0.)], 1.4, c);
                self.path(x, y, &[(0., -4.), (0., 4.)], 1.4, c);
            }
            X => {
                self.path(x, y, &[(-5., -5.), (5., 5.)], 1.6, c);
                self.path(x, y, &[(-5., 5.), (5., -5.)], 1.6, c);
            }
            Tick => self.path(x, y, &[(-4., 0.), (-1., 3.), (4., -3.)], 1.7, c),
        }
    }
    pub fn symbol(&mut self, icon: cpui::IconName, x: f32, y: f32, size: f32, col: u32) {
        use cpui_icons::Shape;
        let k = size / cpui_icons::GRID;
        let (l, t) = (x - size * 0.5, y - size * 0.5);
        let mut lines = Vec::with_capacity(8);
        for item in &icon.shapes() {
            lines.push(match *item {
                Shape::Circle {
                    center: (a, b),
                    radius,
                } => Stroke::Circle(l + a * k, t + b * k, radius * k),
                Shape::Line {
                    from: (a, b),
                    to: (u, v),
                } => Stroke::Line(l + a * k, t + b * k, l + u * k, t + v * k),
                Shape::Arc {
                    center: (a, b),
                    radius,
                    start,
                    end,
                } => Stroke::Arc(
                    l + a * k,
                    t + b * k,
                    radius * k,
                    start.to_radians(),
                    end.to_radians(),
                ),
            })
        }
        self.f
            .stroke(&lines, (2. * k).max(1.25), Color::hex(col), self.clip)
    }
    pub fn checkbox(&mut self, x: f32, y: f32, label: &str, value: bool, hover: bool) {
        let r = Rect::new(x, y - 7., 14., 14.);
        if value {
            self.f.rounded(r, 3., Color::hex(ACTIVE));
            self.icon(Glyph::Tick, x + 7., y, INK)
        } else {
            self.f.stroke_rounded(
                r,
                3.,
                StrokeStyle::new(1.),
                Color::hex(if hover { ACTIVE } else { 0x7f8d9f }),
                self.clip,
            )
        }
        self.text(
            x + 24.,
            y,
            label,
            14.,
            if hover || value { LETTER } else { QUIET },
        );
    }
    pub fn track(&mut self, r: Rect, t: f32) {
        let y = r.y + r.h * 0.5;
        let fill = t.clamp(0., 1.) * r.w;
        self.f
            .rounded(Rect::new(r.x, y - 1.5, r.w, 3.), 1.5, Color::hex(BAR_EDGE));
        if fill > 0. {
            self.f
                .rounded(Rect::new(r.x, y - 1.5, fill, 3.), 1.5, Color::hex(ACTIVE));
        }
        self.f.rounded(
            Rect::new(r.x + fill - 6., y - 6., 12., 12.),
            6.,
            Color::hex(ACTIVE),
        );
        self.f.rounded(
            Rect::new(r.x + fill - 2., y - 2., 4., 4.),
            2.,
            Color::hex(INK),
        );
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    FrameBox,
    X,
    Tick,
}
pub fn hit(r: Rect, p: (f32, f32)) -> bool {
    p.0 >= r.x && p.1 >= r.y && p.0 < r.x + r.w && p.1 < r.y + r.h
}
