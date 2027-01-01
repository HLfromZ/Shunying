//! Application navigation and the capture dashboard. All geometry is in points.
use crate::{
    chrome::*,
    controls::Action,
    locale::t,
    settings::{RecordingFormat, Settings},
};
use cpui::{
    Color, CursorIcon, Font, IconName as Icon, Key, Painter, Rect, Response, Sizing, Style, Ui,
};

pub const RAIL: u32 = 168;
pub const SIDE: u32 = 0x10151c;
pub const SUCCESS: u32 = 0x7ad3b1;
pub const DANGER: u32 = 0xf0a395;
const PAD: u32 = 24;
#[derive(Default)]
pub struct Panel {
    pub needs_access: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Recording,
    Scroll,
    Busy,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Desk,
    Library,
    Capture,
    Naming,
    Recognition,
    Keys,
    Result,
    Save,
}
#[derive(Clone, Copy)]
pub enum Choice {
    Run(Action),
    Folder,
    Page(Tab),
    Authorize,
}

pub fn hint(s: &str) -> String {
    if s.is_empty() {
        return t("仅菜单").into();
    }
    s.split('+')
        .map(|key| {
            match (
                cfg!(target_os = "macos"),
                key.trim().to_lowercase().as_str(),
            ) {
                (true, "control" | "ctrl") => "⌃",
                (true, "option" | "alt") => "⌥",
                (true, "cmd" | "super" | "command" | "cmdorctrl") => "⌘",
                (true, "shift") => "⇧",
                (false, "ctrl" | "control" | "cmdorctrl") => "Ctrl",
                (false, "alt" | "option") => "Alt",
                (false, "super") => "Win",
                _ => key.trim(),
            }
        })
        .collect::<Vec<_>>()
        .join(if cfg!(target_os = "macos") { "" } else { "+" })
}
pub fn fields(k: &mut crate::settings::Keys) -> [(&'static str, &mut String); 5] {
    [
        ("开始截图", &mut k.capture),
        ("开始或停止录制", &mut k.record),
        ("剪贴板贴图", &mut k.pin_clipboard),
        ("屏幕标注", &mut k.screen_ink),
        ("录制标注工具栏", &mut k.record_ink),
    ]
}
pub fn read_chord(ui: &Ui<'_>) -> Option<String> {
    for s in &ui.input().shortcuts {
        let mut parts = vec![];
        if s.mods.ctrl {
            parts.push("Ctrl")
        }
        if s.mods.alt {
            parts.push("Alt")
        }
        if s.mods.shift {
            parts.push("Shift")
        }
        if s.mods.cmd {
            parts.push("Super")
        }
        let name = match s.key {
            cpui::KeyCode::Char(c) if c.is_ascii_alphanumeric() && !parts.is_empty() => {
                c.to_ascii_uppercase().to_string()
            }
            cpui::KeyCode::Named(key) => format!("{key:?}"),
            _ => continue,
        };
        if parts.is_empty() && !name.starts_with('F') {
            continue;
        }
        parts.push(&name);
        let chord = parts.join("+");
        if crate::controls::parse(&chord).is_ok() {
            return Some(chord);
        }
    }
    None
}
pub fn command(letter: char) -> String {
    format!(
        "{}{letter}",
        if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        }
    )
}
pub fn rule(ui: &mut Ui<'_>) {
    ui.canvas(Sizing::FILL, 1)
        .pointer_events_none()
        .paint(|p| p.rect(Rect::new(0., 0., p.size().0, 1.), Color::hex(EDGE)));
}
pub fn gap(ui: &mut Ui<'_>, h: u32) {
    ui.canvas(1, h).pointer_events_none().paint(|_| {});
}
pub fn label(ui: &mut Ui<'_>, name: &str) {
    ui.text(t(name)).w(110).text_color(Color::hex(QUIET));
}
pub fn title(ui: &mut Ui<'_>, name: &str) {
    ui.heading(t(name)).text_size(22);
}
pub fn group(ui: &mut Ui<'_>, text: &str) {
    ui.row().w_fill().items_center().gap(14).children(|ui| {
        ui.heading(t(text))
            .text_size(15)
            .text_color(Color::hex(LETTER));
        rule(ui);
    });
}
fn activate(ui: &mut Ui<'_>, r: Response) -> bool {
    if r.hovered() {
        ui.set_cursor(CursorIcon::Pointer)
    }
    r.clicked() || ui.key_pressed_on(&r, Key::Space) || ui.key_pressed_on(&r, Key::Enter)
}
fn face(
    p: &mut Painter<'_>,
    text: &str,
    pos: (f32, f32),
    width: f32,
    px: f32,
    color: u32,
    bold: bool,
) {
    let font = |n| {
        if bold {
            Font::ui(n).bold()
        } else {
            Font::ui(n)
        }
    };
    let size = px
        .min(px * width / p.measure(font(px), text).max(1.))
        .max(10.);
    p.text(
        font(size),
        (pos.0, pos.1 - size * 0.62),
        text,
        Color::hex(color),
    );
}
fn brand(ui: &mut Ui<'_>) {
    ui.canvas(Sizing::FILL, 64)
        .pointer_events_none()
        .paint(|p| {
            let col = Color::hex(ACTIVE);
            let (x, y) = (25., 31.);
            p.rounded(
                Rect::new(x - 20., y - 20., 40., 40.),
                9.,
                Color::hex(CHOSEN),
            );
            for dx in [-1., 1.] {
                for dy in [-1., 1.] {
                    let tip = (x + 12. * dx, y + 12. * dy);
                    p.line(tip, (x + 5. * dx, tip.1), 1.7, col);
                    p.line(tip, (tip.0, y + 5. * dy), 1.7, col);
                }
            }
            for i in -3..=3 {
                p.line(
                    (x - 4. + i as f32, y + 6.),
                    (x + 4. + i as f32, y - 6.),
                    1.7,
                    col,
                )
            }
            face(p, "瞬影", (55., 30.), 62., 20., LETTER, true);
            face(
                p,
                env!("CARGO_PKG_VERSION"),
                (107., 32.),
                45.,
                11.,
                QUIET,
                false,
            );
        });
}
fn link(ui: &mut Ui<'_>, icon: Icon, text: &str, selected: bool, enabled: bool) -> bool {
    let name = t(text);
    let item = ui
        .canvas(Sizing::FILL, 40)
        .keys(&[Key::Space, Key::Enter])
        .aria_role(cpui::accesskit::Role::Button)
        .aria_label(name);
    let r = item.paint(|p| {
        let (w, h) = p.size();
        let hot = p.response().hovered() && enabled;
        if selected || hot {
            p.rounded(
                Rect::new(0., 0., w, h),
                CORNER,
                Color::hex(if p.response().pressed() {
                    HOVER
                } else if selected {
                    CHOSEN
                } else {
                    FIELD
                }),
            );
        }
        if selected {
            p.rounded(Rect::new(0., 10., 3., h - 20.), 1.5, Color::hex(ACTIVE))
        }
        let col = if !enabled {
            0x73818e
        } else if selected {
            ACTIVE
        } else if hot {
            LETTER
        } else {
            0xb4bfca
        };
        p.icon(icon, Rect::new(13., 11., 18., 18.), Color::hex(col));
        face(
            p,
            name,
            (43., 20.),
            w - 48.,
            14.,
            if selected { LETTER } else { col },
            selected,
        );
    });
    enabled && activate(ui, r)
}
pub fn rail(ui: &mut Ui<'_>, current: Tab, active: bool) -> Option<Choice> {
    let mut next = None;
    ui.container(
        Style::column()
            .w(RAIL as f32)
            .h_fill()
            .bg(Color::hex(SIDE))
            .px(12)
            .py(10)
            .gap(4),
    )
    .children(|ui| {
        brand(ui);
        gap(ui, 7);
        for (tab, ic, label) in [
            (Tab::Desk, Icon::Home, "工作台"),
            (Tab::Library, Icon::History, "截图历史"),
            (Tab::Capture, Icon::Settings, "截图与保存"),
            (Tab::Naming, Icon::FileText, "命名与提示"),
            (Tab::Recognition, Icon::Globe, "识别与语言"),
            (Tab::Keys, Icon::Keyboard, "快捷键"),
        ] {
            if tab == Tab::Capture {
                gap(ui, 9);
                rule(ui);
                gap(ui, 9);
            }
            if link(
                ui,
                ic,
                label,
                current == tab,
                active || (tab == Tab::Desk && current != Tab::Save),
            ) {
                next = Some(Choice::Page(tab))
            }
        }
        ui.spacer();
        if link(ui, Icon::FolderOpen, "打开目录", false, true) {
            next = Some(Choice::Folder)
        }
        rule(ui);
        if link(ui, Icon::Power, "退出瞬影", false, true) {
            next = Some(Choice::Run(Action::Quit))
        }
    });
    next
}
fn task(ui: &mut Ui<'_>, item: Action, label: &str, hotkey: &str, icon: Icon, mode: State) -> bool {
    let enabled = match item {
        Action::Shot => matches!(mode, State::Idle | State::Scroll),
        Action::Film => matches!(mode, State::Idle | State::Recording),
        Action::Ink => matches!(mode, State::Idle | State::Recording),
        _ => mode == State::Idle,
    };
    let primary = item == Action::Shot && enabled;
    let stop = item == Action::Film && mode == State::Recording;
    let name = t(label);
    let chord = hint(hotkey);
    let r = ui
        .canvas(Sizing::FILL, 92)
        .keys(&[Key::Enter, Key::Space])
        .aria_role(cpui::accesskit::Role::Button)
        .aria_label(format!("{name}   {chord}"))
        .paint(|p| {
            let (w, h) = p.size();
            let state = p.response();
            let (top, bottom, tint) = if !enabled {
                (0x1d242e, 0x1d242e, 0x758392)
            } else if primary {
                (0xa1e2d7, 0x7bc8be, INK)
            } else if stop {
                (0x4d343b, 0x39292f, DANGER)
            } else {
                let accent = match item {
                    Action::Film => 0xf2b69d,
                    Action::Paste => 0xa9c9f6,
                    _ => 0xcab9f3,
                };
                (0x2a3441, 0x212935, accent)
            };
            let bounds = Rect::new(0., 0., w, h);
            let stops = [
                cpui::ColorStop::new(Color::hex(top), 0.),
                cpui::ColorStop::new(Color::hex(bottom), 1.),
            ];
            p.fill_gradient(
                bounds,
                PANEL_RADIUS,
                cpui::GradientShape::Linear(150.),
                &stops,
            );
            if enabled && (state.pressed() || state.hovered()) {
                let wash = if state.pressed() {
                    Color::hex(0).alpha(0.12)
                } else {
                    Color::hex(0xffffff).alpha(0.065)
                };
                p.rounded(bounds, PANEL_RADIUS, wash);
            }
            let ink = if primary {
                INK
            } else if enabled {
                LETTER
            } else {
                tint
            };
            let tint = Color::hex(tint);
            p.rounded(
                Rect::new(12., 12., 32., 32.),
                7.,
                tint.alpha(if primary { 0.09 } else { 0.12 }),
            );
            p.icon(icon, Rect::new(18., 18., 20., 20.), tint);
            face(p, name, (54., 28.), w - 61., 16., ink, true);
            let size = if cfg!(target_os = "macos") { 14. } else { 12. };
            let width = (p.measure(Font::ui(size), &chord) + 16.)
                .ceil()
                .min(w - 24.);
            let key_color = if primary { INK } else { 0xc4d0df };
            p.rounded(
                Rect::new(12., h - 34., width, 22.),
                4.,
                Color::hex(if primary { INK } else { 0x070d14 }).alpha(if primary {
                    0.09
                } else {
                    0.36
                }),
            );
            face(
                p,
                &chord,
                (20., h - 23.),
                width - 16.,
                size,
                if enabled { key_color } else { ink },
                false,
            );
        });
    if enabled && r.hovered() {
        ui.tooltip(&r, format!("{name}    {chord}"))
    }
    enabled && activate(ui, r)
}
pub fn status(ui: &mut Ui<'_>, text: &str, state: State) {
    let text = t(text);
    let response = ui.canvas(Sizing::FILL, 30).aria_label(text).paint(|p| {
        let w = p.size().0;
        let col = match state {
            State::Recording => DANGER,
            State::Idle => SUCCESS,
            _ => ACTIVE,
        };
        p.rounded(Rect::new(0., 8., 14., 14.), 7., Color::hex(col).alpha(0.14));
        p.rounded(Rect::new(4., 12., 6., 6.), 3., Color::hex(col));
        let font = Font::ui(12.5);
        let mut s = text.to_string();
        if p.measure(font, &s) > w - 23. {
            let a: String = text.chars().take(9).collect();
            let b: String = text
                .chars()
                .rev()
                .take(35)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            s = format!("{a}…{b}");
        }
        face(p, &s, (21., 15.), w - 24., 12.5, QUIET, false);
    });
    if text.chars().count() > 30 {
        ui.tooltip(&response, text)
    }
}
// Keep a generous hit target around the narrow slider. The
// numerical value is exposed to accessibility and arrow keys change one unit.
pub fn level(
    ui: &mut Ui<'_>,
    name: &str,
    value: u32,
    range: std::ops::RangeInclusive<u32>,
    enabled: bool,
) -> u32 {
    let pointer = ui.pointer();
    slider(ui, name, value, range, enabled, None, pointer)
}
pub fn slider(
    ui: &mut Ui<'_>,
    name: &str,
    value: u32,
    range: std::ops::RangeInclusive<u32>,
    enabled: bool,
    press: Option<(f32, f32)>,
    pointer: Option<(f32, f32)>,
) -> u32 {
    let (min, limit) = range.into_inner();
    let accent = Color::hex(if enabled { ACTIVE } else { QUIET });
    let track = ui
        .canvas(Sizing::FILL, 30)
        .keys(&[
            Key::Home,
            Key::End,
            Key::Left,
            Key::Right,
            Key::Up,
            Key::Down,
        ])
        .aria_role(cpui::accesskit::Role::Slider)
        .aria_label(t(name))
        .aria_range(value as f64, min as f64, limit as f64)
        .aria_value(value)
        .paint(|p| {
            let (w, _) = p.size();
            let span = (w - 14.).max(1.);
            let x = (value.saturating_sub(min) as f32 / (limit - min) as f32 * span).round();
            p.rounded(Rect::new(7., 13., span, 4.), 2., Color::hex(BAR_EDGE));
            if x > 0. {
                p.rounded(Rect::new(7., 13., x, 4.), 2., accent);
            }
            let ink = if p.response().pressed() || p.response().hovered() {
                LETTER
            } else if enabled {
                ACTIVE
            } else {
                QUIET
            };
            p.rounded(Rect::new(x, 8., 14., 14.), 7., Color::hex(ink));
            p.rounded(Rect::new(x + 4.5, 12.5, 5., 5.), 2.5, Color::hex(INK));
        });
    if !enabled {
        return value;
    }
    let mut next = value;
    if track.hovered() {
        ui.set_cursor(CursorIcon::Pointer)
    }
    if (track.pressed() || track.released() || press.is_some_and(|p| hit(track.rect(), p)))
        && let Some((x, _)) = pointer
    {
        let r = track.rect();
        let ratio = ((x - r.x - 7.) / (r.w - 14.).max(1.)).clamp(0., 1.);
        next = min + (ratio * (limit - min) as f32).round() as u32;
    }
    if ui.key_pressed_on(&track, Key::Home) {
        next = min
    }
    if ui.key_pressed_on(&track, Key::End) {
        next = limit
    }
    if ui.key_pressed_on(&track, Key::Left) || ui.key_pressed_on(&track, Key::Down) {
        next = next.saturating_sub(1)
    }
    if ui.key_pressed_on(&track, Key::Right) || ui.key_pressed_on(&track, Key::Up) {
        next += 1
    }
    next = next.clamp(min, limit);
    if next != value {
        ui.request_repaint()
    }
    next
}
pub fn segment(ui: &mut Ui<'_>, label: &str, selected: bool) -> bool {
    let b = ui.button(t(label)).small();
    (if selected { b.primary() } else { b }).clicked()
}
impl Panel {
    pub fn dashboard(
        &self,
        ui: &mut Ui<'_>,
        p: &mut Settings,
        state: State,
        pins: usize,
        message: &str,
    ) -> Option<Choice> {
        let mut result = None;
        let idle = state == State::Idle;
        let film = state == State::Recording;
        ui.container(Style::column().p(PAD as f32).w_fill().h_fill().gap(11))
            .children(|ui| {
                ui.row()
                    .items_center()
                    .w_fill()
                    .gap(6)
                    .h(32)
                    .children(|ui| {
                        title(ui, "快速操作");
                        ui.spacer();
                        if self.needs_access {
                            if ui
                                .button(t("授权录屏"))
                                .icon(Icon::Monitor)
                                .small()
                                .primary()
                                .clicked()
                            {
                                result = Some(Choice::Authorize)
                            }
                        } else if pins > 0 {
                            ui.text(format!("{pins} 张贴图")).muted();
                            if ui.button(t("贴图穿透")).small().ghost().clicked() {
                                result = Some(Choice::Run(Action::Pass))
                            }
                            if ui.button(t("清空贴图")).small().ghost().clicked() {
                                result = Some(Choice::Run(Action::ClosePins))
                            }
                        } else {
                            let format = if p.png { "PNG" } else { "JPEG" };
                            ui.container(
                                Style::row()
                                    .items_center()
                                    .gap(8)
                                    .px(10)
                                    .py(5)
                                    .rounded(5)
                                    .bg(Color::hex(FIELD)),
                            )
                            .children(|ui| {
                                ui.text(format).text_color(Color::hex(QUIET)).text_size(12);
                                if p.hdr {
                                    ui.text("HDR").text_color(Color::hex(ACTIVE)).text_size(12);
                                }
                            });
                        }
                    });
                ui.row().w_fill().gap(9).children(|ui| {
                    let k = &p.hotkeys;
                    for (action, label, keys, icon) in [
                        (
                            Action::Shot,
                            if state == State::Scroll {
                                "完成拼接"
                            } else {
                                "截图"
                            },
                            &k.capture,
                            Icon::Crop,
                        ),
                        (
                            Action::Film,
                            if film { "停止录制" } else { "录屏" },
                            &k.record,
                            if film { Icon::Stop } else { Icon::Video },
                        ),
                        (Action::Paste, "贴图", &k.pin_clipboard, Icon::Pin),
                        (
                            Action::Ink,
                            if film {
                                "标注工具栏"
                            } else {
                                "屏幕标注"
                            },
                            if film { &k.record_ink } else { &k.screen_ink },
                            Icon::PenTool,
                        ),
                    ] {
                        if task(ui, action, label, keys, icon, state) {
                            result = Some(Choice::Run(action))
                        }
                    }
                });
                gap(ui, 2);
                group(ui, "录制选项");
                let rec = &mut p.recording;
                ui.container(
                    Style::column()
                        .w_fill()
                        .gap(10)
                        .px(16)
                        .py(14)
                        .rounded(PANEL_RADIUS)
                        .bg(Color::hex(0x1c232d))
                        .border(1, Color::hex(0x2a3440)),
                )
                .disabled(!idle)
                .children(|ui| {
                    ui.row()
                        .items_center()
                        .gap(6)
                        .w_fill()
                        .h(36)
                        .children(|ui| {
                            label(ui, "录制格式");
                            for (fmt, txt) in [
                                (RecordingFormat::Mp4, "MP4"),
                                (RecordingFormat::Gif, "GIF"),
                                (RecordingFormat::Avif, "AVIF"),
                            ] {
                                let b = ui.button(txt).w(68);
                                if (if rec.format == fmt { b.primary() } else { b }).clicked() {
                                    rec.format = fmt
                                }
                            }
                            ui.spacer();
                            if rec.format != RecordingFormat::Gif {
                                ui.checkbox(&mut rec.hdr, t("保留 HDR"));
                            } else {
                                ui.text(t("SDR 动图")).muted();
                            }
                        });
                    ui.row()
                        .items_center()
                        .w_fill()
                        .gap(6)
                        .h(36)
                        .children(|ui| {
                            label(ui, "帧率");
                            let mut fps = rec.rate();
                            let list = [10, 15, 20, 24, 25, 30, 50, 60];
                            let mut all: Vec<_> =
                                list.into_iter().map(|v| (v, format!("{v} fps"))).collect();
                            if !list.contains(&fps) {
                                all.push((fps, format!("{fps} fps")))
                            }
                            if ui.combobox(&mut fps, &all).w(108).changed() {
                                rec.set_rate(fps)
                            }
                            rec.set_rate(level(ui, "帧率", fps, 1..=60, idle));
                        });
                    ui.row()
                        .items_center()
                        .w_fill()
                        .gap(6)
                        .h(36)
                        .children(|ui| {
                            label(ui, "质量");
                            ui.text(format!("{} %", rec.quality))
                                .w(108)
                                .text_color(Color::hex(ACTIVE));
                            rec.quality =
                                level(ui, "质量", rec.quality as u32, 1..=100, idle) as u8;
                        });
                    ui.row()
                        .items_center()
                        .w_fill()
                        .gap(6)
                        .h(36)
                        .children(|ui| {
                            label(ui, "声音");
                            if rec.format == RecordingFormat::Mp4 {
                                ui.row().w(150).items_center().children(|ui| {
                                    ui.checkbox(&mut rec.system_audio, t("系统声音"));
                                });
                                ui.checkbox(&mut rec.microphone, t("麦克风"));
                            } else {
                                ui.text(t("动态图片不含声音")).muted();
                            }
                        });
                    ui.row()
                        .items_center()
                        .w_fill()
                        .gap(6)
                        .h(36)
                        .children(|ui| {
                            label(ui, "鼠标指针");
                            ui.row().w(150).items_center().children(|ui| {
                                ui.checkbox(&mut p.capture_cursor, t("截图时包含"));
                            });
                            ui.checkbox(&mut rec.cursor, t("录屏时包含"));
                        });
                });
                ui.spacer();
                rule(ui);
                status(ui, message, state);
            });
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_use_system_names() {
        assert_eq!(
            hint("CmdOrCtrl+Shift+P"),
            if cfg!(target_os = "macos") {
                "⌘⇧P"
            } else {
                "Ctrl+Shift+P"
            }
        );
        assert_eq!(
            hint("Option+A"),
            if cfg!(target_os = "macos") {
                "⌥A"
            } else {
                "Alt+A"
            }
        );
    }
}

#[cfg(test)]
mod keyboard_checks {
    use super::*;
    use cpui::{App, Context, Offscreen};
    struct Form {
        value: u32,
        enabled: bool,
    }
    impl App for Form {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.value = level(ui, "画质", self.value, 1..=100, self.enabled)
        }
    }
    #[test]
    fn slider_obeys_bounds_and_keyboard() {
        let mut app = Form {
            value: 99,
            enabled: true,
        };
        let mut ctx = Context::new(crate::studio::theme());
        let mut off = Offscreen::new(260., 44., 1.5).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut off, &mut app);
        }
        ctx.input.pointer = Some((130., 14.));
        ctx.input.pressed = true;
        ctx.input.down = true;
        ctx.frame(&mut off, &mut app);
        ctx.input.released = true;
        ctx.input.down = false;
        ctx.frame(&mut off, &mut app);
        assert!((47..54).contains(&app.value));
        for (key, value) in [
            (Key::End, 100),
            (Key::Right, 100),
            (Key::Left, 99),
            (Key::Home, 1),
        ] {
            ctx.input.push_key(key);
            ctx.frame(&mut off, &mut app);
            assert_eq!(app.value, value);
        }
        app.enabled = false;
        ctx.input.push_key(Key::End);
        ctx.frame(&mut off, &mut app);
        assert_eq!(app.value, 1);
    }
}
