use crate::{
    desktop::Screen,
    platform::{self, Target},
    scene::Area,
};
use cpui::{Key, Ui};
use cpui_render::{Color, Font, Frame, Rect};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
fn covers(a: Area, x: u32, y: u32) -> bool {
    x >= a.x && y >= a.y && x < a.x + a.w && y < a.y + a.h
}
fn includes(a: Area, b: Area) -> bool {
    a.x <= b.x && a.y <= b.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h
}
// A trackpad or a smooth-scrolling mouse can split one gesture across many events.
// Consume one level per smooth gesture and allow an immediate reversal.
#[derive(Default)]
struct Wheel {
    sum: f32,
    last: Option<Instant>,
    direction: i32,
    stepped: bool,
}
impl Wheel {
    fn step(&mut self, delta: f32, notch: bool, began: bool, now: Instant) -> i32 {
        let direction = delta.signum() as i32;
        if notch {
            *self = Self::default();
            return direction;
        }
        let idle = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) > Duration::from_millis(110));
        if began || idle || self.direction != direction {
            self.sum = 0.;
            self.stepped = false;
        }
        self.direction = direction;
        self.last = Some(now);
        if self.stepped {
            return 0;
        }
        self.sum += delta.abs();
        if self.sum < 22. {
            return 0;
        }
        self.sum = 0.;
        self.stepped = true;
        direction
    }
}
pub struct Picker {
    screen: Screen,
    stack: Vec<(Target, Area)>,
    levels: Vec<Area>,
    index: usize,
    chosen: Option<Area>,
    root: Option<Target>,
    pointer: Option<(i32, i32)>,
    down: Option<((f32, f32), Area)>,
    changed: Instant,
    waiting: Option<mpsc::Receiver<Vec<Target>>>,
    resolved: bool,
    wheel: Wheel,
}
impl Picker {
    pub fn new(s: Screen, windows: &[Target]) -> Self {
        let stack = windows
            .iter()
            .copied()
            .filter_map(|w| w.area(s).map(|a| (w, a)))
            .collect();
        Self {
            screen: s,
            stack,
            levels: vec![],
            index: 0,
            chosen: None,
            root: None,
            pointer: None,
            down: None,
            changed: Instant::now(),
            waiting: None,
            resolved: false,
            wheel: Wheel::default(),
        }
    }
    pub fn window(&self, crop: Area) -> Option<u32> {
        self.stack
            .iter()
            .find(|(_, a)| includes(*a, crop))
            .map(|(w, _)| w.handle as u32)
    }
    fn visible(&self) -> (Option<Area>, usize, usize) {
        (
            self.levels.get(self.index).copied(),
            self.index,
            self.levels.len(),
        )
    }
    fn restore_choice(&mut self) {
        let position = self
            .chosen
            .and_then(|a| self.levels.iter().position(|v| *v == a));
        if position.is_none() {
            self.chosen = None;
        }
        self.index = position.unwrap_or(0);
    }
    fn move_to(&mut self, point: (i32, i32), x: u32, y: u32) {
        if self.pointer == Some(point) {
            return;
        }
        let top = self.stack.iter().find(|(_, a)| covers(*a, x, y)).copied();
        let window = top.map(|t| t.0);
        let same =
            self.pointer.is_some() && self.root.map(|w| w.handle) == window.map(|w| w.handle);
        self.pointer = Some(point);
        self.root = window;
        self.changed = Instant::now();
        self.resolved = false;
        // Keep the last confirmed subview while the pointer is still over it.
        // A late accessibility reply must never jump to an unrelated window.
        if same {
            self.levels.retain(|a| covers(*a, x, y));
        } else {
            self.levels.clear();
            self.wheel.sum = 0.;
        }
        if !same || self.chosen.is_some_and(|a| !covers(a, x, y)) {
            self.chosen = None;
        }
        if self.levels.is_empty() {
            self.levels.push(Area::all(self.screen.w, self.screen.h))
        }
        self.add_controls(std::iter::empty(), x, y);
    }
    fn merge(&mut self, targets: Vec<Target>, x: u32, y: u32) {
        self.levels.clear();
        self.add_controls(targets.into_iter(), x, y)
    }
    fn add_controls(&mut self, targets: impl Iterator<Item = Target>, x: u32, y: u32) {
        let Some(win) = self.root else {
            self.restore_choice();
            return;
        };
        let Some(root) = win.area(self.screen) else {
            return;
        };
        // Win32 controls are available immediately. Supplement them with
        // accessibility-only elements after the background query completes.
        #[cfg(windows)]
        let targets = targets.chain(platform::native_controls(win, self.pointer.unwrap()));
        for target in targets {
            if let Some(a) = target.area(self.screen)
                && includes(root, a)
                && covers(a, x, y)
            {
                self.levels.push(a)
            }
        }
        if !self.levels.contains(&root) {
            self.levels.push(root)
        }
        let screen = Area::all(self.screen.w, self.screen.h);
        if !self.levels.contains(&screen) {
            self.levels.push(screen)
        }
        self.levels.sort_by_key(|a| u64::from(a.w) * u64::from(a.h));
        self.levels.dedup();
        self.restore_choice()
    }
    fn select(&mut self, index: usize) {
        self.index = index;
        self.chosen = self.levels.get(index).copied();
    }
    pub fn update(&mut self, ui: &mut Ui<'_>, pos: Option<(f32, f32)>) -> bool {
        let Some(p) = pos else { return false };
        let point = platform::global(self.screen, p);
        let (x, y) = (
            (p.0 * self.screen.scale) as u32,
            (p.1 * self.screen.scale) as u32,
        );
        let before = self.visible();
        self.move_to(point, x, y);
        if let Some(rx) = &self.waiting {
            match rx.try_recv() {
                Ok(levels) => {
                    self.waiting = None;
                    if self.resolved {
                        self.merge(levels, x, y);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.waiting = None,
                _ => {}
            }
        }
        if !self.resolved
            && let Some(win) = self.root
            // A lookup in our own process can hit the newly opened canvas.
            && win.pid != std::process::id()
        {
            let settle = Duration::from_millis(40);
            let delay = settle.saturating_sub(self.changed.elapsed());
            if !delay.is_zero() {
                ui.request_repaint_after(delay)
            } else if self.waiting.is_none() {
                let (tx, rx) = mpsc::sync_channel(1);
                let wake = ui.waker();
                std::thread::spawn(move || {
                    let started = Instant::now();
                    let targets = platform::children(win, point);
                    if std::env::var_os("SHUNYING_INPUT_TRACE").is_some() {
                        crate::studio::trace(format!(
                            "children={} query_ms={}",
                            targets.len(),
                            started.elapsed().as_millis()
                        ));
                    }
                    let _ = tx.send(targets);
                    wake.wake();
                });
                self.waiting = Some(rx);
                self.resolved = true;
            }
        }
        if self.waiting.is_some() {
            ui.request_repaint_after(Duration::from_millis(35))
        }
        if ui.take_key(Key::Tab) {
            self.select((self.index + 1) % self.levels.len());
        }
        let delta = ui.input().scroll;
        if delta != 0. {
            let step = self.wheel.step(
                delta,
                ui.input().scroll_notches,
                ui.input().scroll_began,
                Instant::now(),
            );
            if step != 0 {
                let index =
                    (self.index as i32 + step).clamp(0, self.levels.len() as i32 - 1) as usize;
                self.select(index);
            }
        }
        if ui.input().pressed {
            self.down = self.levels.get(self.index).copied().map(|a| (p, a))
        }
        let redraw = before != self.visible();
        if redraw && std::env::var_os("SHUNYING_INPUT_TRACE").is_some() {
            crate::studio::trace(format!(
                "screen={} at={:?} target={:?} index={} choices={:?}",
                self.screen.id,
                point,
                self.root.map(|w| w.handle),
                self.index,
                self.levels
            ));
        }
        redraw
    }
    pub fn released(&mut self, p: (f32, f32)) -> Option<Area> {
        self.down
            .take()
            .filter(|(q, _)| (q.0 - p.0).hypot(q.1 - p.1) < 4.)
            .map(|(_, a)| a)
    }
    pub fn paint(&self, f: &mut Frame<'_>, clip: Rect, record: bool) {
        let Some(&a) = self.levels.get(self.index) else {
            return;
        };
        let k = 1. / self.screen.scale;
        let r = Rect::new(
            a.x as f32 * k,
            a.y as f32 * k,
            a.w as f32 * k,
            a.h as f32 * k,
        );
        let col = Color::hex(if record {
            crate::shell::DANGER
        } else {
            crate::chrome::ACTIVE
        });
        for band in [
            Rect::new(r.x, r.y, r.w, 1.5),
            Rect::new(r.x, r.y + r.h - 1.5, r.w, 1.5),
            Rect::new(r.x, r.y, 1.5, r.h),
            Rect::new(r.x + r.w - 1.5, r.y, 1.5, r.h),
        ] {
            f.rect(band, col)
        }
        let mode = if record { "录屏" } else { "截图" };
        let badge = format!("{}  ·  {} × {}", crate::locale::t(mode), a.w, a.h);
        let level = if self.levels.len() > 1 {
            format!("滚轮 / Tab   {} / {}", self.index + 1, self.levels.len())
        } else {
            "F 全屏".to_owned()
        };
        let left = f.measure(Font::ui(12.).bold(), &badge) + 24.;
        let width = left + f.measure(Font::ui(12.), &level) + 24.;
        let x = r.x.min((clip.w - width - 6.).max(0.)).max(5.);
        let y = if r.y > 35. { r.y - 32. } else { r.y + 6. };
        f.rounded(
            Rect::new(x, y, width, 27.),
            5.,
            Color::hex(crate::shell::SIDE),
        );
        f.rounded(Rect::new(x + 4., y + 7., 2., 13.), 1., col);
        f.rect(
            Rect::new(x + left, y + 6., 1., 15.),
            Color::hex(crate::chrome::EDGE),
        );
        f.text(Font::ui(12.).bold(), (x + 12., y + 18.), &badge, col, clip);
        f.text(
            Font::ui(12.),
            (x + left + 11., y + 18.),
            &level,
            Color::hex(crate::chrome::QUIET),
            clip,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_picker() -> (Picker, Target, Target, Target) {
        let s = Screen {
            w: 1200,
            h: 800,
            scale: 1.,
            ..Default::default()
        };
        let mut picker = Picker::new(s, &[]);
        let back = Target {
            x: 100,
            y: 90,
            w: 900,
            h: 605,
            handle: 2,
            ..Default::default()
        };
        let front = Target {
            x: 520,
            y: 100,
            w: 410,
            h: 320,
            handle: 5,
            ..Default::default()
        };
        let button = Target {
            x: 250,
            y: 200,
            w: 140,
            h: 60,
            ..back
        };
        picker.stack = vec![
            (front, front.area(s).unwrap()),
            (back, back.area(s).unwrap()),
        ];
        (picker, back, front, button)
    }
    #[test]
    fn overlap_changes_window_without_waiting_for_accessibility() {
        let (mut picker, back, front, button) = test_picker();
        picker.move_to((300, 250), 300, 250);
        assert_eq!(picker.visible().0, back.area(picker.screen));
        picker.merge(vec![button], 300, 250);
        assert_eq!(picker.visible().0, button.area(picker.screen));
        picker.move_to((555, 250), 555, 250);
        assert_eq!(picker.visible().0, front.area(picker.screen));
        picker.move_to((1100, 500), 1100, 500);
        assert_eq!(picker.visible(), (Some(Area::all(1200, 800)), 0, 1));
    }
    #[test]
    fn small_motion_keeps_button_and_manual_parent_without_redrawing() {
        let (mut picker, back, _, button) = test_picker();
        picker.move_to((270, 230), 270, 230);
        picker.merge(vec![button, back], 270, 230);
        let subview = picker.visible();
        assert_eq!(subview, (button.area(picker.screen), 0, 3));
        picker.move_to((271, 231), 271, 231);
        assert_eq!(picker.visible(), subview);
        picker.select(1);
        let window = picker.visible();
        picker.move_to((273, 231), 273, 231);
        picker.merge(vec![button, button, back], 273, 231);
        assert_eq!(picker.visible(), window);
        picker.move_to((540, 202), 540, 202);
        assert_eq!(picker.index, 0);
        assert!(picker.chosen.is_none());
    }
    #[test]
    fn inserting_children_keeps_the_requested_bounds() {
        let (mut picker, _, _, button) = test_picker();
        picker.move_to((300, 220), 300, 220);
        picker.select(1);
        picker.merge(vec![button], 300, 220);
        assert_eq!(picker.visible(), (Some(Area::all(1200, 800)), 2, 3));
        picker.select(0);
        picker.move_to((430, 220), 430, 220);
        assert_eq!(picker.visible().2, 2);
        assert!(picker.chosen.is_none());
    }
    #[test]
    fn one_smoothed_wheel_notch_is_one_level() {
        let mut wheel = Wheel::default();
        let mut time = Instant::now();
        for direction in [1, 1, -1, 1] {
            let mut steps = 0;
            for delta in [
                3, 5, 6, 7, 7, 7, 6, 6, 6, 5, 5, 4, 4, 3, 3, 2, 2, 2, 1, 1, 1, 1, 1, 1,
            ] {
                steps += wheel.step((delta * direction) as f32, false, false, time);
                time += Duration::from_millis(8);
            }
            assert_eq!(steps, direction);
            if direction == 1 {
                time += Duration::from_millis(130)
            }
        }
        assert_eq!(wheel.step(30., false, true, time), 1);
        assert_eq!(wheel.step(30., true, false, time), 1);
        assert_eq!(wheel.step(30., true, false, time), 1);
    }
    #[test]
    fn signed_dpi_coordinates() {
        let s = Screen {
            id: 9,
            left: -1280,
            top: -120,
            w: if cfg!(target_os = "macos") {
                2560
            } else {
                1280
            },
            h: 1800,
            scale: 2.,
            range: 1.,
        };
        let t = Target {
            x: -1200,
            y: 10,
            w: 420,
            h: 240,
            ..Default::default()
        };
        let q = t.area(s).unwrap();
        let k = if cfg!(target_os = "macos") { 2 } else { 1 };
        assert_eq!((q.x, q.y, q.w, q.h), (80 * k, 130 * k, 420 * k, 240 * k));
    }
}
