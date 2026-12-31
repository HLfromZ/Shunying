use crate::{
    chrome::*,
    editor::{Editor, INKS, TOOLS, Tool},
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
    channel: u8,
    context: Option<(Tool, Option<usize>)>,
    field: String,
    adjusting: bool,
    pub typing: bool,
    typing_text: bool,
    pub single_window: bool,
    pub allow_window: bool,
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
        11 | 12 => (428. + (id - 11) as f32 * 35., 6., 33., 32.),
        13 => (616., 6., 32., 32.),
        14..=18 => (12. + (id - 14) as f32 * 25., 57., 20., 20.),
        19 => (147., 53., 74., 28.),
        20 => (272., 51., 62., 32.),
        21 => (344., 51., 54., 32.),
        22 => (398., 51., 54., 32.),
        23 => (452., 51., 54., 32.),
        24 => (506., 51., 54., 32.),
        25 => (566., 51., 80., 32.),
        26 => (8., 8., 96., 34.),
        27 => (if cfg!(windows) { 112. } else { r.w - 132. }, 8., 124., 34.),
        28 => (if cfg!(windows) { 244. } else { r.w - 210. }, 8., 70., 34.),
        29 => (111., 8., 98., 34.),
        _ => (504., 5., 108., 34.),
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
        11 => "撤销".into(),
        12 => "重做".into(),
        13 => "取消  Esc".into(),
        19 => "拖动调节".into(),
        20 => "切换填充".into(),
        21 => "全向拼接".into(),
        22 => "识别文字 O".into(),
        23 => if cfg!(windows) {
            "贴图 P"
        } else {
            "贴图 T"
        }
        .into(),
        24 => format!(
            "{} {} · PNG G",
            crate::locale::t("保存"),
            crate::shell::command('S')
        ),
        25 => "复制 ↵".into(),
        _ => String::new(),
    }
}
fn tool_icon(c: &mut Canvas, i: u8, x: f32, y: f32, col: u32) {
    let stroke = 1.55;
    match i {
        0 => c.icon(Glyph::FrameBox, x, y, col),
        1 => c.outline(Rect::new(x - 9., y - 7., 18., 14.), col),
        2 => c.path(x, y, &[(-7., 7.), (7., -7.)], stroke, col),
        3 => {
            c.f.stroke(&[Stroke::Circle(x, y, 8.)], stroke, Color::hex(col), c.clip)
        }
        4 => {
            c.path(x, y, &[(-7., 7.), (7., -7.), (7., 1.)], stroke, col);
            c.path(x, y, &[(-1., -7.), (7., -7.)], stroke, col)
        }
        5 => {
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
        6 => {
            c.path(
                x,
                y,
                &[(-8., 2.), (3., -9.), (9., -3.), (-2., 8.), (-8., 2.)],
                stroke,
                col,
            );
            c.path(x, y, &[(-9., 9.), (-6., 6.)], 3., col)
        }
        7 => {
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
        8 => {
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
        9 => {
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
        10 => {
            c.outline(Rect::new(x - 10., y - 8., 20., 16.), col);
            c.f.stroke(
                &[Stroke::Circle(x, y, 4.5)],
                stroke,
                Color::hex(col),
                c.clip,
            )
        }
        11 | 12 => {
            let s = if i == 11 { 1. } else { -1. };
            c.path(
                x,
                y,
                &[(-3. * s, -8.), (-8. * s, -3.), (-3. * s, 2.)],
                stroke,
                col,
            );
            c.path(
                x,
                y,
                &[(-8. * s, -3.), (3. * s, -3.), (7. * s, 0.), (7. * s, 6.)],
                stroke,
                col,
            )
        }
        _ => c.icon(Glyph::X, x, y, col),
    }
}
fn enabled(i: u8, ed: &Editor, long: bool) -> bool {
    match i {
        20 => matches!(ed.tool, Tool::Box | Tool::Oval | Tool::Text | Tool::Light),
        21 => ed.live || !long,
        14..=18 => !matches!(ed.tool, Tool::Crop | Tool::Pixel | Tool::Blur | Tool::Light),
        19 => ed.tool != Tool::Crop,
        _ => true,
    }
}
impl Palette {
    pub const WIDTH: f32 = 656.;
    pub fn input(
        &mut self,
        ed: &mut Editor,
        ui: &mut Ui<'_>,
        p: Option<(f32, f32)>,
        rec: bool,
        long: bool,
    ) -> (Option<Intent>, bool) {
        let context = (ed.tool, ed.selected());
        if self.context != Some(context) {
            self.context = Some(context);
            self.channel = 0;
            self.field.clear();
            self.typing_text = false;
        }
        self.typing = false;
        let Some(a) = ed.area.filter(|_| long || ed.live || !ed.dragging()) else {
            self.bounds = None;
            return (None, false);
        };
        let (w, h) = ui.window_size();
        let width = if rec {
            if self.allow_window { 424. } else { 322. }
        } else {
            Self::WIDTH
        };
        let ht = if rec { 50. } else { Self::height(ed) };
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
        if !rec
            && let Some(q) = p
            && hit(slot(30, r), q)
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
            (if rec {
                26..=if self.allow_window { 29 } else { 28 }
            } else {
                0..=25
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
        if !ed.live && self.hot == Some(19) && ui.input().scroll != 0. {
            ed.adjust(-ui.input().scroll.signum());
        }
        if self.pressed == Some(19)
            && let Some((px, _)) = p
        {
            let b = slot(19, r);
            let t = ((px - b.x) / b.w).clamp(0., 1.);
            ed.set_fraction(t);
        }
        if !rec && r.h > 91. {
            self.extra(ui, ed, r, p);
        }
        if old_style != ed.style || old_dim != ed.layer.dim {
            ed.restyle(self.adjusting);
            self.adjusting = ui.input().down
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
                        self.channel = 0;
                        self.field.clear();
                        None
                    }
                    11 | 12 => {
                        ed.undo(i == 12);
                        None
                    }
                    13 | 28 => Some(Intent::Cancel),
                    14..=18 => {
                        self.assign(ed, INKS[(i - 14) as usize]);
                        ed.restyle(false);
                        None
                    }
                    20 => {
                        if ed.tool == Tool::Light {
                            ed.style.oval = !ed.style.oval
                        } else {
                            ed.style.fill = !ed.style.fill;
                            self.channel = if ed.style.fill { 1 } else { 0 };
                            self.field.clear();
                        }
                        ed.restyle(false);
                        None
                    }
                    21 if ed.live => {
                        ed.choose(Tool::Crop);
                        None
                    }
                    22 if ed.live => {
                        ed.sticky = !ed.sticky;
                        None
                    }
                    23 if ed.live => {
                        ed.clear(false);
                        None
                    }
                    24 if ed.live => {
                        ed.delete();
                        None
                    }
                    25 if ed.live => Some(Intent::Cancel),
                    29 => {
                        self.single_window = !self.single_window;
                        None
                    }
                    21 => Some(Intent::Scroll),
                    22 => Some(Intent::Ocr),
                    23 => Some(Intent::Pin),
                    24 => Some(Intent::Save),
                    25 => Some(Intent::Copy),
                    26 => {
                        ed.all();
                        None
                    }
                    27 => Some(Intent::Record),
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
            if self.allow_window {
                let b = cell(29);
                c.checkbox(
                    b.x + 6.,
                    b.y + 17.,
                    "单窗口",
                    self.single_window,
                    hovered(29),
                )
            }
            for (i, name) in [(26, "全屏 F"), (27, "开始录制"), (28, "取消")] {
                let b = cell(i);
                if i == 27 {
                    c.button(b, if hovered(i) { ACCENT_HOVER } else { ACTIVE })
                } else if hovered(i) {
                    c.button(b, HOVER)
                }
                if i == 28 {
                    c.center(b, name, 14., LETTER)
                } else {
                    let col = if i == 27 { INK } else { LETTER };
                    c.symbol(
                        if i == 27 { Icon::Video } else { Icon::Expand },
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
                    } else if i == 13 && !ed.live {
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
                11 => Some(Icon::Undo),
                12 => Some(Icon::Redo),
                13 if ed.live => Some(Icon::ChevronDown),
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
            tool_icon(
                c,
                i,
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
                if ed.live && (21..=25).contains(&id) {
                    ["鼠标指针", "保持常驻", "清空画布", "删除选中", "隐藏工具栏"]
                        [(id - 21) as usize]
                        .to_owned()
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
                    if chosen || hovered(i) {
                        c.f.stroke_rounded(
                            Rect::new(b.x - 1., b.y - 1., 22., 22.),
                            6.,
                            cpui_render::StrokeStyle::new(1.25),
                            Color::hex(if chosen { LETTER } else { QUIET }),
                            c.clip,
                        );
                    }
                    c.f.rounded(
                        Rect::new(b.x + 1.5, b.y + 1.5, 17., 17.),
                        4.,
                        Color::hex(swatch),
                    );
                    if chosen {
                        c.icon(Glyph::Tick, b.x + 10., b.y + 10., INK)
                    }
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
            c.track(cell(19), ed.fraction());
            let value = if spot {
                format!("{:.0}%", ed.layer.dim)
            } else if ed.tool.entry() {
                format!("{:.0} px", ed.style.size)
            } else {
                format!("{:.0} px", ed.style.width)
            };
            c.text(r.x + 233., r.y + 67., &value, 12., LETTER);
            if enabled(20, ed, long) {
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
                    hovered(20),
                )
            }
        }
        for (i, name) in [
            (21, "滚动"),
            (22, "识别"),
            (23, "贴图"),
            (24, "保存"),
            (25, "复制"),
        ] {
            if !enabled(i, ed, long) {
                continue;
            }
            let b = cell(i);
            let name = if ed.live {
                ["指针", "常驻", "清空", "删除", "收起"][(i - 21) as usize]
            } else {
                name
            };
            if ed.live && ((i == 21 && ed.tool == Tool::Crop) || (i == 22 && ed.sticky)) {
                c.button(b, CHOSEN)
            }
            if i == 25 {
                c.button(b, if hovered(i) { ACCENT_HOVER } else { ACTIVE })
            } else if hovered(i) {
                c.button(b, HOVER)
            }
            let icon = if ed.live {
                [
                    Icon::Navigation,
                    Icon::Pin,
                    Icon::Trash,
                    Icon::Eraser,
                    Icon::ChevronDown,
                ]
            } else {
                [
                    Icon::Layers,
                    Icon::WholeWord,
                    Icon::Pin,
                    Icon::Save,
                    Icon::Copy,
                ]
            };
            let ink = if i == 25 {
                INK
            } else if ed.live && i == 23 {
                crate::shell::DANGER
            } else {
                LETTER
            };
            let x = b.x + if i == 25 { 17. } else { 12. };
            c.symbol(icon[(i - 21) as usize], x, b.y + 16., 15., ink);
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
        match ed.tool {
            Tool::Crop | Tool::Light => 91.,
            Tool::Text => 199.,
            Tool::Stamp => 171.,
            _ => 132.,
        }
    }
    fn colour(&self, ed: &Editor) -> u32 {
        match self.channel {
            1 if ed.style.fill => ed.style.inside,
            2 => ed.style.outline.unwrap_or(ed.style.stroke),
            _ => ed.style.stroke,
        }
    }
    fn assign(&mut self, ed: &mut Editor, c: u32) {
        match self.channel {
            1 if ed.style.fill => ed.style.inside = c,
            2 => ed.style.outline = Some(c),
            _ => ed.style.stroke = c,
        }
        self.field = format!("{c:06X}");
    }
    fn extra(&mut self, ui: &mut Ui<'_>, ed: &mut Editor, r: Rect, pointer: Option<(f32, f32)>) {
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
                                ed.style.mask = v as u8;
                                ed.style.width = if v == 0 { 3. } else { 22. }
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
                                ed.tool = t;
                                ed.restyle(false)
                            }
                        }
                        ui.text(crate::locale::t("拖动滑块调节遮挡强度"))
                            .muted()
                            .text_size(12);
                        return;
                    }
                    for (i, name) in ["主色", "填充色", "描边色"].iter().enumerate() {
                        if (i == 1 && !ed.style.fill) || (i == 2 && tool != Tool::Text) {
                            continue;
                        }
                        let b = ui
                            .button(if i == 1 && tool.entry() {
                                "底色"
                            } else {
                                *name
                            })
                            .small();
                        if clicked(
                            &(if self.channel == i as u8 {
                                b.primary()
                            } else {
                                b.ghost()
                            })
                            .response(),
                        ) {
                            self.channel = i as u8;
                            if i == 2 && ed.style.outline.is_none() {
                                ed.style.outline = Some(0x101820)
                            }
                            self.field = format!("{:06X}", self.colour(ed))
                        }
                    }
                    if tool == Tool::Text
                        && ed.style.outline.is_some()
                        && clicked(&ui.button(crate::locale::t("无描边")).small().response())
                    {
                        ed.style.outline = None;
                        self.channel = 0;
                        self.field.clear()
                    }
                    if self.field.is_empty() {
                        self.field = format!("{:06X}", self.colour(ed))
                    }
                    let edit = ui
                        .text_input(&mut self.field)
                        .w(90)
                        .placeholder("HEX")
                        .response();
                    self.typing = edit.focused();
                    if clicked(&edit) && !edit.focused() {
                        ui.focus(&edit);
                    }
                    let enter = edit.submitted();
                    if (clicked(&ui.button(crate::locale::t("应用")).small().response()) || enter)
                        && let Some(rgb) = hex(&self.field)
                    {
                        self.assign(ed, rgb)
                    }
                    for &rgb in &[0x0b0e14, 0xc5abf8, 0xfe9e48] {
                        ui.container(Style::row().bg(Color::hex(rgb)).rounded(4))
                            .children(|ui| {
                                if clicked(&ui.button(" ").small().ghost().w(23).response()) {
                                    self.assign(ed, rgb)
                                }
                            });
                    }
                    if ed.selected().is_some()
                        && clicked(&ui.button(crate::locale::t("删除选中")).small().response())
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
    }
}
fn hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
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
            (Palette::WIDTH, 91., 0..=25),
            (322., 50., 26..=28),
            #[cfg(target_os = "macos")]
            (424., 50., 26..=29),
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
