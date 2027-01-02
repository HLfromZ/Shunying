//! A temporary color draft. Only Apply changes a mark or its undo history.
use super::*;
use crate::editor::P;
use cpui::Key;
use cpui_render::{ColorStop, GradientShape, StrokeStyle};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsv {
    hue: f32,
    saturation: f32,
    value: f32,
}

fn components(rgb: u32) -> [u8; 3] {
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]
}

fn pack([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

impl Hsv {
    fn from_rgb(rgb: u32, previous_hue: f32) -> Self {
        let [r, g, b] = components(rgb).map(|v| v as f32 / 255.);
        let value = r.max(g).max(b);
        let delta = value - r.min(g).min(b);
        let hue = if delta == 0. {
            previous_hue
        } else if value == r {
            ((g - b) / delta).rem_euclid(6.) / 6.
        } else if value == g {
            ((b - r) / delta + 2.) / 6.
        } else {
            ((r - g) / delta + 4.) / 6.
        };
        Self {
            hue,
            saturation: if value == 0. { 0. } else { delta / value },
            value,
        }
    }

    fn pure(hue: f32) -> [f32; 3] {
        let h = hue * 6.;
        [0., 4., 2.].map(|off| (((h + off) % 6. - 3.).abs() - 1.).clamp(0., 1.))
    }

    fn rgb(self) -> u32 {
        pack(
            Self::pure(self.hue)
                .map(|v| ((1. - self.saturation * (1. - v)) * self.value * 255.).round() as u8),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Plane,
    Hue,
    Channel(usize),
    Original,
    Cancel,
    Apply,
}
use Control::*;

impl Control {
    fn rect(self, r: Rect) -> Rect {
        let (x, y, w, h) = match self {
            Plane => (14., 48., 263., r.h - 62.),
            Hue => (291., 48., 19., r.h - 62.),
            Channel(i) => (
                356.,
                49. + (r.h - 100.) / 3. * (i as f32 + 0.5) - 13.,
                235.,
                26.,
            ),
            Original => (330., r.h - 42., 38., 28.),
            Cancel => (488., r.h - 42., 70., 28.),
            Apply => (566., r.h - 42., 76., 28.),
        };
        Rect::new(r.x + x, r.y + y, w, h)
    }
    fn at(r: Rect, p: P) -> Option<Self> {
        [
            Plane,
            Hue,
            Channel(0),
            Channel(1),
            Channel(2),
            Original,
            Cancel,
            Apply,
        ]
        .into_iter()
        .find(|k| hit(k.rect(r), p))
    }
}

pub(super) struct Mixer {
    original: u32,
    hsv: Hsv,
    hover: Option<Control>,
    pressed: Option<Control>,
    active: Option<usize>,
    plane: Vec<u8>,
}

impl Mixer {
    pub(super) fn new(original: u32, rgb: u32) -> Self {
        let mut m = Self {
            original,
            hsv: Hsv::from_rgb(rgb, 0.),
            hover: None,
            pressed: None,
            active: None,
            plane: vec![],
        };
        m.refresh();
        m
    }
    fn refresh(&mut self) {
        // Generate in sRGB so the color under the marker matches the RGB fields.
        let pure = Hsv::pure(self.hsv.hue);
        self.plane.clear();
        self.plane.reserve(256 * 160 * 4);
        for y in (0..160).rev() {
            let v = y as f32 / 159.;
            for x in 0..256 {
                let [r, g, b] = pure.map(|c| ((255. - x as f32 * (1. - c)) * v).round() as u8);
                self.plane.extend_from_slice(&[r, g, b, 255]);
            }
        }
    }
    fn adjust(&mut self, id: Control, p: P, r: Rect) {
        let t = id.rect(r);
        let x = ((p.0 - t.x) / t.w).clamp(0., 1.);
        let y = ((p.1 - t.y) / t.h).clamp(0., 1.);
        let old = self.hsv.hue;
        match id {
            Hue => self.hsv.hue = y,
            Plane => {
                self.hsv.saturation = x;
                self.hsv.value = 1. - y;
            }
            Channel(i) => {
                let mut rgb = components(self.hsv.rgb());
                rgb[i] = (255. * x).round() as u8;
                self.hsv = Hsv::from_rgb(pack(rgb), old);
            }
            _ => return,
        }
        if self.hsv.hue != old {
            self.refresh();
        }
    }

    pub(super) fn keyboard(&mut self, ui: &mut Ui<'_>, ed: &mut Editor) -> super::chooser::Outcome {
        use super::chooser::Outcome;
        if ui.take_key(Key::Enter) {
            return Outcome::Apply(self.hsv.rgb());
        }
        if let Some(i) = self.active {
            let step = if ui.input().shift { 10 } else { 1 };
            let delta = if ui.take_key(Key::Left) || ui.take_key(Key::Down) {
                -step
            } else if ui.take_key(Key::Right) || ui.take_key(Key::Up) {
                step
            } else {
                return Outcome::Stay;
            };
            let mut rgb = components(self.hsv.rgb());
            rgb[i] = rgb[i].saturating_add_signed(delta);
            let old = self.hsv.hue;
            self.hsv = Hsv::from_rgb(pack(rgb), old);
            if self.hsv.hue != old {
                self.refresh()
            }
            ed.touch();
            ui.waker().wake()
        }
        Outcome::Stay
    }

    pub(super) fn input(
        &mut self,
        ui: &mut Ui<'_>,
        ed: &mut Editor,
        r: Rect,
        p: Option<P>,
    ) -> super::chooser::Outcome {
        use super::chooser::Outcome;
        let hover = p.and_then(|p| Control::at(r, p));
        if self.hover != hover || ui.input().pressed || ui.input().released {
            ed.touch();
        }
        self.hover = hover;
        if ui.input().pressed {
            if p.is_none_or(|q| !hit(r, q)) {
                return Outcome::Cancel;
            }
            self.active = match hover {
                Some(Channel(i)) => Some(i),
                _ => None,
            };
            self.pressed = hover;
        }
        if let Some(ctrl) = self.pressed
            && let Some(p) = p
        {
            let before = self.hsv;
            self.adjust(ctrl, p, r);
            if self.hsv != before {
                ed.touch();
            }
        }
        if let Some(ctrl) = self.pressed.or(hover) {
            ui.set_cursor(if ctrl == Plane {
                CursorIcon::Crosshair
            } else {
                CursorIcon::Pointer
            });
        }
        if ui.input().released {
            match self.pressed.take().filter(|&v| Some(v) == hover) {
                Some(Apply) => return Outcome::Apply(self.hsv.rgb()),
                Some(Cancel) => return Outcome::Cancel,
                Some(Original) => *self = Self::new(self.original, self.original),
                _ => {}
            }
        }
        self.keyboard(ui, ed)
    }

    pub(super) fn draw(&self, c: &mut Canvas, r: Rect, channel: &str) {
        c.symbol(Icon::Palette, r.x + 24., r.y + 22., 18., ACTIVE);
        c.text(r.x + 42., r.y + 22., "调色盘", 15., LETTER);
        c.center(
            Rect::new(r.x + 179., r.y + 8., 132., 27.),
            channel,
            13.,
            ACTIVE,
        );
        let plane = Plane.rect(r);
        c.f.pixels_scaled(plane, 256, 160, &self.plane, c.clip);
        let mx = plane.x + self.hsv.saturation * plane.w;
        let my = plane.y + (1. - self.hsv.value) * plane.h;
        for (radius, width, color) in [(6., 3., INK), (6., 1.7, 0xffffff)] {
            c.f.stroke(
                &[Stroke::Circle(mx, my, radius)],
                width,
                Color::hex(color),
                c.clip,
            );
        }
        let hue = Hue.rect(r);
        let stops: [ColorStop; 7] = std::array::from_fn(|i| {
            let t = i as f32 / 6.;
            ColorStop::new(
                Color::hex(pack(Hsv::pure(t).map(|x| (255. * x).round() as u8))),
                t,
            )
        });
        c.f.fill_gradient(hue, 4., GradientShape::Linear(180.), &stops, c.clip);
        let marker = Rect::new(
            hue.x - 3.,
            hue.y + hue.h * self.hsv.hue - 3.,
            hue.w + 6.,
            6.,
        );
        c.f.stroke_rounded(marker, 2., StrokeStyle::new(3.), Color::hex(INK), c.clip);
        c.f.stroke_rounded(
            marker,
            2.,
            StrokeStyle::new(1.5),
            Color::hex(0xffffff),
            c.clip,
        );

        let rgb = self.hsv.rgb();
        let values = components(rgb);
        c.text(r.x + 330., r.y + 22., "RGB", 13., QUIET);
        c.center(
            Rect::new(r.x + 495., r.y + 7., 147., 29.),
            &format!("#{rgb:06X}"),
            16.,
            LETTER,
        );
        for (i, value) in values.into_iter().enumerate() {
            let rect = Channel(i).rect(r);
            let y = rect.y + 13.;
            let active = self.active == Some(i);
            c.text(
                r.x + 330.,
                y,
                ["R", "G", "B"][i],
                13.,
                if active { ACTIVE } else { QUIET },
            );
            let t = value as f32 / 255.;
            let stops: [ColorStop; 9] = std::array::from_fn(|j| {
                let mut v = values;
                v[i] = (255. * j as f32 / 8.).round() as u8;
                ColorStop::new(Color::hex(pack(v)), j as f32 / 8.)
            });
            c.f.fill_gradient(
                Rect::new(rect.x, y - 4., rect.w, 8.),
                4.,
                GradientShape::Linear(90.),
                &stops,
                c.clip,
            );
            let left = rect.x + rect.w * t - 6.;
            c.f.rounded(Rect::new(left - 1., y - 8., 14., 16.), 5., Color::hex(INK));
            c.f.rounded(Rect::new(left, y - 7., 12., 14.), 4., Color::hex(LETTER));
            let label = Rect::new(r.x + 600., rect.y, 45., 26.);
            if active {
                c.button(label, CHOSEN)
            }
            c.center(
                label,
                &value.to_string(),
                13.,
                if active { ACTIVE } else { LETTER },
            );
        }
        let chip = Original.rect(r);
        c.button(chip, self.original);
        c.symbol(Icon::ChevronRight, chip.x + 49., chip.y + 14., 15., QUIET);
        c.button(Rect::new(chip.x + 60., chip.y, 52., chip.h), rgb);
        for (id, text) in [(Cancel, "取消"), (Apply, "应用")] {
            let b = id.rect(r);
            c.button(
                b,
                match (id == Apply, self.hover == Some(id)) {
                    (true, true) => ACCENT_HOVER,
                    (true, false) => ACTIVE,
                    (false, true) => HOVER,
                    (false, false) => FIELD,
                },
            );
            c.center(b, text, 13., if id == Apply { INK } else { LETTER });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsv_roundtrip_and_achromatic_hue() {
        for value in (0..=0xffffff).step_by(157) {
            assert_eq!(Hsv::from_rgb(value, 0.).rgb(), value);
        }
        assert_eq!(Hsv::from_rgb(0xaaaaaa, 0.34).hue, 0.34);
    }
    #[test]
    fn drag_clamps_and_rgb_is_exact() {
        let mut m = Mixer::new(0, 0);
        let r = Rect::new(70., 50., 656., 208.);
        let h = Hue.rect(r);
        m.adjust(Hue, (h.x, h.y + h.h / 3.), r);
        m.adjust(Plane, (900., 0.), r);
        assert_eq!(m.hsv.rgb(), 0x00ff00);
        for (i, code) in [0x16, 0x90, 0xc5].into_iter().enumerate() {
            let t = Channel(i).rect(r);
            m.adjust(Channel(i), (t.x + t.w * code as f32 / 255., t.y), r);
        }
        assert_eq!(m.hsv.rgb(), 0x1690c5);
    }
}
