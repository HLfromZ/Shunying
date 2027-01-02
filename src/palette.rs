use crate::{
    chrome::*,
    editor::{ColorSlot, Editor, INKS, TOOLS, Tool},
    studio::Intent,
};
use cpui::{Color, CursorIcon, IconName as Icon, Place, Rect, Style, Ui};
use cpui_render::Stroke;
#[derive(Default)]
pub struct Palette {
    hot: Option<u8>,
    pub bindings: String,
    pressed: Option<u8>,
    press_position: Option<(f32, f32)>,
    pub bounds: Option<Rect>,
    pub anchor: Option<(f32, f32)>,
    dragging: Option<((f32, f32), (f32, f32))>,
    channel: ColorSlot,
    mode: Option<chooser::Mode>,
    opener: Option<usize>,
    favorite_page: usize,
    context: Option<(Tool, Option<usize>)>,
    field: Option<String>,
    adjusting: bool,
    pub typing: bool,
    typing_text: bool,
    pub single_window: bool,
    pub allow_window: bool,
}
mod actions;
mod chooser;
mod colors;
mod mixer;
mod record;
use actions::*;
const SCAN: u8 = colors::LAST + 1;
#[cfg(any(not(target_os = "linux"), test))]
pub fn over_slider(x: f32, y: f32) -> bool {
    hit(slot(SLIDER, Rect::new(0., 0., 0., 0.)), (x, y))
}
fn slot(id: u8, r: Rect) -> Rect {
    let (x, y, w, h) = match id {
        0..=10 => {
            let group = match id {
                0 => 0.,
                1..=4 => 8.,
                5..=7 => 16.,
                _ => 24.,
            };
            (7. + id as f32 * 35. + group, 6., 33., 32.)
        }
        UNDO | REDO => (428. + (id - UNDO) as f32 * 35., 6., 33., 32.),
        CANCEL => (616., 6., 32., 32.),
        14..=18 => (12. + (id - 14) as f32 * 25., 57., 20., 20.),
        SLIDER => (147., 53., 74., 28.),
        FILL => (272., 51., 62., 32.),
        SCAN => (264., 51., 70., 32.),
        ACTION_END => (566., 51., 80., 32.),
        ACTION_START..=24 => (344. + 54. * (id - ACTION_START) as f32, 51., 54., 32.),
        FULL => (8., 8., 96., 34.),
        RECORD => (
            if cfg!(windows) {
                r.w - 210.
            } else {
                r.w - 132.
            },
            8.,
            124.,
            34.,
        ),
        CANCEL_RECORD => (
            if cfg!(windows) { r.w - 78. } else { r.w - 210. },
            8.,
            70.,
            34.,
        ),
        WINDOW => (111., 8., 98., 34.),
        HANDLE => (504., 5., 108., 34.),
        BRIGHTNESS => (134., r.h - 36., 216., 28.),
        WHITE..=BRIGHT_END => (426. + (id - WHITE) as f32 * 55., r.h - 36., 50., 28.),
        _ => unreachable!("unknown toolbar slot"),
    };
    Rect::new(r.x + x, r.y + y, w, h)
}
fn label(i: u8, keys: &str) -> String {
    match i {
        0 => "调整范围".into(),
        1..=10 => format!(
            "{}   {}",
            crate::locale::t(TOOLS[i as usize].1),
            keys.chars()
                .nth((i - 1) as usize)
                .map(|k| k.to_string())
                .unwrap_or_else(|| (i % 10).to_string())
        ),
        UNDO => "撤销".into(),
        REDO => "重做".into(),
        CANCEL => "取消  Esc".into(),
        SLIDER => "拖动调节".into(),
        BRIGHTNESS..=BRIGHT_END => crate::locale::t("标注亮度").into(),
        FILL => "切换填充".into(),
        SCAN => format!(
            "{}{}",
            crate::locale::t("扫码"),
            if keys.to_ascii_lowercase().contains('q') {
                ""
            } else {
                " Q"
            }
        ),
        _ => String::new(),
    }
}
fn tool_icon(c: &mut Canvas, tool: Tool, x: f32, y: f32, col: u32) {
    let stroke = 1.55;
    match tool {
        Tool::Crop => c.icon(Glyph::FrameBox, x, y, col),
        Tool::Box => c.outline(Rect::new(x - 9., y - 7., 18., 14.), col),
        Tool::Line => c.path(x, y, &[(-7., 7.), (7., -7.)], stroke, col),
        Tool::Oval => {
            c.f.stroke(&[Stroke::Circle(x, y, 8.)], stroke, Color::hex(col), c.clip)
        }
        Tool::Arrow => {
            c.path(x, y, &[(-7., 7.), (7., -7.), (7., 1.)], stroke, col);
            c.path(x, y, &[(-1., -7.), (7., -7.)], stroke, col)
        }
        Tool::Pen => {
            c.path(
                x,
                y,
                &[
                    (-9., 9.),
                    (-7., 3.),
                    (5., -9.),
                    (9., -5.),
                    (-3., 7.),
                    (-9., 9.),
                ],
                stroke,
                col,
            );
            c.path(x, y, &[(2., -6.), (6., -2.)], stroke, col)
        }
        Tool::Marker => {
            c.path(
                x,
                y,
                &[(-8., 2.), (3., -9.), (9., -3.), (-2., 8.), (-8., 2.)],
                stroke,
                col,
            );
            c.path(x, y, &[(-9., 9.), (-6., 6.)], 3., col)
        }
        Tool::Pixel | Tool::Blur => {
            for n in 0..9 {
                let r = Rect::new(
                    x - 8. + (n % 3) as f32 * 6.,
                    y - 8. + (n / 3) as f32 * 6.,
                    4.,
                    4.,
                );
                if n % 2 == 0 {
                    c.tile(r, col)
                } else {
                    c.outline(r, col)
                }
            }
        }
        Tool::Text => {
            c.path(
                x,
                y,
                &[(-7., -4.), (-7., -8.), (7., -8.), (7., -4.)],
                stroke,
                col,
            );
            c.path(x, y, &[(0., -8.), (0., 8.)], stroke, col);
            c.path(x, y, &[(-4., 8.), (4., 8.)], stroke, col)
        }
        Tool::Stamp => {
            c.path(
                x,
                y,
                &[
                    (-8., 4.),
                    (-8., 1.),
                    (-3., -1.),
                    (-4., -7.),
                    (0., -9.),
                    (4., -7.),
                    (3., -1.),
                    (8., 1.),
                    (8., 4.),
                    (-8., 4.),
                ],
                stroke,
                col,
            );
            c.path(x, y, &[(-8., 8.), (8., 8.)], stroke, col)
        }
        Tool::Light => {
            c.outline(Rect::new(x - 10., y - 8., 20., 16.), col);
            c.f.stroke(
                &[Stroke::Circle(x, y, 4.5)],
                stroke,
                Color::hex(col),
                c.clip,
            )
        }
    }
}
fn enabled(i: u8, ed: &Editor, long: bool) -> bool {
    match i {
        FILL => matches!(ed.tool, Tool::Box | Tool::Oval | Tool::Text | Tool::Light),
        ACTION_START => ed.live || !long,
        14..=18 => Palette::color_tool(ed),
        SLIDER => ed.tool != Tool::Crop,
        _ => true,
    }
}
impl Palette {
    pub const WIDTH: f32 = 656.;
    pub const MAX_HEIGHT: f32 = 199. + 40. + colors::ROW;
    fn color_tool(ed: &Editor) -> bool {
        !(matches!(ed.tool, Tool::Crop | Tool::Light | Tool::Pixel | Tool::Blur)
            || ed.tool == Tool::Pen && ed.style.mask != 0)
    }
    #[cfg(any(not(target_os = "linux"), test))]
    pub fn brightness_track(ed: &Editor) -> Option<Rect> {
        Self::color_tool(ed)
            .then(|| slot(BRIGHTNESS, Rect::new(0., 0., Self::WIDTH, Self::height(ed))))
    }
    pub fn input(
        &mut self,
        ed: &mut Editor,
        ui: &mut Ui<'_>,
        p: Option<(f32, f32)>,
        recording: Option<&mut crate::settings::RecordingConfig>,
        long: bool,
    ) -> (Option<Intent>, bool) {
        if self.choosing() {
            self.color_input(ed, ui, p);
            return (None, true);
        }
        let rec = recording.is_some();
        let context = (ed.tool, ed.selected());
        self.clamp_favorite_page(ed);
        if self.context != Some(context) {
            self.context = Some(context);
            self.channel = ColorSlot::Stroke;
            self.field = None;
            self.typing_text = false;
        }
        self.typing = false;
        let Some(a) = ed.area.filter(|_| long || ed.live || !ed.dragging()) else {
            self.bounds = None;
            return (None, false);
        };
        let (w, h) = ui.window_size();
        let width = if rec {
            record::WIDTH.min((w - 8.).max(440.))
        } else {
            Self::WIDTH
        };
        let ht = if rec {
            record::HEIGHT
        } else {
            Self::height(ed)
        };
        let x = ((a.x as f32 + a.w as f32 / 2.) * ed.zoom - width / 2.)
            .clamp(4., (w - width - 4.).max(4.))
            .round();
        let top = a.y as f32 * ed.zoom;
        let below = top + a.h as f32 * ed.zoom + 12.;
        let y = if below + ht + 4. < h {
            below
        } else if top > ht + 16. {
            top - ht - 12.
        } else {
            (h - ht - 16.).max(4.)
        };
        if !ed.live
            && let Some((at, original)) = self.dragging
        {
            if let Some(q) = p {
                self.anchor = Some((original.0 + q.0 - at.0, original.1 + q.1 - at.1))
            }
            if ui.input().released || !ui.input().down {
                self.dragging = None;
                self.pressed = None
            }
            ed.touch();
        }
        let dock = if long {
            (((w - width) * 0.5).round(), h - ht - 8.)
        } else {
            (x, y)
        };
        let (x, y) = self.anchor.unwrap_or(dock);
        let r = if ed.live {
            Rect::new(0., 0., width, ht)
        } else {
            Rect::new(
                x.clamp(2., (w - width - 2.).max(2.)).round(),
                y.clamp(2., (h - ht - 2.).max(2.)).round(),
                width,
                ht,
            )
        };
        if long && ed.dragging() {
            self.bounds = Some(r);
            self.pressed = None;
            return (None, false);
        }
        if self.bounds != Some(r) {
            ed.touch()
        }
        self.bounds = Some(r);
        let handle = if rec {
            Rect::new(r.x + 212., r.y + 4., (r.w - 426.).max(0.), 42.)
        } else {
            slot(HANDLE, r)
        };
        if let Some(q) = p
            && hit(handle, q)
        {
            ui.set_cursor(CursorIcon::Grab);
            if ui.input().pressed {
                if ed.live {
                    ui.drag_window()
                } else {
                    self.dragging = Some((q, (r.x, r.y)))
                }
                return (None, true);
            }
        }
        let old = self.hot;
        self.hot = p.and_then(|pt| {
            if !rec && !ed.live && ed.tool == Tool::Crop && hit(slot(SCAN, r), pt) {
                return Some(SCAN);
            }
            if !rec && Self::color_tool(ed) {
                if let Some(id) = self.color_control(ed, pt, r) {
                    return Some(id);
                }
                let end = if ed.hdr_enabled { BRIGHT_END } else { WHITE };
                if let Some(id) = (BRIGHTNESS..=end).find(|&id| hit(slot(id, r), pt)) {
                    return Some(id);
                }
            }
            (if rec {
                FULL..=if self.allow_window {
                    WINDOW
                } else {
                    CANCEL_RECORD
                }
            } else {
                0..=ACTION_END
            })
            .find(|&i| enabled(i, ed, long) && hit(slot(i, r), pt))
        });
        if old != self.hot {
            ed.touch()
        }
        if ui.input().pressed {
            self.pressed = self.hot;
            self.press_position = p;
        }
        if self.hot.is_some() {
            ui.set_cursor(CursorIcon::Pointer)
        }
        let mut used =
            self.pressed.is_some() || self.dragging.is_some() || p.is_some_and(|p| hit(r, p));
        let old_style = ed.style.clone();
        let old_dim = ed.layer.dim;
        if (!ed.live || cfg!(target_os = "linux"))
            && self.hot == Some(SLIDER)
            && ui.input().scroll != 0.
        {
            ed.adjust(-ui.input().scroll.signum());
        }
        if (!ed.live || cfg!(target_os = "linux"))
            && self.hot == Some(BRIGHTNESS)
            && ui.input().scroll != 0.
        {
            ed.adjust_brightness(-ui.input().scroll.signum() as i32);
        }
        if self.pressed == Some(BRIGHTNESS)
            && let Some((px, _)) = p
        {
            let track = slot(BRIGHTNESS, r);
            let t = ((px - track.x) / track.w).clamp(0., 1.);
            let limit = ed.brightness_limit();
            ed.style.brightness = 10 + 5 * (t * ((limit - 10) / 5) as f32).round() as u16;
        }
        if self.pressed == Some(SLIDER)
            && let Some((px, _)) = p
        {
            let b = slot(SLIDER, r);
            let t = ((px - b.x) / b.w).clamp(0., 1.);
            ed.set_fraction(t);
        }
        if !rec && Self::color_tool(ed) && self.open_color(ed, ui, r, p) {
            return (None, true);
        }
        let mut picked = None;
        if let Some(config) = recording {
            let before = *config;
            used |= self.press_position.is_some_and(|at| hit(r, at));
            record::options(ui, r, config, self.press_position, p);
            if before != *config {
                ui.request_repaint();
                ed.touch()
            }
        } else if r.h > 91. {
            picked = self.extra(ui, ed, r, p);
        }
        if old_style != ed.style || old_dim != ed.layer.dim {
            ed.restyle(self.adjusting);
            self.adjusting = ui.input().down
        }
        if let Some(rgb) = picked {
            self.assign(ed, rgb)
        }
        if !ui.input().down {
            self.adjusting = false
        }
        if ui.input().released {
            self.press_position = None;
            let click = self.pressed.take().filter(|v| Some(*v) == self.hot);
            if let Some(i) = click {
                used = true;
                ed.touch();
                ui.request_repaint();
                let intent = match i {
                    0..=10 => {
                        ed.choose(TOOLS[i as usize].0);
                        self.channel = ColorSlot::Stroke;
                        self.field = None;
                        None
                    }
                    UNDO | REDO => {
                        ed.undo(i == REDO);
                        None
                    }
                    CANCEL | CANCEL_RECORD => Some(Intent::Cancel),
                    SCAN => Some(Intent::Scan),
                    WHITE..=BRIGHT_END => {
                        ed.style.brightness = u16::from(i - WHITE + 1) * 100;
                        ed.restyle(false);
                        None
                    }
                    14..=18 => {
                        self.assign(ed, INKS[(i - 14) as usize]);
                        None
                    }
                    colors::FAVORITE..=colors::LAST => {
                        self.color_action(ed, i);
                        None
                    }
                    FILL => {
                        if ed.tool == Tool::Light {
                            ed.style.oval = !ed.style.oval
                        } else {
                            ed.style.fill = !ed.style.fill;
                            self.channel = if ed.style.fill {
                                ColorSlot::Fill
                            } else {
                                ColorSlot::Stroke
                            };
                            self.field = None;
                        }
                        ed.restyle(false);
                        None
                    }
                    ACTION_START..=ACTION_END => {
                        actions(ed.live)[(i - ACTION_START) as usize].run(ed)
                    }
                    WINDOW => {
                        self.single_window = !self.single_window;
                        None
                    }
                    FULL => {
                        ed.all();
                        None
                    }
                    RECORD => Some(Intent::Record),
                    _ => None,
                };
                return (intent, used);
            }
        }
        (None, used)
    }
    pub fn draw(&self, c: &mut Canvas, ed: &Editor, rec: bool, long: bool) {
        let Some(r) = self.bounds.filter(|_| long || ed.live || !ed.dragging()) else {
            return;
        };
        if self.draw_chooser(c, ed, r) {
            return;
        }
        if !ed.live {
            c.f.shadow(r, PANEL_RADIUS, 9., 3., Color::hex(0).alpha(0.27), None);
        }
        c.f.rounded(r, PANEL_RADIUS, Color::hex(0x1c232d));
        if !rec {
            c.f.rounded(
                Rect::new(r.x, r.y, r.w, 44.),
                [PANEL_RADIUS, PANEL_RADIUS, 0., 0.],
                Color::hex(BG),
            );
        }
        c.f.stroke_rounded(
            r,
            PANEL_RADIUS,
            cpui_render::StrokeStyle::new(1.),
            Color::hex(BAR_EDGE),
            c.clip,
        );
        let cell = |id| slot(id, r);
        let hovered = |i| self.hot == Some(i);
        if rec {
            c.tile(Rect::new(r.x + 12., r.y + 48., r.w - 24., 1.), EDGE);
            if let Some(area) = ed.area {
                c.center(
                    Rect::new(r.x + 212., r.y + 8., r.w - 426., 34.),
                    &format!("{} × {}", area.w, area.h),
                    13.,
                    QUIET,
                );
            }
            if self.allow_window {
                let b = cell(WINDOW);
                c.checkbox(
                    b.x + 6.,
                    b.y + 17.,
                    "单窗口",
                    self.single_window,
                    hovered(WINDOW),
                )
            }
            for (i, name) in [
                (FULL, "全屏 F"),
                (RECORD, "开始录制"),
                (CANCEL_RECORD, "取消"),
            ] {
                let b = cell(i);
                if i == RECORD {
                    c.button(b, if hovered(i) { ACCENT_HOVER } else { ACTIVE })
                } else if hovered(i) {
                    c.button(b, HOVER)
                }
                if i == CANCEL_RECORD {
                    c.center(b, name, 14., LETTER)
                } else {
                    let col = if i == RECORD { INK } else { LETTER };
                    c.symbol(
                        if i == RECORD {
                            Icon::Video
                        } else {
                            Icon::Expand
                        },
                        b.x + 17.,
                        b.y + 17.,
                        17.,
                        col,
                    );
                    c.center(Rect::new(b.x + 28., b.y, b.w - 32., b.h), name, 14., col)
                }
            }
            return;
        }
        if Self::color_tool(ed) {
            self.draw_colors(c, ed, r);
            self.draw_openers(c, r);
            let track = cell(BRIGHTNESS);
            let y = track.y + 14.;
            c.tile(Rect::new(r.x + 12., track.y - 5., r.w - 24., 1.), EDGE);
            c.text(
                r.x + 15.,
                y,
                if ed.hdr_enabled {
                    "HDR 亮度"
                } else {
                    "SDR 亮度"
                },
                13.,
                QUIET,
            );
            let max = ed.brightness_limit();
            let level = ed.style.brightness.min(max);
            c.track(track, (level - 10) as f32 / (max - 10) as f32);
            c.center(
                Rect::new(track.x + track.w + 8., track.y, 62., track.h),
                &format!("{level}%"),
                13.,
                ACTIVE,
            );
            for i in WHITE..=BRIGHT_END {
                let b = cell(i);
                let preset = u16::from(i - WHITE + 1) * 100;
                if preset == level {
                    c.button(b, CHOSEN)
                } else if hovered(i) {
                    c.button(b, HOVER)
                }
                let color = if preset > max {
                    BAR_EDGE
                } else if preset == level {
                    ACTIVE
                } else {
                    LETTER
                };
                c.center(b, &format!("{}×", preset / 100), 14., color);
            }
        }
        for offset in [45., 193., 306., 420.] {
            c.tile(Rect::new(r.x + offset, r.y + 12., 1., 20.), EDGE);
        }
        for i in 0..14 {
            let b = cell(i);
            let sel = i <= 10 && ed.tool.index() == i as usize;
            if sel || hovered(i) {
                c.button(
                    b,
                    if sel {
                        ACTIVE
                    } else if i == CANCEL && !ed.live {
                        0x563438
                    } else {
                        HOVER
                    },
                )
            }
            let standard = match i {
                0 if ed.live => Some(Icon::Navigation),
                0 if long => Some(Icon::Move),
                2 if ed.style.line == crate::editor::PathMode::Curve && sel => Some(Icon::PenTool),
                UNDO => Some(Icon::Undo),
                REDO => Some(Icon::Redo),
                CANCEL if ed.live => Some(Icon::ChevronDown),
                _ => None,
            };
            if let Some(icon) = standard {
                c.symbol(
                    icon,
                    b.x + b.w / 2.,
                    b.y + 16.,
                    18.,
                    if sel { INK } else { LETTER },
                );
                continue;
            }
            if i == CANCEL {
                c.icon(Glyph::X, b.x + b.w / 2., b.y + b.h / 2., QUIET);
                continue;
            }
            tool_icon(
                c,
                TOOLS[i as usize].0,
                b.x + b.w / 2.,
                b.y + b.h / 2.,
                if sel {
                    INK
                } else if i > 10 {
                    QUIET
                } else {
                    LETTER
                },
            )
        }

        c.symbol(Icon::GripVertical, r.x + 505., r.y + 22., 16., QUIET);
        let tip = self
            .hot
            .map(|id| {
                if (ACTION_START..=ACTION_END).contains(&id) {
                    actions(ed.live)[(id - ACTION_START) as usize].tip()
                } else if (colors::FAVORITE..=colors::LAST).contains(&id) {
                    self.color_tip(ed, id)
                } else if ed.live && id == 0 {
                    "鼠标指针".into()
                } else {
                    label(id, &self.bindings)
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if ed.selected().is_some() && !self.typing {
                    format!(
                        "{}  {}",
                        crate::locale::t("删除"),
                        if cfg!(target_os = "macos") {
                            "⌫"
                        } else {
                            "Backspace"
                        }
                    )
                } else if ed.live && ed.tool == Tool::Crop {
                    "鼠标指针".into()
                } else {
                    label(ed.tool.index() as u8, &self.bindings)
                }
            });
        c.center(
            Rect::new(r.x + 514., r.y + 7., 102., 30.),
            &tip,
            12.,
            ACTIVE,
        );
        c.tile(Rect::new(r.x + 1., r.y + 44., r.w - 2., 1.), EDGE);
        c.tile(Rect::new(r.x + 340., r.y + 53., 1., 28.), EDGE);
        if r.h > 91. {
            c.tile(Rect::new(r.x + 12., r.y + 86., r.w - 24., 1.), EDGE)
        }
        if ed.tool == Tool::Crop {
            if !ed.live {
                let b = cell(SCAN);
                c.button(b, if hovered(SCAN) { HOVER } else { FIELD });
                let (x, y) = (b.x + 16., b.y + 16.);
                c.icon(Glyph::FrameBox, x, y, ACTIVE);
                c.tile(Rect::new(x - 5., y - 0.75, 10., 1.5), ACTIVE);
                c.center(
                    Rect::new(b.x + 30., b.y, b.w - 34., b.h),
                    "扫码",
                    13.,
                    LETTER,
                );
            }
            c.text(
                r.x + 15.,
                r.y + 67.,
                if ed.live {
                    "鼠标指针   ·   右键点常驻标注可移除"
                } else {
                    if long {
                        "拖动画面平移 · 拖边裁剪 · F 选整图"
                    } else {
                        "调整四边或四角   ·   F 全屏"
                    }
                },
                13.,
                QUIET,
            )
        } else {
            if enabled(14, ed, long) {
                for i in 14..=18 {
                    let swatch = INKS[(i - 14) as usize];
                    let b = cell(i);
                    let chosen = self.colour(ed) == swatch;
                    colors::chip(c, b, swatch, chosen, hovered(i));
                }
            } else {
                c.text(
                    r.x + 14.,
                    r.y + 67.,
                    if ed.tool == Tool::Light {
                        "框外压暗"
                    } else {
                        "遮挡强度"
                    },
                    13.,
                    QUIET,
                )
            }
            let spot = ed.tool == Tool::Light;
            c.track(cell(SLIDER), ed.fraction());
            let value = if spot {
                format!("{:.0}%", ed.layer.dim)
            } else if ed.tool.entry() {
                format!("{:.0} px", ed.style.size)
            } else {
                format!("{:.0} px", ed.style.width)
            };
            c.text(r.x + 233., r.y + 67., &value, 12., LETTER);
            if enabled(FILL, ed, long) {
                c.checkbox(
                    r.x + 280.,
                    r.y + 67.,
                    if spot {
                        "椭圆"
                    } else if ed.tool == Tool::Text {
                        "底色"
                    } else {
                        "填充"
                    },
                    if spot { ed.style.oval } else { ed.style.fill },
                    hovered(FILL),
                )
            }
        }
        for (offset, action) in actions(ed.live).iter().enumerate() {
            let i = ACTION_START + offset as u8;
            if !enabled(i, ed, long) {
                continue;
            }
            let b = cell(i);
            let name = action.name;
            if action.active(ed) {
                c.button(b, CHOSEN)
            }
            if i == ACTION_END {
                c.button(b, if hovered(i) { ACCENT_HOVER } else { ACTIVE })
            } else if hovered(i) {
                c.button(b, HOVER)
            }
            let ink = if i == ACTION_END {
                INK
            } else if matches!(action.command, Command::Clear) {
                crate::shell::DANGER
            } else {
                LETTER
            };
            let x = b.x + if i == ACTION_END { 17. } else { 12. };
            c.symbol(action.icon, x, b.y + 16., 15., ink);
            c.center(
                Rect::new(x + 9., b.y, b.x + b.w - x - 10., b.h),
                name,
                13.,
                ink,
            )
        }
    }
}

impl Palette {
    pub fn height(ed: &Editor) -> f32 {
        let base = match ed.tool {
            Tool::Crop | Tool::Light => 91.,
            Tool::Text => 199.,
            Tool::Stamp => 171.,
            _ => 132.,
        };
        if Self::color_tool(ed) {
            base + 40. + colors::ROW
        } else {
            base
        }
    }
    fn colour(&self, ed: &Editor) -> u32 {
        self.channel.read(&ed.style)
    }
    fn assign(&mut self, ed: &mut Editor, c: u32) {
        ed.pick_color(self.channel, c);
        self.field = Some(format!("{c:06X}"));
    }
    fn extra(
        &mut self,
        ui: &mut Ui<'_>,
        ed: &mut Editor,
        r: Rect,
        pointer: Option<(f32, f32)>,
    ) -> Option<u32> {
        let mut picked = None;
        // On Windows the backing surface can deliver a click before CPUI gets
        // a cursor-moved event. Use the same local coordinates as the canvas.
        let pressed = self.press_position;
        let release = ui.input().released;
        let clicked = |response: &cpui::Response| {
            response.clicked()
                || (release
                    && pressed.is_some_and(|p| hit(response.rect(), p))
                    && pointer.is_some_and(|p| hit(response.rect(), p)))
        };
        use crate::editor::PathMode;
        let tool = ed.tool;
        let before = ed.style.clone();
        ui.overlay(Place::At(r.x + 11., r.y + 91.))
            .style(Style::column().w(r.w - 22.).gap(5))
            .children(|ui| {
                ui.row().w_fill().items_center().gap(6).children(|ui| {
                    if tool == Tool::Line {
                        for (mode, label) in [
                            (PathMode::Straight, "直线"),
                            (PathMode::Polyline, "折线"),
                            (PathMode::Curve, "曲线"),
                        ] {
                            let b = ui.button(crate::locale::t(label)).small();
                            if clicked(
                                &(if before.line == mode {
                                    b.primary()
                                } else {
                                    b.ghost()
                                })
                                .response(),
                            ) {
                                ed.style.line = mode;
                            }
                        }
                    }
                    if tool == Tool::Pen {
                        for (v, name) in ["画笔", "马赛克笔", "模糊笔"].iter().enumerate()
                        {
                            let b = ui.button(crate::locale::t(name)).small();
                            if clicked(
                                &(if v == ed.style.mask as usize {
                                    b.primary()
                                } else {
                                    b.ghost()
                                })
                                .response(),
                            ) {
                                ed.pen_mode(v as u8);
                            }
                        }
                    }
                    if matches!(tool, Tool::Pixel | Tool::Blur) {
                        for (alias, t) in [("马赛克", Tool::Pixel), ("高斯模糊", Tool::Blur)]
                        {
                            let b = ui.button(crate::locale::t(alias)).small();
                            if clicked(
                                &(if t == tool { b.primary() } else { b.ghost() }).response(),
                            ) {
                                ed.masking(t)
                            }
                        }
                        ui.text(crate::locale::t("拖动滑块调节遮挡强度"))
                            .muted()
                            .text_size(12);
                        return;
                    }
                    if !Self::color_tool(ed) {
                        return;
                    }
                    for (channel, name) in [
                        (ColorSlot::Stroke, "主色"),
                        (ColorSlot::Fill, "填充色"),
                        (ColorSlot::Outline, "描边色"),
                    ] {
                        if (channel == ColorSlot::Fill && !ed.style.fill)
                            || (channel == ColorSlot::Outline && tool != Tool::Text)
                        {
                            continue;
                        }
                        let b = ui
                            .button(if channel == ColorSlot::Fill && tool.entry() {
                                "底色"
                            } else {
                                name
                            })
                            .small();
                        if clicked(
                            &(if self.channel == channel {
                                b.primary()
                            } else {
                                b.ghost()
                            })
                            .response(),
                        ) {
                            self.channel = channel;
                            // The color row is drawn separately from the input controls.
                            ed.touch();
                            if channel == ColorSlot::Outline && ed.style.outline.is_none() {
                                ed.set_outline(Some(0x101820))
                            }
                            self.field = None
                        }
                    }
                    if tool == Tool::Text
                        && ed.style.outline.is_some()
                        && clicked(&ui.button(crate::locale::t("无描边")).small().response())
                    {
                        ed.set_outline(None);
                        self.channel = ColorSlot::Stroke;
                        self.field = None
                    }
                    // An empty edit is intentional. Only populate an untouched field.
                    let field = self
                        .field
                        .get_or_insert_with(|| format!("{:06X}", self.channel.read(&ed.style)));
                    let edit = ui.text_input(field).w(90).placeholder("HEX").response();
                    if edit.changed() {
                        ed.touch()
                    }
                    self.typing = edit.focused();
                    if clicked(&edit) && !edit.focused() {
                        ui.focus(&edit);
                    }
                    let enter = edit.submitted();
                    let apply = ui.button(crate::locale::t("应用")).small().response();
                    if (clicked(&apply) || enter)
                        && let Some(rgb) = hex(field)
                    {
                        picked = Some(rgb)
                    }
                    let swatches = [0x0b0e14, 0xc5abf8, 0xfe9e48];
                    // Reserve room for the two fixed color actions in every locale.
                    let end = apply.rect().x + apply.rect().w;
                    let reserved = if ed.selected().is_some() { 38. } else { 0. };
                    let count =
                        (((r.x + 476. - reserved - end) / 29.) as usize).min(swatches.len());
                    for &rgb in &swatches[..count] {
                        ui.container(Style::row().bg(Color::hex(rgb)).rounded(4))
                            .children(|ui| {
                                if clicked(&ui.button(" ").small().ghost().w(23).response()) {
                                    picked = Some(rgb)
                                }
                            });
                    }
                    if ed.selected().is_some()
                        && clicked(
                            &ui.button(crate::locale::t("删除选中"))
                                .icon(Icon::Trash)
                                .icon_only()
                                .tooltip(crate::locale::t("删除选中"))
                                .small()
                                .response(),
                        )
                    {
                        ed.delete()
                    }
                });
                if tool.entry() {
                    ui.row().w_fill().items_center().gap(6).children(|ui| {
                        let enter =
                            self.typing_text && !ui.input().shift && ui.take_key(cpui::Key::Enter);
                        let field = ui
                            .text_input(&mut ed.style.text)
                            .w(if tool == Tool::Stamp { 245 } else { 426 })
                            .placeholder(if tool == Tool::Text {
                                "点击画面定位，输入后回车。Shift + 回车换行"
                            } else {
                                "水印内容"
                            });
                        let response = if tool == Tool::Text {
                            field.multiline(2)
                        } else {
                            field
                        }
                        .response();
                        if ed.focus_text || (clicked(&response) && !response.focused()) {
                            ui.focus_window();
                            ui.focus(&response);
                            ui.request_repaint();
                            ed.focus_text = false;
                        }
                        self.typing_text = response.focused();
                        self.typing |= self.typing_text;
                        if enter || response.submitted() {
                            ed.commit_text();
                            ui.clear_focus();
                            self.typing_text = false;
                            ui.request_repaint();
                        }
                        if tool == Tool::Stamp {
                            let was = ed.layer.marks.iter().any(|m| m.tiled());
                            let mut tiled = was;
                            let toggle =
                                ui.checkbox(&mut tiled, crate::locale::t("平铺")).response();
                            if std::env::var_os("SHUNYING_INPUT_TRACE").is_some()
                                && (ui.input().pressed || release)
                            {
                                crate::studio::trace(format!(
                                    "tile={} rect={:?} cursor={:?} local={:?} up={}",
                                    was,
                                    toggle.rect(),
                                    ui.pointer(),
                                    pointer,
                                    release
                                ));
                            }
                            if toggle.changed() || clicked(&toggle) {
                                ed.set_tiling(!was);
                                ui.request_repaint()
                            }
                            ui.text(crate::locale::t("透明度")).text_size(12);
                            ui.row().w(112).children(|ui| {
                                ed.style.opacity = crate::shell::slider(
                                    ui,
                                    "透明度",
                                    (ed.style.opacity * 100.).round() as u32,
                                    5..=100,
                                    true,
                                    pressed,
                                    pointer,
                                ) as f32
                                    / 100.;
                            });
                            ui.text(format!("{:.0}%", ed.style.opacity * 100.))
                                .text_size(12)
                                .muted();
                            if clicked(&ui.button(crate::locale::t("清除水印")).small().response())
                            {
                                ed.clear(true)
                            }
                        } else if ed.pending_text.is_some() || ed.selected().is_some() {
                            if clicked(&ui.button("完成文字").small().response()) {
                                ed.commit_text()
                            }
                        } else {
                            ui.text("双击文字可修改").text_size(12).muted();
                        }
                    });
                }
            });
        picked
    }
}
fn hex(s: &str) -> Option<u32> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|v| v.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

#[cfg(test)]
mod layout_checks {
    use super::*;
    #[test]
    fn controls_have_disjoint_hit_boxes() {
        for (w, h, items) in [
            (Palette::WIDTH, 91., 0..=ACTION_END),
            (record::WIDTH, record::HEIGHT, 26..=28),
            #[cfg(target_os = "macos")]
            (record::WIDTH, record::HEIGHT, 26..=29),
        ] {
            let bar = Rect::new(0., 0., w, h);
            for i in items.clone() {
                let a = slot(i, bar);
                assert!(
                    a.x >= 0. && a.y >= 0. && a.x + a.w <= w && a.y + a.h <= h,
                    "control {i}"
                );
                for j in items.start().to_owned()..i {
                    let b = slot(j, bar);
                    assert!(
                        a.x + a.w <= b.x
                            || a.y + a.h <= b.y
                            || b.x + b.w <= a.x
                            || b.y + b.h <= a.y,
                        "{i} and {j}"
                    );
                }
            }
        }
    }
}
