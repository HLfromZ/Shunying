//! Color tools share the channel selected in the existing properties row.
//! Frozen images are sampled before the selection mask or SDR preview is applied.
use super::{mixer::Mixer, *};
use crate::{
    desktop::Screen,
    editor::P,
    scene::{self, Area, Scene},
};
use cpui::Key;
use std::{sync::mpsc, time::Duration};

pub(super) enum Mode {
    Mix(Mixer),
    Sample {
        cursor: Option<P>,
        pending: Option<mpsc::Receiver<Option<u32>>>,
        failed: bool,
    },
}

pub(super) enum Outcome {
    Stay,
    Apply(u32),
    Cancel,
}

fn sample(image: &Scene, x: u32, y: u32) -> Option<u32> {
    if x >= image.w || y >= image.h {
        return None;
    }
    let pixel = *image
        .pixels
        .get(y as usize * image.w as usize + x as usize)?;
    if pixel == scene::GAP {
        return None;
    }
    // Colors and HDR intensity are independent settings. Preserve channel ratios.
    let peak = scene::peak(pixel).max(1.);
    let [r, g, b] = pixel.map(|v| scene::srgb(v / peak));
    Some(u32::from_be_bytes([0, r, g, b]))
}

fn coord(ed: &Editor, p: P) -> Option<(u32, u32)> {
    if !hit(ed.image_rect(), p) {
        return None;
    }
    let (x, y) = ed.source_point(p);
    let (x, y) = (x.floor() as u32, y.floor() as u32);
    (x < ed.base.w && y < ed.base.h).then_some((x, y))
}

fn buttons(r: Rect) -> [Rect; 2] {
    [
        Rect::new(r.x + 482., r.y + 92., 72., 28.),
        Rect::new(r.x + 560., r.y + 92., 84., 28.),
    ]
}

fn magnifier(c: &mut Canvas, ed: &Editor, p: P) {
    let Some((x, y)) = coord(ed, p) else { return };
    let place = |a: f32, n: f32, len: f32| {
        if a + n + 20. <= len {
            a + 18.
        } else {
            (a - n - 18.).max(1.)
        }
    };
    let r = Rect::new(
        place(p.0, 120., c.clip.w),
        place(p.1, 158., c.clip.h),
        120.,
        158.,
    );
    c.f.shadow(r, CORNER, 6., 2., Color::hex(0).alpha(0.26), None);
    c.button(r, BG);
    let (l, t) = (r.x + 6., r.y + 6.);
    for j in 0..9u32 {
        for i in 0..9u32 {
            let a = (x + i).wrapping_sub(4);
            let b = (y + j).wrapping_sub(4);
            let rgb = sample(&ed.base, a, b).unwrap_or(if (i + j).is_multiple_of(2) {
                FIELD
            } else {
                EDGE
            });
            c.tile(
                Rect::new(l + i as f32 * 12., t + j as f32 * 12., 12., 12.),
                rgb,
            );
        }
    }
    for i in 1..9 {
        let d = i as f32 * 12.;
        let line = Color::hex(0).alpha(0.17);
        c.f.rect(Rect::new(l + d, t, 0.7, 108.), line);
        c.f.rect(Rect::new(l, t + d, 108., 0.7), line);
    }
    for (d, color) in [(0., INK), (1., 0xffffff), (2., INK)] {
        c.outline(
            Rect::new(l + 46. + d, t + 46. + d, 16. - d * 2., 16. - d * 2.),
            color,
        )
    }
    if let Some(rgb) = sample(&ed.base, x, y) {
        c.button(Rect::new(l + 2., t + 115., 22., 23.), rgb);
        c.center(
            Rect::new(l + 27., t + 113., 81., 27.),
            &format!("#{rgb:06X}"),
            14.,
            LETTER,
        );
    } else {
        c.center(Rect::new(l, t + 113., 108., 27.), "无像素", 13., QUIET);
    }
}

impl Palette {
    pub fn sampling(&self) -> bool {
        matches!(self.mode, Some(Mode::Sample { .. }))
    }
    pub fn choosing(&self) -> bool {
        self.mode.is_some()
    }

    pub fn cancel_color(&mut self, ed: &mut Editor) {
        if self.mode.take().is_some() {
            self.hot = None;
            self.pressed = None;
            self.press_position = None;
            ed.touch();
        }
    }
    fn channel_name(&self, ed: &Editor) -> &'static str {
        match self.channel {
            ColorSlot::Stroke => "主色",
            ColorSlot::Fill if ed.tool.entry() => "底色",
            ColorSlot::Fill => "填充色",
            ColorSlot::Outline => "描边色",
        }
    }
    pub(super) fn draw_openers(&self, c: &mut Canvas, r: Rect) {
        for (i, b) in buttons(r).into_iter().enumerate() {
            let (icon, text) = if i == 0 {
                (Icon::Pipette, "取色")
            } else {
                (Icon::Palette, "调色盘")
            };
            let hovering = self.opener == Some(i);
            c.button(b, if hovering { HOVER } else { FIELD });
            c.symbol(icon, b.x + 15., b.y + 14., 16., ACTIVE);
            c.center(Rect::new(b.x + 26., b.y, b.w - 30., b.h), text, 13., LETTER);
        }
    }
    pub(super) fn open_color(
        &mut self,
        ed: &mut Editor,
        ui: &mut Ui<'_>,
        r: Rect,
        p: Option<P>,
    ) -> bool {
        let hover = p.and_then(|q| buttons(r).into_iter().position(|a| hit(a, q)));
        if self.opener != hover {
            self.opener = hover;
            ed.touch();
        }
        let Some(i) = hover else { return false };
        ui.set_cursor(CursorIcon::Pointer);
        if !ui.input().released || !self.press_position.is_some_and(|q| hit(buttons(r)[i], q)) {
            return false;
        }
        let rgb = self
            .field
            .as_deref()
            .and_then(hex)
            .unwrap_or_else(|| self.colour(ed));
        self.mode = Some(if i == 0 {
            Mode::Sample {
                cursor: p,
                pending: None,
                failed: false,
            }
        } else {
            Mode::Mix(Mixer::new(self.colour(ed), rgb))
        });
        self.hot = None;
        self.pressed = None;
        self.press_position = None;
        self.opener = None;
        self.typing = false;
        self.typing_text = false;
        ui.clear_focus();
        ui.request_repaint();
        ed.touch();
        true
    }
    pub(super) fn draw_chooser(&self, c: &mut Canvas, ed: &Editor, r: Rect) -> bool {
        let Some(mode) = &self.mode else { return false };
        if let Mode::Sample { cursor, .. } = mode
            && !ed.live
        {
            if let Some(p) = cursor {
                magnifier(c, ed, *p)
            }
            return true;
        }
        c.f.rounded(r, PANEL_RADIUS, Color::hex(BG));
        c.f.stroke_rounded(
            r,
            PANEL_RADIUS,
            cpui_render::StrokeStyle::new(1.),
            Color::hex(BAR_EDGE),
            c.clip,
        );
        match mode {
            Mode::Mix(m) => m.draw(c, r, self.channel_name(ed)),
            Mode::Sample {
                pending, failed, ..
            } => {
                let mid = r.y + r.h / 2.;
                c.symbol(Icon::Pipette, r.x + 37., mid, 24., ACTIVE);
                let text = if *failed {
                    "取色失败，点击重试"
                } else if pending.is_some() {
                    "正在取色…"
                } else {
                    "点击标注区域取色"
                };
                c.center(
                    Rect::new(r.x + 64., mid - 16., 360., 32.),
                    text,
                    15.,
                    LETTER,
                );
                let b = Rect::new(r.x + r.w - 145., mid - 16., 116., 32.);
                c.button(b, FIELD);
                c.center(
                    b,
                    &format!("{}   Esc", crate::locale::t("取消")),
                    14.,
                    LETTER,
                );
            }
        }
        true
    }
    fn finish_color(&mut self, ed: &mut Editor, ui: &mut Ui<'_>, out: Outcome) {
        if let Outcome::Apply(rgb) = out {
            self.assign(ed, rgb)
        }
        if !matches!(out, Outcome::Stay) {
            self.cancel_color(ed);
            ui.clear_focus();
            ui.request_repaint();
            ui.waker().wake();
        }
    }

    pub fn color_input(&mut self, ed: &mut Editor, ui: &mut Ui<'_>, p: Option<P>) {
        let Some(r) = self.bounds else { return };
        let Some(mode) = &mut self.mode else { return };
        let out = if ui.take_key(Key::Escape) || ui.input().secondary {
            Outcome::Cancel
        } else {
            match mode {
                Mode::Mix(m) => m.input(ui, ed, r, p),
                Mode::Sample { .. } if ed.live => {
                    ui.set_cursor(CursorIcon::Pointer);
                    if ui.input().released {
                        Outcome::Cancel
                    } else {
                        Outcome::Stay
                    }
                }
                Mode::Sample { cursor, .. } => {
                    ui.set_cursor(CursorIcon::Crosshair);
                    if *cursor != p {
                        *cursor = p;
                        ed.touch()
                    }
                    if ui.input().released || ui.take_key(Key::Enter) {
                        p.and_then(|q| coord(ed, q))
                            .and_then(|(x, y)| sample(&ed.base, x, y))
                            .map_or(Outcome::Stay, Outcome::Apply)
                    } else {
                        Outcome::Stay
                    }
                }
            }
        };
        self.finish_color(ed, ui, out);
    }

    // A live sheet has no frozen base. Request just the selected point on a
    // worker. Cancellation drops its receiver, so a late answer is harmless.
    pub fn live_color(
        &mut self,
        ed: &mut Editor,
        ui: &mut Ui<'_>,
        p: Option<P>,
        screen: Screen,
        area: Area,
    ) {
        if ui.take_key(Key::Escape) || ui.input().secondary {
            self.finish_color(ed, ui, Outcome::Cancel);
            return;
        }
        let (pending, failed) = match &mut self.mode {
            Some(Mode::Sample {
                pending, failed, ..
            }) => (pending, failed),
            Some(Mode::Mix(m)) => {
                let out = if ui.input().pressed {
                    Outcome::Cancel
                } else {
                    m.keyboard(ui, ed)
                };
                self.finish_color(ed, ui, out);
                return;
            }
            None => return,
        };
        ui.set_cursor(CursorIcon::Crosshair);
        if let Some(rx) = pending {
            match rx.try_recv() {
                Ok(Some(rgb)) => self.finish_color(ed, ui, Outcome::Apply(rgb)),
                Err(mpsc::TryRecvError::Empty) => {
                    ui.request_repaint_after(Duration::from_millis(16))
                }
                _ => {
                    *pending = None;
                    *failed = true;
                    ed.touch();
                    ui.waker().wake();
                }
            }
        } else if ui.input().released
            && let Some((x, y)) = p.and_then(|q| coord(ed, q))
        {
            let pixel = Area {
                x: area.x + x,
                y: area.y + y,
                w: 1,
                h: 1,
            };
            let (tx, rx) = mpsc::sync_channel(1);
            *failed = false;
            *pending = Some(rx);
            std::thread::spawn(move || {
                let color = screen
                    .freeze_area(false, pixel)
                    .ok()
                    .and_then(|s| sample(&s, 0, 0));
                let _ = tx.send(color);
            });
            ed.touch();
            ui.request_repaint_after(Duration::from_millis(16));
            ui.waker().wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::{App, Context, Frame, Offscreen, Sizing};
    use std::sync::Arc;

    #[test]
    fn samples_source_before_preview_and_skips_gaps() {
        let base = Scene {
            w: 2,
            h: 2,
            pixels: vec![[3., 1.5, 0.], scene::GAP, [0.; 3], [1.; 3]],
        };
        assert_eq!(sample(&base, 0, 0), Some(0xffbc00));
        assert_eq!(sample(&base, 1, 0), None);
        assert_eq!(sample(&base, 0, 1), Some(0));
        assert_eq!(sample(&base, 1, 1), Some(0xffffff));
        assert_eq!(sample(&base, 2, 0), None);
        let mut ed = Editor::new(Arc::new(base), 0.5);
        ed.offset = (33., -12.);
        ed.zoom = 1.25;
        assert_eq!(coord(&ed, (34.6, -11.)), Some((1, 0)));
        assert_eq!(coord(&ed, (32.5, -11.)), None);
    }

    struct TestBar(Palette, Editor);
    impl App for TestBar {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let p = ui.pointer();
            self.0.input(&mut self.1, ui, p, None, false);
            ui.custom_area(1, Sizing::FILL, Sizing::FILL);
        }
        fn paint(&mut self, _: u32, f: &mut Frame<'_>, clip: Rect) {
            self.0.draw(&mut Canvas { f, clip }, &self.1, false, false);
        }
    }
    fn click(app: &mut TestBar, ctx: &mut Context, off: &mut Offscreen, p: P) {
        ctx.input.pointer = Some(p);
        ctx.input.down = true;
        ctx.input.pressed = true;
        ctx.frame(off, app);
        ctx.input.down = false;
        ctx.input.released = true;
        ctx.frame(off, app);
        ctx.frame(off, app);
    }
    #[test]
    fn draft_cancel_apply_and_sample_from_the_document() {
        for scale in [1., 1.5, 2.] {
            let mut editor = Editor::new(
                Arc::new(Scene {
                    w: 800,
                    h: 500,
                    pixels: vec![[0., 1., 0.]; 400000],
                }),
                1.,
            );
            editor.all();
            editor.choose(Tool::Box);
            editor.style.brightness = 200;
            editor.style.fill = true;
            let mut app = TestBar(
                Palette {
                    anchor: Some((14., 180.)),
                    ..Default::default()
                },
                editor,
            );
            let mut ctx = Context::new(crate::studio::theme());
            let mut off = Offscreen::new(800., 500., scale).unwrap();
            for _ in 0..4 {
                ctx.frame(&mut off, &mut app);
            }
            let initial = app.1.style.clone();
            click(&mut app, &mut ctx, &mut off, (612., 285.));
            assert!(app.0.choosing());
            click(&mut app, &mut ctx, &mut off, (57., 298.));
            assert!(app.1.recent().is_empty());
            ctx.input.push_key(Key::Escape);
            ctx.frame(&mut off, &mut app);
            assert_eq!(initial, app.1.style);
            assert!(!app.0.choosing());
            app.0.channel = ColorSlot::Fill;
            click(&mut app, &mut ctx, &mut off, (612., 285.));
            click(&mut app, &mut ctx, &mut off, (57., 298.));
            click(&mut app, &mut ctx, &mut off, (624., 360.));
            assert_ne!(app.1.style.inside, initial.inside);
            assert_eq!(app.1.recent(), &[app.1.style.inside]);
            assert_eq!(app.1.style.stroke, initial.stroke);
            click(&mut app, &mut ctx, &mut off, (523., 285.));
            assert!(app.0.sampling());
            click(&mut app, &mut ctx, &mut off, (45., 56.));
            assert_eq!(app.1.style.inside, 0x00ff00);
            assert_eq!(app.1.style.brightness, 200);
            assert_eq!(app.1.recent().len(), 2);
            assert_eq!(app.1.recent()[0], 0x00ff00);
            assert!(!app.0.choosing());
            click(&mut app, &mut ctx, &mut off, (612., 285.));
            click(&mut app, &mut ctx, &mut off, (488., 247.));
            let before = app.1.style.inside;
            ctx.input.push_key(Key::Right);
            ctx.frame(&mut off, &mut app);
            assert_eq!(app.1.style.inside, before);
            ctx.input.push_key(Key::Enter);
            ctx.frame(&mut off, &mut app);
            assert_eq!(app.1.style.inside, 0x81ff00);
            assert_eq!(app.1.recent().len(), 3);
            let mut reopened = Editor::new(app.1.base.clone(), 1.);
            reopened.apply_preferences(&app.1.changed_preferences().unwrap());
            reopened.choose(Tool::Box);
            assert_eq!(reopened.style.inside, 0x81ff00);
        }
    }
}
