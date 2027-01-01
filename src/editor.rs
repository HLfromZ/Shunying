pub(crate) mod hdr;
mod preferences;
use crate::scene::{Area, Scene, linear};
use cpui_render::{Color, Font, Frame, Rect, Renderer, Stroke};
pub use preferences::{ColorSlot, Preferences, RECENT_COLORS};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub type P = (f32, f32);
use std::time::{Duration, Instant};
pub const LIFE: Duration = Duration::from_millis(1100);
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathMode {
    #[default]
    Straight,
    Polyline,
    Curve,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub stroke: u32,
    pub brightness: u16,
    pub width: f32,
    pub fill: bool,
    pub inside: u32,
    pub outline: Option<u32>,
    pub line: PathMode,
    pub mask: u8,
    pub size: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    pub tiled: bool,
    pub opacity: f32,
    pub oval: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            stroke: INKS[0],
            brightness: 100,
            width: 3.,
            fill: false,
            inside: 0x202630,
            outline: None,
            line: PathMode::Straight,
            mask: 0,
            size: 24.,
            text: String::new(),
            tiled: true,
            opacity: 0.32,
            oval: false,
        }
    }
}
fn distance(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn segment(q: P, a: P, b: P) -> f32 {
    let v = (b.0 - a.0, b.1 - a.1);
    let t = (((q.0 - a.0) * v.0 + (q.1 - a.1) * v.1) / (v.0 * v.0 + v.1 * v.1).max(0.001))
        .clamp(0., 1.);
    distance(q, (a.0 + t * v.0, a.1 + t * v.1))
}
fn smooth(nodes: &[P]) -> Vec<P> {
    if nodes.len() < 3 {
        return nodes.to_vec();
    }
    let mut out = vec![nodes[0]];
    for i in 0..nodes.len() - 1 {
        let a = nodes[i.saturating_sub(1)];
        let b = nodes[i];
        let c = nodes[i + 1];
        let d = nodes[(i + 2).min(nodes.len() - 1)];
        let n = (distance(b, c) / 6.).clamp(6., 72.) as usize;
        for j in 1..=n {
            let t = j as f32 / n as f32;
            let sample = |a: f32, b: f32, c: f32, d: f32| {
                b + 0.5
                    * t
                    * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)))
            };
            out.push((sample(a.0, b.0, c.0, d.0), sample(a.1, b.1, c.1, d.1)));
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Crop,
    Box,
    Line,
    Oval,
    Arrow,
    Pen,
    Marker,
    Pixel,
    Text,
    Stamp,
    Light,
    Blur,
}
pub const TOOLS: [(Tool, &str); 11] = [
    (Tool::Crop, "选区"),
    (Tool::Box, "矩形"),
    (Tool::Line, "直线"),
    (Tool::Oval, "椭圆"),
    (Tool::Arrow, "箭头"),
    (Tool::Pen, "画笔"),
    (Tool::Marker, "荧光"),
    (Tool::Pixel, "马赛克"),
    (Tool::Text, "文字"),
    (Tool::Stamp, "水印"),
    (Tool::Light, "高亮"),
];
impl Tool {
    pub fn shortcut(keys: &str, input: &str) -> Option<Self> {
        let idx = input
            .chars()
            .find_map(|c| keys.chars().position(|k| k.eq_ignore_ascii_case(&c)))?;
        TOOLS.get(idx + 1).map(|item| item.0)
    }
    pub fn entry(self) -> bool {
        matches!(self, Self::Text | Self::Stamp)
    }
    pub fn index(self) -> usize {
        if self == Self::Blur {
            Self::Pixel as usize
        } else {
            self as usize
        }
    }
}
pub const INKS: [u32; 5] = [0xf1726b, 0xe5bb72, 0x71bea8, 0x7ca9e6, 0xf1f4f8];
#[derive(Clone)]
pub struct Mark {
    pub id: u64,
    pub released: Option<Instant>,
    style: Style,
    scale: f32,
    kind: Tool,
    start: P,
    end: P,
    points: Vec<P>,
    color: u32,
    width: f32,
    fill: bool,
    text: String,
    patch: Option<Arc<(Scene, Vec<u8>)>>,
}
fn span(a: P, b: P) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (b.0 - a.0).abs(),
        (b.1 - a.1).abs(),
    )
}
fn contains(r: Rect, p: P) -> bool {
    p.0 >= r.x && p.1 >= r.y && p.0 <= r.x + r.w && p.1 <= r.y + r.h
}
fn pixels(r: Rect) -> Area {
    let x = r.x.round() as u32;
    let y = r.y.round() as u32;
    Area {
        x,
        y,
        w: ((r.x + r.w).round() as u32).saturating_sub(x),
        h: ((r.y + r.h).round() as u32).saturating_sub(y),
    }
}
fn rect(a: Area) -> Rect {
    Rect::new(a.x as f32, a.y as f32, a.w as f32, a.h as f32)
}
fn project(r: Rect, k: f32, offset: P) -> Rect {
    Rect::new(r.x * k + offset.0, r.y * k + offset.1, r.w * k, r.h * k)
}
// Four bands avoid rasterising a path over the entire desktop for
// a one-pixel selection outline at every mouse sample.
fn border(f: &mut Frame<'_>, rect: Rect, width: f32, color: Color, clip: Rect) {
    let x = rect.x - width / 2.;
    let y = rect.y - width / 2.;
    let w = rect.w + width;
    let h = rect.h + width;
    if rect.w <= width || rect.h <= width {
        f.rect_clipped(Rect::new(x, y, w, h), 0., color, clip);
        return;
    }
    for part in [
        Rect::new(x, y, w, width),
        Rect::new(x, y + h - width, w, width),
        Rect::new(x, y + width, width, h - 2. * width),
        Rect::new(x + w - width, y + width, width, h - 2. * width),
    ] {
        f.rect_clipped(part, 0., color, clip)
    }
}
impl Mark {
    fn bounds(&self) -> Rect {
        if self.kind.entry() {
            let h = self.style.size * self.scale;
            let w = self
                .text
                .lines()
                .map(|l| {
                    l.chars()
                        .map(|c| if c.is_ascii() { 0.63 } else { 1. })
                        .sum::<f32>()
                })
                .fold(1., f32::max)
                * h;
            return Rect::new(
                self.start.0,
                self.start.1,
                w,
                h * 1.35 * self.text.lines().count().max(1) as f32,
            );
        }
        if matches!(self.kind, Tool::Pen | Tool::Marker) || self.path() {
            let mut lo = self.start;
            let mut hi = self.start;
            for &(x, y) in &self.points {
                lo = (lo.0.min(x), lo.1.min(y));
                hi = (hi.0.max(x), hi.1.max(y));
            }
            let pad = if self.mask() {
                self.width * 0.5 + 2.
            } else {
                0.
            };
            return span((lo.0 - pad, lo.1 - pad), (hi.0 + pad, hi.1 + pad));
        }
        span(self.start, self.end)
    }
    fn path(&self) -> bool {
        self.kind == Tool::Line && self.style.line != PathMode::Straight
    }
    fn mask(&self) -> bool {
        matches!(self.kind, Tool::Pixel | Tool::Blur)
            || (self.kind == Tool::Pen && self.style.mask != 0)
    }
    fn line_points(&self) -> Vec<P> {
        if self.style.line == PathMode::Curve {
            smooth(&self.points)
        } else {
            self.points.clone()
        }
    }
    pub fn alpha(&self, now: Instant) -> f32 {
        self.released.map_or(1., |when| {
            (1. - now.saturating_duration_since(when).as_secs_f32() / LIFE.as_secs_f32())
                .clamp(0., 1.)
        })
    }
    pub fn tiled(&self) -> bool {
        self.kind == Tool::Stamp && self.style.tiled
    }
    pub fn hits(&self, p: P) -> bool {
        if self.released.is_some() {
            return false;
        }
        let r = self.bounds();
        let dx = (p.0 - r.x - r.w * 0.5).abs();
        let dy = (p.1 - r.y - r.h * 0.5).abs();
        let edge = self.width / 2.;
        let gap = edge + 3. * self.scale;
        match self.kind {
            Tool::Box => {
                let d = (dx - r.w / 2.).max(dy - r.h / 2.);
                d <= edge && (self.fill || d >= -edge)
            }
            Tool::Oval | Tool::Light if self.kind == Tool::Oval || self.fill => {
                let inside = |pad: f32| {
                    let (a, b) = (r.w * 0.5 + pad, r.h * 0.5 + pad);
                    a > 0. && b > 0. && (dx / a).powi(2) + (dy / b).powi(2) <= 1.
                };
                inside(edge) && (self.fill || !inside(-edge))
            }
            Tool::Line if self.path() => self
                .line_points()
                .windows(2)
                .any(|s| segment(p, s[0], s[1]) <= gap),
            Tool::Line | Tool::Arrow => segment(p, self.start, self.end) <= gap,
            Tool::Pen | Tool::Marker => {
                let reach = if self.kind == Tool::Marker {
                    self.width * 2.5
                } else {
                    gap
                };
                distance(p, self.start) <= reach
                    || self
                        .points
                        .windows(2)
                        .any(|s| segment(p, s[0], s[1]) <= reach)
            }
            Tool::Stamp if self.style.tiled => false,
            _ => contains(r, p),
        }
    }
    fn anchors(&self) -> Vec<P> {
        match self.kind {
            Tool::Line if self.path() => self.points.clone(),
            Tool::Line | Tool::Arrow => vec![self.start, self.end],
            Tool::Box | Tool::Oval | Tool::Light | Tool::Pixel | Tool::Blur => vec![
                self.start,
                (self.end.0, self.start.1),
                self.end,
                (self.start.0, self.end.1),
            ],
            _ => vec![],
        }
    }
    fn shift(&mut self, dx: f32, dy: f32) {
        for p in std::iter::once(&mut self.start)
            .chain(std::iter::once(&mut self.end))
            .chain(self.points.iter_mut())
        {
            p.0 += dx;
            p.1 += dy
        }
    }
    fn resize(&mut self, n: usize, p: P) {
        if self.path() {
            self.points[n] = p;
            self.start = self.points[0];
            self.end = *self.points.last().unwrap()
        } else if matches!(self.kind, Tool::Line | Tool::Arrow) {
            if n == 0 { self.start = p } else { self.end = p }
        } else {
            match n {
                0 => self.start = p,
                1 => {
                    self.end.0 = p.0;
                    self.start.1 = p.1
                }
                2 => self.end = p,
                _ => {
                    self.start.0 = p.0;
                    self.end.1 = p.1
                }
            }
        }
    }
    fn refresh(&mut self, base: &Scene) {
        self.patch = None;
        if !self.mask() || base.pixels.is_empty() {
            return;
        }
        self.refresh_with(
            base.w,
            base.h,
            &mut |area| base.crop(area).ok(),
            &mut Vec::new(),
        )
    }
    fn refresh_with(
        &mut self,
        w: u32,
        h: u32,
        read: &mut impl FnMut(Area) -> Option<Scene>,
        scratch: &mut Vec<crate::scene::Pixel>,
    ) {
        self.patch = None;
        let mut area = pixels(self.bounds());
        area.w = area.w.min(w.saturating_sub(area.x));
        area.h = area.h.min(h.saturating_sub(area.y));
        if !area.valid(w, h) {
            return;
        }
        if let Some(mut img) = read(area) {
            filter::apply(
                &mut img,
                (if self.kind == Tool::Pen {
                    self.width * 0.45
                } else {
                    self.width * 4.
                })
                .max(5.) as u32,
                self.kind == Tool::Blur || self.style.mask == 2,
                scratch,
            );
            let mut px = img.rgba();
            if self.kind == Tool::Pen {
                for pixel in px.as_chunks_mut::<4>().0 {
                    pixel[3] = 0
                }
                let radius = self.width * 0.5;
                for (&a, &b) in self
                    .points
                    .iter()
                    .zip(self.points.iter().skip(1).chain(self.points.last()))
                {
                    for y in ((a.1.min(b.1) - radius) as u32).max(area.y)
                        ..((a.1.max(b.1) + radius).ceil() as u32).min(area.y + img.h)
                    {
                        for x in ((a.0.min(b.0) - radius) as u32).max(area.x)
                            ..((a.0.max(b.0) + radius).ceil() as u32).min(area.x + img.w)
                        {
                            if img.pixels[((y - area.y) * img.w + x - area.x) as usize]
                                != crate::scene::GAP
                                && segment((x as f32, y as f32), a, b) <= radius
                            {
                                px[(((y - area.y) * img.w + x - area.x) * 4 + 3) as usize] = 255;
                            }
                        }
                    }
                }
            }
            self.patch = Some(Arc::new((img, px)))
        }
    }
    fn paint(&self, f: &mut Frame<'_>, clip: Rect, k: f32, offset: P) {
        let tr = |(x, y): P| (x * k + offset.0, y * k + offset.1);
        let (x, y) = tr(self.start);
        let (u, v) = tr(self.end);
        let r = span((x, y), (u, v));
        let width = (self.width * k).max(0.6);
        let color = Color::hex(self.color);
        let line = |(a, b): P, (c, d): P| Stroke::Line(a, b, c, d);
        if self.mask() {
            let box_rect = project(self.bounds(), k, offset);
            if let Some(p) = &self.patch {
                let mut dst = box_rect;
                dst.x = dst.x.max(offset.0);
                dst.y = dst.y.max(offset.1);
                dst.w = p.0.w as f32 * k;
                dst.h = p.0.h as f32 * k;
                f.pixels_scaled(dst, p.0.w, p.0.h, &p.1, clip)
            } else if self.kind == Tool::Pen {
                let strokes: Vec<_> = self
                    .points
                    .windows(2)
                    .map(|s| line(tr(s[0]), tr(s[1])))
                    .collect();
                f.stroke(&strokes, width, Color::hex(0x283146), clip)
            } else {
                f.rect_clipped(r, 0., Color::hex(0x283146), clip)
            }
            return;
        }
        match self.kind {
            Tool::Box => {
                if self.fill {
                    f.rect_clipped(r, 0., Color::hex(self.style.inside), clip)
                }
                border(f, r, width, color, clip)
            }
            Tool::Oval => {
                let n = ((r.w + r.h) * 0.4).clamp(40., 400.) as usize;
                let path: Vec<_> = (0..=n)
                    .map(|i| {
                        let (s, c) = (std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
                        (r.x + r.w * (1. + c) * 0.5, r.y + r.h * (1. + s) * 0.5)
                    })
                    .collect();
                if self.fill {
                    f.polygon(&path, Color::hex(self.style.inside), clip)
                }
                let segments: Vec<_> = path.windows(2).map(|s| line(s[0], s[1])).collect();
                f.stroke(&segments, width, color, clip)
            }
            Tool::Line if self.path() => {
                let strokes: Vec<_> = self
                    .line_points()
                    .windows(2)
                    .map(|s| line(tr(s[0]), tr(s[1])))
                    .collect();
                f.stroke(&strokes, width, color, clip)
            }
            Tool::Line | Tool::Arrow => {
                let mut path = vec![line((x, y), (u, v))];
                if self.kind == Tool::Arrow {
                    let a = (y - v).atan2(x - u);
                    for wing in [a - 0.48, a + 0.48] {
                        let (s, c) = wing.sin_cos();
                        let len = width * 3. + 7.;
                        path.push(line((u, v), (u + len * c, v + len * s)));
                    }
                }
                f.stroke(&path, width, color, clip)
            }
            Tool::Pen | Tool::Marker => {
                let strokes: Vec<_> = self
                    .points
                    .windows(2)
                    .map(|seg| line(tr(seg[0]), tr(seg[1])))
                    .collect();
                let (size, ink) = if self.kind == Tool::Marker {
                    (width * 5., color.alpha(0.46))
                } else {
                    (width, color)
                };
                if strokes.is_empty() {
                    f.rounded(
                        Rect::new(x - size * 0.5, y - size * 0.5, size, size),
                        size * 0.5,
                        ink,
                    )
                } else {
                    f.stroke(&strokes, size, ink, clip)
                }
            }
            Tool::Text | Tool::Stamp => {
                let em = self.style.size * self.scale * k;
                let font = Font::ui(em).bold();
                let b = self.bounds();
                let draw = |f: &mut Frame<'_>, x: f32, y: f32| {
                    for (n, t) in self.text.lines().enumerate() {
                        let y = y + em * 1.35 * n as f32;
                        let w = f.measure(font, t);
                        if self.fill {
                            f.rect_clipped(
                                Rect::new(x - 3., y - 1., w + 6., em * 1.35 + 2.),
                                0.,
                                Color::hex(self.style.inside),
                                clip,
                            );
                        }
                        if let Some(edge) = self.style.outline {
                            let distance = (em / 18.).clamp(1., 5.);
                            for j in 0..8 {
                                let (s, c) = (std::f32::consts::TAU * j as f32 / 8.).sin_cos();
                                f.text(
                                    font,
                                    (x + c * distance, y + em + s * distance),
                                    t,
                                    Color::hex(edge),
                                    clip,
                                );
                            }
                        }
                        f.text(font, (x, y + em), t, color, clip);
                    }
                };
                if self.kind == Tool::Stamp {
                    f.with_opacity(self.style.opacity, |f| {
                        if self.style.tiled {
                            let sx = (b.w + 90. * self.scale) * k;
                            let sy = (b.h + 65. * self.scale) * k;
                            // Align one tile to the selection centre, even on very thin crops.
                            let visible = clip.intersect(f.bounds());
                            let x = clip.x + (clip.w - b.w * k) * 0.5;
                            let y = clip.y + (clip.h - b.h * k) * 0.5;
                            let mut ty = visible.y + (y - visible.y).rem_euclid(sy) - sy;
                            while ty < visible.y + visible.h {
                                let mut tx = visible.x + (x - visible.x).rem_euclid(sx) - sx;
                                while tx < visible.x + visible.w {
                                    draw(f, tx, ty);
                                    tx += sx
                                }
                                ty += sy;
                            }
                        } else {
                            draw(f, x, y)
                        }
                    });
                } else {
                    draw(f, x, y)
                }
            }
            _ => {}
        }
    }
}
#[derive(Clone)]
enum Gesture {
    Select(P),
    Resize(Area, Option<f32>, Option<f32>),
    Move(P, Area),
    Draw,
    Edit(P, Box<Mark>, Option<usize>, bool),
}
#[derive(Clone)]
pub struct Layer {
    pub marks: Vec<Mark>,
    pub dim: f32,
    pub revision: u64,
}
impl Layer {
    pub fn hit(&self, p: P) -> Option<u64> {
        self.marks.iter().rev().find(|m| m.hits(p)).map(|m| m.id)
    }
    pub fn dynamic(&self) -> bool {
        self.marks.iter().any(|m| m.released.is_some())
    }
    pub fn needs_mask(&self) -> bool {
        self.marks.iter().any(Mark::mask)
    }
    pub fn refresh(&mut self, base: &Scene) {
        self.refresh_regions(base.w, base.h, |a| base.crop(a).ok(), &mut Vec::new());
    }
    pub fn refresh_regions(
        &mut self,
        w: u32,
        h: u32,
        mut read: impl FnMut(Area) -> Option<Scene>,
        scratch: &mut Vec<crate::scene::Pixel>,
    ) {
        for mark in &mut self.marks {
            if mark.mask() {
                mark.refresh_with(w, h, &mut read, scratch);
            }
        }
    }
    pub fn accept_preview(&mut self, from: Self) {
        if self.revision != from.revision {
            return;
        }
        for (m, src) in self.marks.iter_mut().zip(from.marks) {
            if m.id == src.id && m.mask() && m.bounds() == src.bounds() {
                m.patch = src.patch;
            }
        }
    }
    pub fn draw(&self, f: &mut Frame<'_>, r: Rect, k: f32, origin: P, now: Instant, export: bool) {
        self.shade(f, r, k, origin, now);
        for m in &self.marks {
            if export && m.patch.is_some() {
                continue;
            }
            let alpha = m.alpha(now);
            if alpha > 0. {
                f.with_opacity(alpha, |f| m.paint(f, r, k, origin))
            }
        }
    }
}
pub struct Editor {
    pub base: Arc<Scene>,
    pub area: Option<Area>,
    pub zoom: f32,
    pub offset: P,
    pub pixel_scale: f32,
    pub tool: Tool,
    pub style: Style,
    pub layer: Layer,
    pub revision: u64,
    pub live: bool,
    pub hdr_enabled: bool,
    ink_preview: hdr::Preview,
    pub sticky: bool,
    pub shift: bool,
    pub keep: bool,
    defaults: Preferences,
    preferences_changed: bool,
    selected: Option<u64>,
    previous: Option<Style>,
    past: Vec<Vec<Mark>>,
    future: Vec<Vec<Mark>>,
    drag: Option<Gesture>,
    guide: Option<(u32, u32)>,
    pub building: bool,
    pub pending_text: Option<P>,
    pub focus_text: bool,
    last: Option<(P, Instant)>,
    next: u64,
}
impl Editor {
    pub fn new(base: Arc<Scene>, zoom: f32) -> Self {
        Self {
            base,
            area: None,
            zoom,
            offset: (0., 0.),
            pixel_scale: 1. / zoom,
            tool: Tool::Crop,
            style: Style::default(),
            layer: Layer {
                marks: Vec::new(),
                dim: 50.,
                revision: 1,
            },
            revision: 1,
            live: false,
            hdr_enabled: true,
            ink_preview: Default::default(),
            sticky: false,
            shift: false,
            keep: false,
            defaults: Preferences::default(),
            preferences_changed: false,
            selected: None,
            previous: None,
            past: vec![],
            future: vec![],
            drag: None,
            guide: None,
            building: false,
            pending_text: None,
            focus_text: false,
            last: None,
            next: 0,
        }
    }
    pub fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1)
    }
    pub fn publish(&mut self) {
        self.touch();
        self.layer.revision = self.revision;
    }
    pub fn all(&mut self) {
        self.area = Some(Area::all(self.base.w, self.base.h));
        self.drag = None;
        self.touch()
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.building
    }
    // The crosshair belongs to the display overlay, never to the image or undo stack.
    pub fn align_to(&mut self, pointer: Option<P>) {
        let selecting = self.area.is_none()
            || matches!(
                self.drag,
                Some(Gesture::Select(_) | Gesture::Move(..) | Gesture::Resize(..))
            );
        let at = pointer.filter(|_| selecting && !self.live).map(|(x, y)| {
            let snap =
                |v: f32, limit: u32| ((v / self.zoom).round() as u32).min(limit.saturating_sub(1));
            (snap(x, self.base.w), snap(y, self.base.h))
        });
        if self.guide != at {
            self.guide = at;
            self.touch();
        }
    }

    pub fn selected(&self) -> Option<usize> {
        let id = self.selected?;
        self.layer.marks.iter().position(|m| m.id == id)
    }
    pub fn reset(&mut self) {
        if let Some(style) = self.previous.take() {
            self.style = style
        }
        self.drag = None;
        self.selected = None;
        self.pending_text = None;
        self.focus_text = false;
        self.touch()
    }
    fn tile_index(&self) -> Option<usize> {
        self.layer.marks.iter().position(Mark::tiled)
    }
    fn restore_tile_state(&mut self) {
        let mut style = self.defaults.get(Tool::Stamp);
        if let Some(i) = self.tile_index() {
            style = self.layer.marks[i].style.clone()
        } else {
            style.tiled = false
        }
        if self.tool == Tool::Stamp {
            self.style = style
        }
    }
    pub fn set_tiling(&mut self, on: bool) {
        if self.tool != Tool::Stamp {
            return;
        }
        // A tile layer is a persistent document setting, independent of
        // individually placed stamps and the lifetime of live strokes.
        let mut style = self.style.clone();
        self.reset();
        style.tiled = on;
        self.style = style;
        if on && self.tile_index().is_none() && self.area.is_some() {
            self.checkpoint();
            self.next += 1;
            self.layer.marks.push(self.mark((0., 0.)));
        } else if !on && let Some(i) = self.tile_index() {
            self.checkpoint();
            self.layer.marks.remove(i);
        }
        self.remember();
        self.publish()
    }
    pub fn choose(&mut self, tool: Tool) {
        if self.pending_text.is_some() {
            self.commit_text()
        }
        self.end_path(false);
        self.reset();
        if self.tool == tool && tool == Tool::Stamp {
            if self.tile_index().is_some() {
                self.set_tiling(false);
                self.style.tiled = true;
                self.remember();
            }
            self.tool = Tool::Crop;
            self.style = Style::default();
        } else if self.tool == tool && tool == Tool::Line {
            self.style.line = match self.style.line {
                PathMode::Straight => PathMode::Polyline,
                PathMode::Polyline => PathMode::Curve,
                PathMode::Curve => PathMode::Straight,
            };
            self.remember();
        } else if self.tool.index() == Tool::Pixel.index() && tool.index() == Tool::Pixel.index() {
            self.masking(if self.tool == Tool::Blur {
                Tool::Pixel
            } else {
                Tool::Blur
            });
        } else {
            self.tool = if tool == Tool::Pixel && self.defaults.blur {
                Tool::Blur
            } else {
                tool
            };
            self.style = self.defaults.get(self.tool);
            if tool == Tool::Stamp && (self.style.tiled || self.tile_index().is_some()) {
                if let Some(i) = self.tile_index() {
                    self.style = self.layer.marks[i].style.clone()
                } else {
                    self.set_tiling(true)
                }
            }
        }
        self.touch()
    }
    fn snapshot(&self) -> Vec<Mark> {
        self.layer
            .marks
            .iter()
            .filter(|m| m.released.is_none())
            .cloned()
            .collect()
    }
    fn checkpoint(&mut self) {
        if self.past.len() >= 32 {
            self.past.remove(0);
        }
        self.past.push(self.snapshot());
        self.future.clear()
    }
    pub fn undo(&mut self, redo: bool) {
        if self.building {
            self.end_path(true);
            return;
        }
        self.reset();
        let stack = if redo {
            self.future.pop()
        } else {
            self.past.pop()
        };
        if let Some(mut saved) = stack {
            let current = self.snapshot();
            if redo {
                self.past.push(current)
            } else {
                self.future.push(current)
            }
            saved.extend(
                self.layer
                    .marks
                    .iter()
                    .filter(|m| m.released.is_some())
                    .cloned(),
            );
            let had_tile = self.tile_index().is_some();
            self.layer.marks = saved;
            if had_tile || self.tile_index().is_some() {
                self.restore_tile_state()
            }
            self.publish()
        }
    }
    pub fn clear(&mut self, stamps: bool) {
        if self.building {
            self.end_path(true)
        }
        self.reset();
        self.checkpoint();
        let had_tile = self.tile_index().is_some();
        self.layer.marks.retain(|m| stamps && m.kind != Tool::Stamp);
        if had_tile {
            self.restore_tile_state()
        }
        self.publish()
    }
    pub fn remove(&mut self, id: u64) {
        if let Some(i) = self
            .layer
            .marks
            .iter()
            .position(|m| m.id == id && m.released.is_none())
        {
            self.checkpoint();
            self.reset();
            self.layer.marks.remove(i);
            self.publish()
        }
    }
    pub fn delete(&mut self) {
        if self.building {
            let m = self.layer.marks.last_mut().unwrap();
            if m.points.len() <= 2 {
                self.end_path(true)
            } else {
                m.points.pop();
                *m.points.last_mut().unwrap() = m.end;
                self.publish()
            }
        } else if let Some(id) = self.selected {
            self.remove(id)
        }
    }
    pub fn expire(&mut self) {
        let n = self.layer.marks.len();
        let now = Instant::now();
        self.layer.marks.retain(|m| m.alpha(now) > 0.);
        if self.layer.marks.len() != n {
            self.publish()
        }
    }
    pub fn restyle(&mut self, batch: bool) {
        self.remember();
        self.apply_style(batch)
    }
    fn apply_style(&mut self, batch: bool) {
        let tile = self.tool == Tool::Stamp && self.style.tiled;
        let target = if tile {
            self.tile_index()
        } else {
            self.selected()
        };
        if let Some(i) = target
            && (!tile || self.layer.marks[i].style != self.style)
        {
            if !batch {
                self.checkpoint()
            }
            let style = self.output_style();
            let m = &mut self.layer.marks[i];
            m.style = style;
            m.color = self.style.stroke;
            m.width = self.style.width * m.scale;
            m.fill = if m.kind == Tool::Light {
                self.style.oval
            } else {
                self.style.fill
            };
            m.text = self.style.text.clone();
            m.kind = self.tool;
            if m.path() && m.points.len() < 2 {
                m.points = vec![m.start, m.end]
            }
            m.refresh(&self.base);
        }
        self.publish()
    }
    fn output_style(&self) -> Style {
        let mut style = self.style.clone();
        if !self.hdr_enabled {
            style.brightness = style.brightness.min(100);
        }
        style
    }
    fn mark(&self, p: P) -> Mark {
        let style = self.output_style();
        Mark {
            kind: self.tool,
            id: self.next,
            released: None,
            scale: self.pixel_scale,
            start: p,
            end: p,
            points: vec![p],
            color: style.stroke,
            width: style.width * self.pixel_scale,
            fill: if self.tool == Tool::Light {
                style.oval
            } else {
                style.fill
            },
            text: style.text.clone(),
            style,
            patch: None,
        }
    }
    pub fn end_path(&mut self, cancel: bool) {
        if !self.building {
            return;
        }
        self.building = false;
        self.last = None;
        let m = self.layer.marks.last_mut().unwrap();
        m.points.pop();
        if cancel || m.points.len() < 2 {
            self.layer.marks.pop();
            self.past.pop();
        } else {
            m.end = *m.points.last().unwrap();
            self.release_mark()
        }
        self.publish()
    }
    pub fn commit_text(&mut self) {
        if let Some(p) = self.pending_text.take() {
            if !self.style.text.trim().is_empty() {
                self.next += 1;
                self.checkpoint();
                self.layer.marks.push(self.mark(p));
                self.release_mark();
                self.style.text.clear();
                self.publish()
            }
        } else if self.selected().is_some() {
            self.reset()
        }
    }
    fn release_mark(&mut self) {
        if self.live && !self.sticky && !self.keep {
            self.layer.marks.last_mut().unwrap().released = Some(Instant::now());
            self.past.pop();
        }
        self.keep = false;
    }
    fn constrained(&self, start: P, mut p: P) -> P {
        if self.shift {
            let (dx, dy) = (p.0 - start.0, p.1 - start.1);
            if matches!(self.tool, Tool::Line | Tool::Arrow) {
                let step = std::f32::consts::FRAC_PI_4;
                let angle = (dy.atan2(dx) / step).round() * step;
                p = (
                    start.0 + angle.cos() * dx.hypot(dy),
                    start.1 + angle.sin() * dx.hypot(dy),
                );
            } else if matches!(
                self.tool,
                Tool::Box | Tool::Oval | Tool::Light | Tool::Pixel | Tool::Blur
            ) {
                let span = dx.abs().max(dy.abs());
                p = (start.0 + span * dx.signum(), start.1 + span * dy.signum());
            }
        }
        if let Some(area) = self.area {
            let r = rect(area);
            p.0 = p.0.clamp(r.x, r.x + r.w);
            p.1 = p.1.clamp(r.y, r.y + r.h)
        }
        p
    }
    fn begin(&mut self, p: P) {
        let grip = 6. / self.zoom;
        if let Some(i) = self.selected()
            && let Some(index) = self.layer.marks[i]
                .anchors()
                .iter()
                .position(|&a| distance(p, a) < grip)
        {
            self.drag = Some(Gesture::Edit(
                p,
                Box::new(self.layer.marks[i].clone()),
                Some(index),
                false,
            ));
            return;
        }
        if !self.live
            && let Some(area) = self.area
        {
            let r = rect(area);
            let opposite = |v: f32, lo: f32, hi: f32| {
                if (v - lo).abs() <= grip {
                    Some(hi)
                } else if (v - hi).abs() <= grip {
                    Some(lo)
                } else {
                    None
                }
            };
            let x = opposite(p.0, r.x, r.x + r.w);
            let y = opposite(p.1, r.y, r.y + r.h);
            if (x.is_some() || y.is_some())
                && contains(
                    Rect::new(r.x - grip, r.y - grip, r.w + 2. * grip, r.h + 2. * grip),
                    p,
                )
            {
                self.reset();
                self.drag = Some(Gesture::Resize(area, x, y));
                return;
            }
        }
        let Some(area) = self.area.filter(|a| contains(rect(*a), p)) else {
            self.reset();
            self.drag = Some(Gesture::Select(p));
            return;
        };
        if self.tool == Tool::Stamp && self.style.tiled {
            return;
        }
        if self.tool == Tool::Crop && self.live {
            return;
        }
        let hit = self.layer.marks.iter().rposition(|m| {
            (self.tool == Tool::Crop || self.tool.index() == m.kind.index()) && m.hits(p)
        });
        if let Some(i) = hit {
            let mark = self.layer.marks[i].clone();
            if self.selected != Some(mark.id) {
                self.reset();
                if self.tool != mark.kind {
                    // Selecting an existing single stamp must not activate tiling.
                    self.tool = mark.kind;
                    self.style = self.defaults.get(mark.kind);
                }
                self.previous = Some(self.style.clone());
                self.style = mark.style.clone();
                self.selected = Some(mark.id);
            }
            self.drag = Some(Gesture::Edit(p, Box::new(mark), None, false));
            self.touch();
            return;
        }
        self.reset();
        if self.tool == Tool::Crop {
            self.drag = Some(Gesture::Move(p, area));
            return;
        }
        if self.tool.entry() && self.style.text.trim().is_empty() {
            self.focus_text = true;
            self.pending_text = Some(p);
            self.touch();
            return;
        }
        self.next += 1;
        self.checkpoint();
        let mut m = self.mark(p);
        if m.path() {
            self.building = true;
            m.points.push(p);
            self.last = Some((p, Instant::now()))
        } else {
            self.drag = Some(Gesture::Draw)
        }
        self.layer.marks.push(m);
        self.publish()
    }
    pub fn image_rect(&self) -> Rect {
        project(
            rect(Area::all(self.base.w, self.base.h)),
            self.zoom,
            self.offset,
        )
    }
    pub fn source_point(&self, p: P) -> P {
        (
            ((p.0 - self.offset.0) / self.zoom).clamp(0., self.base.w as f32),
            ((p.1 - self.offset.1) / self.zoom).clamp(0., self.base.h as f32),
        )
    }
    pub fn pointer(&mut self, p: P, press: bool, release: bool) {
        let p = self.source_point(p);
        if !self.live && self.area.is_none() && press {
            self.tool = Tool::Crop
        }
        if self.building {
            if press
                && self.last.is_some_and(|(q, when)| {
                    when.elapsed() < Duration::from_millis(360) && distance(p, q) < 6. / self.zoom
                })
            {
                self.end_path(false);
                return;
            }
            let m = self.layer.marks.last().unwrap();
            let q = self.constrained(m.points[m.points.len() - 2], p);
            let m = self.layer.marks.last_mut().unwrap();
            m.end = q;
            *m.points.last_mut().unwrap() = q;
            if press {
                m.points.push(q);
                self.last = Some((q, Instant::now()))
            }
            self.publish();
            return;
        }
        if press {
            self.begin(p)
        }
        if release
            && self.tool == Tool::Text
            && matches!(self.drag, Some(Gesture::Edit(_, _, _, false)))
            && self.last.is_some_and(|(q, t)| {
                distance(q, p) < 5. / self.zoom && t.elapsed() < Duration::from_millis(390)
            })
        {
            self.focus_text = true;
        }
        if release && self.tool == Tool::Text {
            self.last = Some((p, Instant::now()))
        }
        let Some(g) = self.drag.take() else { return };
        let mut g = g;
        match &mut g {
            Gesture::Select(origin) => self.area = Some(pixels(span(*origin, p))),
            Gesture::Resize(area, x, y) => {
                let r = rect(*area);
                self.area = Some(pixels(span(
                    (x.unwrap_or(r.x), y.unwrap_or(r.y)),
                    (
                        if x.is_some() { p.0 } else { r.x + r.w },
                        if y.is_some() { p.1 } else { r.y + r.h },
                    ),
                )));
            }
            Gesture::Move(old, a) => {
                self.area = Some(Area {
                    x: (a.x as f32 + p.0 - old.0)
                        .round()
                        .clamp(0., (self.base.w - a.w) as f32) as u32,
                    y: (a.y as f32 + p.1 - old.1)
                        .round()
                        .clamp(0., (self.base.h - a.h) as f32) as u32,
                    ..*a
                })
            }
            Gesture::Edit(old, before, node, changed) => {
                if distance(p, *old) > 1. / self.zoom || *changed {
                    if !*changed {
                        self.checkpoint();
                        *changed = true
                    }
                    let mut edit = (**before).clone();
                    if let Some(n) = *node {
                        edit.resize(n, p)
                    } else {
                        let b = before.bounds();
                        edit.shift(
                            (p.0 - old.0).clamp(-b.x, (self.base.w as f32 - b.x - b.w).max(-b.x)),
                            (p.1 - old.1).clamp(-b.y, (self.base.h as f32 - b.y - b.h).max(-b.y)),
                        )
                    }
                    if edit.mask() {
                        edit.patch = None;
                        if release {
                            edit.refresh(&self.base)
                        }
                    }
                    // Fading strokes earlier in the list can expire during a drag.
                    if let Some(mark) = self.layer.marks.iter_mut().find(|m| m.id == before.id) {
                        *mark = edit
                    } else {
                        return;
                    }
                }
            }
            Gesture::Draw => {
                let target = self.constrained(self.layer.marks.last().unwrap().start, p);
                let m = self.layer.marks.last_mut().unwrap();
                m.end = target;
                if matches!(m.kind, Tool::Pen | Tool::Marker) && m.points.last() != Some(&target) {
                    m.points.push(target)
                }
                if release {
                    if m.mask() || matches!(m.kind, Tool::Light | Tool::Box | Tool::Oval) {
                        if m.bounds().w < 1. || m.bounds().h < 1. {
                            self.layer.marks.pop();
                            self.past.pop();
                            self.publish();
                            return;
                        }
                        m.refresh(&self.base)
                    }
                    self.release_mark()
                }
            }
        }
        if release {
            self.area = self.area.filter(|r| r.valid(self.base.w, self.base.h))
        } else {
            self.drag = Some(g)
        }
        self.publish()
    }
    pub fn handles(&self, f: &mut Frame<'_>, clip: Rect) {
        if let Some(p) = self.pending_text
            && (!self.native_ink() || self.style.text.is_empty())
        {
            let k = self.zoom;
            if self.style.text.is_empty() {
                f.rect(
                    Rect::new(
                        p.0 * k + self.offset.0,
                        p.1 * k + self.offset.1,
                        2.,
                        self.style.size * self.pixel_scale * k,
                    ),
                    Color::hex(self.style.stroke),
                )
            } else {
                self.mark(p).paint(f, clip, k, self.offset)
            }
        }
        if let Some(i) = self.selected() {
            for p in self.layer.marks[i].anchors() {
                let (x, y) = (
                    p.0 * self.zoom + self.offset.0,
                    p.1 * self.zoom + self.offset.1,
                );
                border(
                    f,
                    Rect::new(x - 4., y - 4., 8., 8.),
                    2.,
                    Color::hex(0x245a95),
                    clip,
                );
                f.rect(Rect::new(x - 3., y - 3., 6., 6.), Color::hex(0xe1efff))
            }
        }
    }
}
impl Layer {
    fn shade(&self, f: &mut Frame<'_>, clip: Rect, k: f32, origin: P, now: Instant) {
        let lights: Vec<_> = self
            .marks
            .iter()
            .filter(|m| m.kind == Tool::Light && m.alpha(now) > 0.)
            .map(|m| (project(m.bounds(), k, origin), m.fill))
            .collect();
        if lights.is_empty() {
            return;
        }
        let alpha = self
            .marks
            .iter()
            .filter(|m| m.kind == Tool::Light)
            .map(|m| m.alpha(now))
            .fold(0., f32::max);
        // Split the background into disjoint horizontal bands. Overlapping
        // openings remain unchanged, even when oval and rectangular marks mix.
        let mut ys = vec![clip.y, clip.y + clip.h];
        for &(r, oval) in &lights {
            let a = r.y.clamp(clip.y, clip.y + clip.h);
            let b = (r.y + r.h).clamp(clip.y, clip.y + clip.h);
            ys.extend([a, b]);
            if oval {
                for row in (a.ceil() as i32)..(b.ceil() as i32) {
                    ys.push(row as f32)
                }
            }
        }
        ys.sort_by(f32::total_cmp);
        ys.dedup();
        let mut intervals = Vec::<(f32, f32)>::with_capacity(lights.len());
        for pair in ys.windows(2) {
            let (y, end) = (pair[0], pair[1]);
            intervals.clear();
            for &(r, oval) in &lights {
                if r.y > y || r.y + r.h < end || r.h <= 0. {
                    continue;
                }
                let half = if oval {
                    let q = (y + end - 2. * r.y) / r.h - 1.;
                    (1. - q * q).max(0.).sqrt() * r.w / 2.
                } else {
                    r.w / 2.
                };
                let mid = r.x + r.w / 2.;
                intervals.push((mid - half, mid + half));
            }
            intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut x = clip.x;
            for &(l, r) in intervals
                .iter()
                .chain(std::iter::once(&(clip.x + clip.w, clip.x + clip.w)))
            {
                let stop = l.min(clip.x + clip.w);
                if x < stop {
                    f.rect(
                        Rect::new(x, y, stop - x, end - y),
                        Color::hex(0).alpha(alpha * self.dim / 100.),
                    )
                }
                x = x.max(r)
            }
        }
    }
}
impl Editor {
    fn draw_guides(&self, f: &mut Frame<'_>) {
        let Some((x, y)) = self.guide else {
            return;
        };
        let step = (7. * self.pixel_scale).round().max(2.) as u32;
        let dash = (4. * self.pixel_scale).round().max(1.) as u32;
        let light = Color::hex(0xffffff).alpha(0.84);
        let dark = Color::hex(0).alpha(0.75);
        let px = self.zoom;
        // A one-pixel stroke samples the frozen image for contrast on both SDR and HDR.
        for horizontal in [true, false] {
            let (origin, len) = if horizontal {
                (x, self.base.w)
            } else {
                (y, self.base.h)
            };
            let first = (origin % step) as i32 - step as i32;
            for start in (first..len as i32).step_by(step as usize) {
                let from = start.max(0) as u32;
                let end = (start + dash as i32).clamp(0, len as i32) as u32;
                if end <= from {
                    continue;
                }
                let mid = (from + end) / 2;
                let (col, row) = if horizontal { (mid, y) } else { (x, mid) };
                let color = match self
                    .base
                    .pixels
                    .get(row as usize * self.base.w as usize + col as usize)
                {
                    Some([r, g, b]) if 0.213 * r + 0.715 * g + 0.072 * b > 0.25 => dark,
                    None if start.div_euclid(step as i32) % 2 == 0 => dark,
                    _ => light,
                };
                let along = from as f32 * px;
                let size = (end - from) as f32 * px;
                let rect = if horizontal {
                    Rect::new(along, y as f32 * px, size, px)
                } else {
                    Rect::new(x as f32 * px, along, px, size)
                };
                f.rect(rect, color);
            }
        }
    }
    pub fn preview(&self, f: &mut Frame<'_>, bounds: Rect) {
        let Some(a) = self.area else {
            self.draw_guides(f);
            return;
        };
        let r = project(rect(a), self.zoom, self.offset);
        let black = Color::hex(0).alpha(0.44);
        for outside in [
            Rect::new(0., 0., bounds.w, r.y),
            Rect::new(0., r.y + r.h, bounds.w, bounds.h - r.y - r.h),
            Rect::new(0., r.y, r.x, r.h),
            Rect::new(r.x + r.w, r.y, bounds.w - r.x - r.w, r.h),
        ] {
            if outside.w > 0. && outside.h > 0. {
                f.rect(outside, black)
            }
        }
        if !self.native_ink() {
            self.layer
                .draw(f, r, self.zoom, self.offset, Instant::now(), false);
        }
        self.draw_guides(f);
        self.handles(f, r);
        let ink = Color::hex(crate::chrome::ACTIVE);
        border(f, r, 1.5, ink, bounds);
        for x in [r.x, r.x + r.w] {
            for y in [r.y, r.y + r.h] {
                f.rect(
                    Rect::new(x - 4.5, y - 4.5, 9., 9.),
                    Color::hex(crate::chrome::INK),
                );
                f.rect(Rect::new(x - 3.5, y - 3.5, 7., 7.), ink)
            }
        }
        for (x, y, dx, dy) in [
            (r.x + r.w / 2., r.y, 12., 4.),
            (r.x + r.w / 2., r.y + r.h, 12., 4.),
            (r.x, r.y + r.h / 2., 4., 12.),
            (r.x + r.w, r.y + r.h / 2., 4., 12.),
        ] {
            if r.w > 44. && r.h > 44. {
                f.rect(Rect::new(x - dx / 2., y - dy / 2., dx, dy), ink)
            }
        }
        if self.offset != (0., 0.) {
            return;
        }
        let label = format!("{} × {} px", a.w, a.h);
        let y = if r.y > 34. { r.y - 32. } else { r.y + 8. };
        let x = r.x.max(5.).min((bounds.w - 136.).max(5.));
        let width = f.measure(Font::mono(12.), &label) + 24.;
        f.rounded(
            Rect::new(x, y, width, 25.),
            5.,
            Color::hex(crate::shell::SIDE),
        );
        f.rounded(Rect::new(x + 4., y + 7., 2., 11.), 1., ink);
        f.text(
            Font::mono(12.),
            (x + 12., y + 17.),
            &label,
            Color::hex(0xe5f0f8),
            bounds,
        );
    }
    pub fn finish_shared(self) -> Result<Arc<Scene>, String> {
        if self.area == Some(Area::all(self.base.w, self.base.h))
            && self.layer.marks.is_empty()
            && self.pending_text.is_none()
            && !self.building
        {
            return Ok(self.base);
        }
        self.finish().map(Arc::new)
    }
    pub fn finish(mut self) -> Result<Scene, String> {
        if self.pending_text.is_some() {
            self.commit_text()
        }
        if self.building {
            self.end_path(false)
        }
        let a = self.area.ok_or("请先选择区域")?;
        let mut out = self.base.crop(a)?;
        if self.layer.marks.is_empty() {
            return Ok(out);
        }
        if self.layer.has_adjusted_ink() {
            let clip = Rect::new(0., 0., a.w as f32, a.h as f32);
            let plane = self.layer.raster(
                clip,
                clip,
                1.,
                (-(a.x as f32), -(a.y as f32)),
                Instant::now(),
                None,
            )?;
            plane.apply(&mut out);
            return Ok(out);
        }
        for m in &self.layer.marks {
            if let Some(patch) = &m.patch {
                let b = pixels(m.bounds());
                for y in b.y.max(a.y)..(b.y + patch.0.h).min(a.y + a.h) {
                    for x in b.x.max(a.x)..(b.x + patch.0.w).min(a.x + a.w) {
                        if patch.1[(((y - b.y) * patch.0.w + x - b.x) * 4 + 3) as usize] == 0 {
                            continue;
                        }
                        out.pixels[((y - a.y) * a.w + x - a.x) as usize] =
                            patch.0.pixels[((y - b.y) * patch.0.w + x - b.x) as usize];
                    }
                }
            }
        }
        let mut paint =
            Renderer::offscreen(1., 1., 1., Color::hex(0)).map_err(|e| e.to_string())?;
        let layer = paint.draw_transparent(a.w as f32, a.h as f32, |f| {
            let clip = f.bounds();
            let start = (-(a.x as f32), -(a.y as f32));
            self.layer.draw(f, clip, 1., start, Instant::now(), true);
        });
        for (p, v) in out.pixels.iter_mut().zip(layer.pixels) {
            let a = (v >> 24) as f32 / 255.;
            if a == 0. {
                continue;
            }
            if *p == crate::scene::GAP {
                *p = [1.; 3]
            }
            for (ch, s) in p.iter_mut().zip([16, 8, 0]) {
                let b = (((v >> s) & 255) as f32 / a).round() as u8;
                *ch = *ch * (1. - a) + linear(b) * a;
            }
        }
        Ok(out)
    }
}
mod filter;

impl Editor {
    pub fn brightness_limit(&self) -> u16 {
        if self.hdr_enabled { 400 } else { 100 }
    }
    pub fn adjust_brightness(&mut self, steps: i32) {
        let max = self.brightness_limit();
        let old = self.style.brightness.min(max);
        self.style.brightness = (i32::from(old) + 5 * steps).clamp(10, i32::from(max)) as u16;
    }
    pub fn fraction(&self) -> f32 {
        if self.tool == Tool::Light {
            self.layer.dim / 100.
        } else if self.tool.entry() {
            (self.style.size - 10.) / 78.
        } else {
            (self.style.width - 1.) / self.span()
        }
    }
    fn span(&self) -> f32 {
        if self.tool == Tool::Pen && self.style.mask > 0 {
            63.
        } else {
            23.
        }
    }
    pub fn set_fraction(&mut self, p: f32) {
        let t = p.clamp(0., 1.);
        if self.tool == Tool::Light {
            self.layer.dim = (t * 100.).round()
        } else if self.tool.entry() {
            self.style.size = 10. + (t * 78.).round()
        } else {
            self.style.width = 1. + (t * self.span()).round()
        }
    }
    pub fn adjust(&mut self, step: f32) {
        let k = if self.tool == Tool::Light {
            0.05
        } else if self.tool.entry() {
            1. / 78.
        } else {
            1. / self.span()
        };
        self.set_fraction(self.fraction() + step * k)
    }
    pub fn remove_at(&mut self, p: P) {
        if let Some(id) = self.layer.hit(self.source_point(p)) {
            self.remove(id)
        }
    }
    pub fn delete_selection_key(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        if self.selected.is_none()
            || self.pending_text.is_some()
            || self.focus_text
            || self.building
        {
            return false;
        }
        if ui.take_key(cpui::Key::Backspace) || ui.take_key(cpui::Key::Delete) {
            self.delete();
            return true;
        }
        false
    }

    pub fn commands(&mut self, ui: &mut cpui::Ui<'_>, keys: &str) -> bool {
        use cpui::Key;
        let (modifier, shift) = crate::platform::mods();
        self.shift = shift || ui.input().shift;
        if ui.input().pressed && !self.building {
            self.keep = modifier
        }
        if self.dragging() {
            self.keep |= modifier
        }
        if self.building {
            if ui.take_key(Key::Escape) || ui.input().secondary {
                self.end_path(true);
                return true;
            }
            if ui.take_key(Key::Enter) {
                self.end_path(false);
                return true;
            }
            if ui.take_key(Key::Backspace) {
                self.delete();
                return true;
            }
            return false;
        }
        if ui.take_key(Key::Escape) {
            if self.selected().is_some() || self.pending_text.is_some() {
                self.reset()
            } else if self.live {
                self.choose(Tool::Crop)
            } else {
                return false;
            }
            return true;
        }
        if self.delete_selection_key(ui) {
            return true;
        }
        if self.live && self.pending_text.is_none() {
            if let Some(tool) = Tool::shortcut(keys, &ui.input().text) {
                self.choose(tool);
                return true;
            }
            if ui.take_key(Key::Undo) {
                self.undo(false)
            }
            if ui.take_key(Key::Redo) {
                self.undo(true)
            }
        }
        false
    }
}

#[cfg(test)]
mod checks {
    use super::*;
    fn page() -> Editor {
        let mut ed = Editor::new(Arc::new(Scene::chart()), 1.);
        ed.all();
        ed
    }
    fn gesture(ed: &mut Editor, start: P, end: P) {
        ed.pointer(start, true, false);
        ed.pointer(end, false, true);
    }
    #[test]
    fn corners_edges_and_fractional_display_scale() {
        let mut ed = Editor::new(Arc::new(Scene::chart()), 1. / 1.5);
        gesture(&mut ed, (200., 140.), (20., 20.));
        assert_eq!(
            ed.area,
            Some(Area {
                x: 30,
                y: 30,
                w: 270,
                h: 180
            })
        );
        gesture(&mut ed, (200., 80.), (250., 115.));
        assert_eq!(
            ed.area,
            Some(Area {
                x: 30,
                y: 30,
                w: 345,
                h: 180
            })
        );
        gesture(&mut ed, (20., 20.), (-11., -3.));
        assert_eq!(ed.area, Some(Area::all(375, 210)));
    }
    #[test]
    fn guides_are_pixel_aligned_and_only_mark_the_preview() {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut ed = Editor::new(Arc::new(Scene::chart()), 1. / scale);
            let at = (240. / scale, 120. / scale);
            ed.align_to(Some(at));
            let revision = ed.revision;
            ed.align_to(Some(at));
            assert_eq!(ed.revision, revision);
            let mut renderer = Renderer::offscreen(1., 1., scale, Color::hex(0)).unwrap();
            let pass = renderer
                .draw_transparent(640. / scale, 320. / scale, |f| ed.preview(f, f.bounds()));
            let px = |x: usize, y: usize| pass.pixels[y * 640 + x];
            let left = (0..16).find(|&x| px(x, 120) != 0).unwrap();
            let right = (624..640).find(|&x| px(x, 120) != 0).unwrap();
            assert!(px(left, 120) & 0xff > 0);
            assert_eq!(px(right, 120) & 0xff, 0);
            assert!((0..16).any(|y| px(240, y) != 0));
            assert!((304..320).any(|y| px(240, y) != 0));
            assert!((0..640).any(|x| px(x, 120) == 0));
            assert!(
                pass.pixels
                    .iter()
                    .enumerate()
                    .all(|(i, v)| *v == 0 || i % 640 == 240 || i / 640 == 120)
            );
            ed.align_to(Some((at.0 + 1., at.1)));
            assert_ne!(ed.revision, revision);
            ed.pointer(at, true, false);
            ed.pointer((400. / scale, 260. / scale), false, false);
            ed.align_to(Some((400. / scale, 260. / scale)));
            assert_eq!(ed.guide, Some((400, 260)));
            ed.pointer((400. / scale, 260. / scale), false, true);
            ed.align_to(Some(at));
            assert!(ed.guide.is_none());
            ed.pointer(at, true, false);
            ed.align_to(Some((210. / scale, 105. / scale)));
            assert_eq!(ed.guide, Some((210, 105)));
            let crop = ed.base.crop(ed.area.unwrap()).unwrap();
            assert_eq!(ed.finish().unwrap().pixels, crop.pixels);
        }
    }

    struct Keys(Editor);
    impl cpui::App for Keys {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            self.0.commands(ui, "1234567890");
        }
    }
    fn press_key(ed: Editor, key: cpui::Key) -> Editor {
        let mut app = Keys(ed);
        let mut ctx = cpui::Context::new(crate::studio::theme());
        let mut off = cpui::Offscreen::new(140., 48., 1.).unwrap();
        ctx.frame(&mut off, &mut app);
        ctx.input.push_key(key);
        ctx.frame(&mut off, &mut app);
        app.0
    }

    #[test]
    fn backspace_removes_only_the_selected_mark_and_can_be_undone() {
        for live in [false, true] {
            let mut e = page();
            e.live = live;
            e.sticky = true;
            e.choose(Tool::Box);
            gesture(&mut e, (32., 44.), (175., 160.));
            gesture(&mut e, (210., 46.), (340., 180.));
            let other = e.layer.marks[1].id;
            gesture(&mut e, (92., 44.), (92., 44.));
            assert_eq!(e.selected(), Some(0));
            e = press_key(e, cpui::Key::Backspace);
            assert!(e.selected().is_none());
            assert_eq!(e.layer.marks.len(), 1);
            assert_eq!(e.layer.marks[0].id, other);
            e = press_key(e, cpui::Key::Backspace);
            assert_eq!(e.layer.marks.len(), 1);
            e.undo(false);
            assert_eq!(e.layer.marks.len(), 2);
        }
    }
    #[test]
    fn backspace_respects_text_editing_and_incomplete_paths() {
        let mut e = page();
        e.choose(Tool::Text);
        gesture(&mut e, (40., 55.), (40., 55.));
        e.style.text = "Hello".into();
        e.commit_text();
        e.last = None;
        gesture(&mut e, (45., 60.), (45., 60.));
        assert!(e.selected().is_some());
        e.focus_text = true;
        e = press_key(e, cpui::Key::Backspace);
        assert_eq!(e.layer.marks.len(), 1);
        e.focus_text = false;
        e = press_key(e, cpui::Key::Backspace);
        assert!(e.layer.marks.is_empty());
        e.choose(Tool::Line);
        e.style.line = PathMode::Polyline;
        for p in [(10., 10.), (70., 75.), (169., 22.)] {
            gesture(&mut e, p, p)
        }
        e = press_key(e, cpui::Key::Backspace);
        assert!(e.building);
        e.end_path(false);
        assert_eq!(e.layer.marks[0].points.len(), 2);
    }

    #[test]
    fn nested_outlines_and_history() {
        for kind in [Tool::Box, Tool::Oval] {
            let mut ed = page();
            ed.tool = kind;
            gesture(&mut ed, (50., 30.), (540., 240.));
            gesture(&mut ed, (194., 112.), (350., 192.));
            assert_eq!(ed.layer.marks.len(), 2);
            assert!(!ed.layer.marks[0].hits((220., 120.)));
            assert!(ed.layer.marks[1].hits((272., 112.)));
            ed.undo(false);
            assert_eq!(ed.layer.marks.len(), 1);
            ed.undo(true);
            assert_eq!(ed.layer.marks.len(), 2);
            let img = ed.finish().unwrap();
            assert!(img.headroom() > 2.95);
        }
    }
    #[test]
    fn light_keeps_hdr_in_both_openings() {
        let mut ed = page();
        ed.tool = Tool::Light;
        ed.layer.dim = 100.;
        gesture(&mut ed, (180., 60.), (380., 230.));
        ed.style.oval = true;
        gesture(&mut ed, (530., 40.), (631., 280.));
        let pick = |x: usize| 160 * 640 + x;
        let img = ed.finish().unwrap();
        assert_eq!(img.pixels[pick(615)], [3.; 3]);
        assert!(img.pixels[pick(210)][0] > 0.);
        assert_eq!(img.pixels[pick(500)], [0.; 3]);
        assert_eq!(img.pixels[41 * 640 + 531], [0.; 3]);
    }
    #[test]
    fn masking_preserves_unedited_highlights() {
        for kind in [Tool::Blur, Tool::Pixel] {
            let mut ed = page();
            ed.tool = kind;
            gesture(&mut ed, (100., 100.), (400., 260.));
            let source = ed.base.clone();
            let out = ed.finish().unwrap();
            assert_ne!(out.pixels, source.pixels);
            assert_eq!(out.pixels[610], source.pixels[610]);
        }
    }
    #[test]
    fn fade_during_drag_targets_the_surviving_mark() {
        let mut e = page();
        e.live = true;
        e.choose(Tool::Box);
        gesture(&mut e, (30., 30.), (180., 150.));
        assert!(e.layer.hit((30., 70.)).is_none());
        e.sticky = true;
        gesture(&mut e, (240., 30.), (400., 150.));
        let id = e.layer.hit((240., 70.)).unwrap();
        e.pointer((240., 70.), true, false);
        e.layer.marks[0].released = Some(Instant::now() - Duration::from_secs(2));
        e.expire();
        e.pointer((260., 80.), false, true);
        assert_eq!(e.layer.hit((260., 80.)), Some(id));
        e.undo(false);
        assert_eq!(e.layer.marks.len(), 1);
        assert_eq!(e.layer.hit((240., 70.)), Some(id));
        e.undo(false);
        assert!(e.layer.marks.is_empty());
        e.undo(true);
        assert_eq!(e.layer.marks.len(), 1);
    }
    #[test]
    fn paths_and_vertex_edits() {
        for kind in [PathMode::Polyline, PathMode::Curve] {
            let mut e = page();
            e.choose(Tool::Line);
            e.style.line = kind;
            for p in [(25., 31.), (94., 141.), (113., 74.), (290., 54.)] {
                gesture(&mut e, p, p)
            }
            e.delete();
            e.end_path(false);
            assert_eq!(e.layer.marks[0].points.len(), 3);
            gesture(&mut e, (94., 141.), (94., 141.));
            assert!(e.selected().is_some());
            gesture(&mut e, (94., 141.), (117., 159.));
            assert_eq!(e.layer.marks[0].points[1], (117., 159.));
            e.undo(false);
            assert_eq!(e.layer.marks[0].points[1], (94., 141.));
            gesture(&mut e, (310., 130.), (310., 130.));
            e.end_path(true);
            assert_eq!(e.layer.marks.len(), 1);
        }
    }
    #[test]
    fn editing_does_not_change_defaults_or_remove_other_tools() {
        let mut e = page();
        e.choose(Tool::Box);
        e.style.fill = true;
        e.style.inside = 0x25bb47;
        gesture(&mut e, (22., 22.), (220., 130.));
        e.style.fill = false;
        gesture(&mut e, (72., 55.), (72., 55.));
        assert!(e.style.fill);
        e.style.width = 13.;
        e.restyle(false);
        gesture(&mut e, (310., 130.), (440., 250.));
        assert!(!e.layer.marks[1].fill);
        assert_ne!(e.layer.marks[1].width, 13.);
        e.choose(Tool::Text);
        e.style.text = "瞬影\nXYZ".into();
        e.style.fill = true;
        e.style.outline = Some(0x101010);
        gesture(&mut e, (100., 155.), (100., 155.));
        e.choose(Tool::Stamp);
        gesture(&mut e, (40., 45.), (40., 45.));
        e.choose(Tool::Stamp);
        assert_eq!(e.layer.marks.len(), 3);
        e.undo(false);
        assert_eq!(e.layer.marks.len(), 4);
        e.undo(true);
        assert_eq!(e.layer.marks.len(), 3);
        let picture = e.finish().unwrap();
        assert!(picture.pixels[65 * 640 + 60][1] > 0.42);
    }
    #[test]
    fn tiled_watermark_is_immediate_unique_and_not_a_click_target() {
        for live in [false, true] {
            let mut ed = page();
            ed.live = live;
            ed.choose(Tool::Stamp);
            assert_eq!(ed.tile_index(), Some(0));
            gesture(&mut ed, (200., 90.), (280., 110.));
            assert_eq!(ed.layer.marks.len(), 1);
            assert!(!ed.layer.dynamic());
            assert!(ed.layer.hit((320., 160.)).is_none());
            ed.style.text = "Test 04".into();
            ed.style.opacity = 0.8;
            ed.restyle(false);
            assert_eq!(ed.layer.marks[0].text, "Test 04");
            ed.choose(Tool::Pen);
            ed.choose(Tool::Stamp);
            assert_eq!(ed.layer.marks.len(), 1);
            assert_eq!(ed.style.opacity, 0.8);
            ed.set_tiling(false);
            assert!(ed.layer.marks.is_empty());
            ed.undo(false);
            assert!(ed.style.tiled);
            ed.undo(true);
            assert!(!ed.style.tiled);
        }
    }
    #[test]
    fn separate_stamps_survive_toggling_and_undo() {
        let mut ed = page();
        ed.choose(Tool::Stamp);
        ed.set_tiling(false);
        for point in [(55., 48.), (374., 110.)] {
            gesture(&mut ed, point, point)
        }
        assert_eq!(ed.layer.marks.len(), 2);
        let ids: Vec<_> = ed.layer.marks.iter().map(|m| m.id).collect();
        ed.set_tiling(true);
        ed.set_tiling(true);
        assert_eq!(ed.layer.marks.len(), 3);
        ed.set_tiling(false);
        assert_eq!(ids, ed.layer.marks.iter().map(|m| m.id).collect::<Vec<_>>());
        ed.clear(true);
        assert!(ed.layer.marks.is_empty());
        ed.undo(false);
        assert_eq!(ed.layer.marks.len(), 2);
        ed.choose(Tool::Stamp);
        assert_eq!(ed.layer.marks.len(), 2);
    }
    #[test]
    fn watermark_without_click_is_in_the_saved_crop() {
        let mut doc = page();
        doc.area = Some(Area {
            x: 67,
            y: 30,
            w: 94,
            h: 212,
        });
        let original = doc.base.crop(doc.area.unwrap()).unwrap();
        doc.choose(Tool::Stamp);
        let img = doc.finish().unwrap();
        assert_eq!((img.w, img.h), (94, 212));
        assert!(img.pixels.iter().zip(original.pixels).any(|(a, b)| *a != b));
    }
    #[test]
    fn saving_while_input_active_keeps_visible_text() {
        let mut e = page();
        e.choose(Tool::Text);
        gesture(&mut e, (55., 44.), (55., 44.));
        e.style.text = "Type 9".into();
        let before = e.base.clone();
        let after = e.finish().unwrap();
        assert_ne!(before.pixels, after.pixels);
    }
    #[test]
    fn text_anchor_and_multiline() {
        let mut e = page();
        e.choose(Tool::Text);
        gesture(&mut e, (40., 55.), (40., 55.));
        assert_eq!(e.pending_text, Some((40., 55.)));
        e.style.text = "你好\nHDR".into();
        e.commit_text();
        assert_eq!(e.layer.marks.len(), 1);
        assert_eq!(e.layer.marks[0].text, "你好\nHDR");
        assert!(e.style.text.is_empty());
        assert!(e.layer.hit((44., 84.)).is_some());
        e.undo(false);
        assert!(e.layer.marks.is_empty())
    }
    #[test]
    fn redraw_benchmark() {
        if std::env::var_os("SHUNYING_PERF").is_none() {
            return;
        }
        let (w, h, scale) = if cfg!(windows) {
            (3840_u32, 2160_u32, 1.5)
        } else {
            (4148, 2680, 2.)
        };
        let base = Arc::new(Scene {
            w,
            h,
            pixels: vec![[0.5; 3]; w as usize * h as usize],
        });
        let mut renderer =
            Renderer::offscreen(w as f32 / scale, h as f32 / scale, scale, Color::hex(0)).unwrap();
        renderer.set_transparent(true);
        for tool in [Tool::Crop, Tool::Box, Tool::Pen] {
            let mut ed = Editor::new(base.clone(), 1. / scale);
            if tool != Tool::Crop {
                ed.all()
            }
            ed.tool = tool;
            ed.pointer((120., 80.), true, false);
            let mut us = vec![];
            for k in 0..76 {
                let t = std::time::Instant::now();
                ed.pointer(
                    (320. + k as f32 * 12., 330. + (k as f32 * 0.18).sin() * 95.),
                    false,
                    false,
                );
                renderer.invalidate();
                renderer.draw(|f| ed.preview(f, f.bounds()));
                if k >= 12 {
                    us.push(t.elapsed().as_micros());
                }
            }
            us.sort_unstable();
            println!("{w}x{h} {tool:?} paint p50={}us p95={}us", us[32], us[60]);
        }
    }
}

#[test]
fn selection_mask_is_neutral_and_only_outside() {
    let mut ed = Editor::new(Arc::new(Scene::chart()), 1.);
    let a = Area {
        x: 100,
        y: 100,
        w: 440,
        h: 120,
    };
    ed.area = Some(a);
    let mut renderer = Renderer::offscreen(1., 1., 1., Color::hex(0)).unwrap();
    let layer = renderer.draw_transparent(640., 320., |f| ed.preview(f, f.bounds()));
    for (x, y) in [(33, 160), (599, 160), (320, 22), (320, 290)] {
        let color = layer.pixels[y * 640 + x];
        assert_eq!(color & 0xffffff, 0);
        assert!((111..=113).contains(&(color >> 24)));
    }
    assert_eq!(layer.pixels[160 * 640 + 320], 0);
    let original = ed.base.crop(a).unwrap();
    assert_eq!(ed.finish().unwrap().pixels, original.pixels);
}

#[test]
fn unedited_full_frame_is_shared() {
    let pixels = std::sync::Arc::new(Scene::chart());
    let mut ed = Editor::new(pixels.clone(), 1.);
    ed.all();
    assert!(std::sync::Arc::ptr_eq(
        &pixels,
        &ed.finish_shared().unwrap()
    ));
}
