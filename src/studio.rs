use crate::chrome::{self, Canvas};
use crate::live::{self, Ink};
use crate::shell::{self, Choice, Panel, State, Tab};
use crate::{
    archive::{Library, Operation},
    browser::{Page, Preferences, Results},
};
use crate::{
    controls::{Action, Controls},
    desktop::{self, Screen, Surface},
    editor::{Editor, TOOLS, Tool},
    panorama,
    scene::{Area, Scene},
    settings::{self, Settings},
};
use cpui::{App, AppControl, Color, Key, Options, Rect, Sizing, Ui, Waker, Window};
use cpui_render::Frame;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};
#[cfg(target_os = "macos")]
#[path = "menu_capture.rs"]
mod menu_capture;
const STAGE: &str = "Shunying | Canvas";
const PANEL: &str = crate::PRODUCT;
fn platform_hide_scroll(app: &mut AppControl<'_>) {
    crate::platform::hide(panorama::FRAME);
    app.close_window(panorama::frame_id());
    crate::platform::hide(panorama::NAME);
    app.close_window(panorama::id())
}
fn stage() -> Window {
    Window::named("lab-screen")
}
pub(crate) fn theme() -> cpui::Theme {
    let mut theme = cpui::Theme::dark()
        .with_accent(Color::hex(chrome::ACTIVE))
        .with_radius(chrome::CORNER);
    theme.background = Color::hex(chrome::BG);
    theme.surface = Color::hex(chrome::FIELD);
    theme.foreground = Color::hex(chrome::LETTER);
    theme.accent_foreground = Color::hex(chrome::INK);
    theme.muted = Color::hex(chrome::HOVER);
    theme.muted_foreground = Color::hex(chrome::QUIET);
    theme.border = Color::hex(chrome::EDGE);
    theme.border_strong = Color::hex(0x526474);
    theme.secondary = Color::hex(0x2b3543);
    theme.secondary_foreground = Color::hex(chrome::LETTER);
    theme.accent_hover = Color::hex(chrome::ACCENT_HOVER);
    theme.accent_active = Color::hex(chrome::ACCENT_PRESSED);
    theme.ring = Color::hex(chrome::ACTIVE);
    theme.radius_sm = 4.;
    theme.radius = chrome::CORNER;
    theme.radius_lg = chrome::PANEL_RADIUS;
    theme.motion = 0.;
    theme.control_height = 34.;
    theme.control_height_sm = 28.;
    theme.font_size_heading = 18.;
    theme
}
fn options() -> Options {
    Options::new(PANEL)
        .icon(cpui::Bitmap::from_rgba(32, 32, crate::controls::symbol_pixels()).unwrap())
        .size(chrome::W, chrome::H)
        .min_size(772, 536)
        .centered()
        .decorations(true)
        .resizable(true)
        .theme(theme())
}
pub(crate) fn trace(line: String) {
    if let Some(file) = std::env::var_os("SHUNYING_TRACE") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(f, "{line}");
        }
    }
}
#[derive(PartialEq, Eq, Copy, Clone, Debug)]
pub(crate) enum Intent {
    Copy,
    Save,
    Png,
    Pin,
    Ocr,
    Scroll,
    Record,
    Cancel,
}
struct Session {
    tag: u32,
    companions: Vec<Session>,
    palette: crate::palette::Palette,
    editor: Editor,
    screen: Screen,
    waiting: bool,
    positioned: bool,
    scroll_source: Option<Area>,
    screen_image: Option<Surface>,
    picker: crate::picker::Picker,
    reader: crate::recognition::Selection,
    readout: Option<String>,
    record: bool,
    workspace: Option<crate::workspace::Workspace>,
    began: Instant,
    fallback: Option<Vec<u8>>,
}
use crate::pin::{self, Pin};
enum Reply {
    Cancel,
    Editor(Box<Session>),
    Pin(pin::Request),
    Copy(Scene, Vec<u8>, Option<crate::archive::Pending>),
    Text(String),
    SaveAs(crate::browser::SaveAs),
    Done(String),
}
type Job = Result<Reply, String>;
struct Worker {
    stop: Arc<AtomicBool>,
    mode: Option<Intent>,
}
struct Studio {
    dirty: bool,
    pending_save: Option<crate::browser::WriteImage>,
    panel: Panel,
    keys: Option<settings::Keys>,
    listen: Option<usize>,
    dir: PathBuf,
    profile: Settings,
    started: bool,
    hidden: bool,
    controls: Option<Controls>,
    #[cfg(target_os = "macos")]
    menu: Option<menu_capture::Observer>,
    status: String,
    page: Page,
    task: Option<(Operation, Item)>,
    sender: Sender<Job>,
    receiver: Receiver<Job>,
    worker: Option<Worker>,
    editor: Option<Session>,
    others: Vec<Session>,
    panorama: Option<panorama::Control>,
    early: bool,
    queued: Option<Intent>,
    todo: Option<Intent>,
    action: Option<Action>,
    pins: Vec<Pin>,
    menu_pin: Option<Window>,
    sequence: u32,
    desk: Option<Ink>,
    recording: Option<Ink>,
    last_rate: usize,

    quitting: bool,
}
pub fn launch(
    dir: PathBuf,
    profile: Settings,
    hidden: bool,
    pin: Option<Scene>,
) -> Result<String, String> {
    let (sender, receiver) = mpsc::channel();
    if let Some(img) = pin {
        let surface = Surface::prepare(&img);
        sender
            .send(Ok(Reply::Pin(pin::Request::external(img, surface))))
            .map_err(|_| "无法贴图")?;
    }
    if profile.history_days != 0 && profile.history {
        let folder = dir.clone();
        let days = profile.history_days;
        std::thread::spawn(move || crate::archive::expire(&folder, days));
    }
    crate::locale::select(&profile.language);
    let app = Studio::new(dir, profile, hidden, sender, receiver);
    cpui::run_in_background(options(), app).map_err(|e| e.to_string())?;
    Ok(String::new())
}
fn worker(tx: Sender<Job>, wake: Waker, op: impl FnOnce() -> Job + Send + 'static) {
    thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(op))
            .unwrap_or_else(|_| Err("后台操作异常，已停止".into()));
        if tx.send(result).is_ok() {
            wake.wake()
        }
    });
}
impl Session {
    fn id(&self) -> Window {
        if self.tag == 1 {
            stage()
        } else {
            Window::named(("aux", self.tag))
        }
    }
    fn title(&self) -> String {
        if self.tag == 1 {
            STAGE.into()
        } else {
            format!("Shunying | Display {}", self.screen.id)
        }
    }
    fn open(&self, app: &mut AppControl<'_>) {
        let s = self.screen;
        let (x, y) = s.origin();
        let r = self
            .workspace
            .as_ref()
            .map(|ws| ws.window)
            .unwrap_or(Rect::new(
                0.,
                0.,
                s.w as f32 / s.scale,
                s.h as f32 / s.scale,
            ));
        app.open_window(
            self.id(),
            Options::new(self.title())
                .size(r.w, r.h)
                .position(x + r.x, y + r.y)
                .always_on_top(true)
                .resizable(false)
                .theme(crate::studio::theme())
                .decorations(false)
                .skip_taskbar(true)
                .transparent(true)
                .focused(self.tag == 1 && !self.waiting),
        );
    }
    fn attach(&mut self, ui: &mut Ui<'_>) {
        if self.waiting {
            if !self.positioned {
                self.positioned = true;
                self.screen.place(&self.title(), false);
                trace(format!(
                    "interactive {:.2}ms",
                    self.began.elapsed().as_secs_f64() * 1000.
                ));
            }
            return;
        }
        if let Some(buffer) = self.screen_image.take() {
            let title = self.title();
            let first = self.tag == 1;
            if let Some(ws) = &self.workspace {
                crate::platform::place_editor(&title, self.screen, ws.window)
            } else {
                self.screen.place(&title, first)
            }
            let ok = buffer.show(&title, self.editor.base.w, self.editor.base.h);
            if !ok {
                self.fallback = Some(self.editor.base.rgba())
            }
            trace(format!(
                "canvas {} {}x{} {:.2}ms native={ok}",
                self.screen.id,
                self.screen.w,
                self.screen.h,
                self.began.elapsed().as_secs_f64() * 1000.
            ));
            if first {
                ui.focus_window()
            }
        }
    }
}
fn freeze(screens: Vec<Screen>, cursor: bool, hdr: bool, record: bool, began: Instant) -> Job {
    let mut images = std::thread::scope(|scope| {
        let pending: Vec<_> = screens
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                scope.spawn(move || {
                    let mut frame = s.freeze(cursor && i == 0)?;
                    if !hdr && !record {
                        frame.sdr()
                    }
                    let Reply::Editor(mut session) = ready(s, frame, record, false, began) else {
                        unreachable!()
                    };
                    if i != 0 {
                        session.tag = 20000 + i as u32
                    }
                    Ok::<_, String>(*session)
                })
            })
            .collect();
        pending
            .into_iter()
            .map(|v| {
                v.join()
                    .map_err(|_| "显示器采集异常".to_owned())
                    .and_then(|s| s)
            })
            .collect::<Vec<_>>()
    });
    let mut active = images.remove(0)?;
    for other in images {
        match other {
            Ok(s) => active.companions.push(s),
            Err(e) => trace(format!("secondary: {e}")),
        }
    }
    Ok(Reply::Editor(Box::new(active)))
}
fn ready(target: Screen, image: Scene, record: bool, stitched: bool, began: Instant) -> Reply {
    let screen_image = if stitched && image.pixels.contains(&crate::scene::GAP) {
        let mut view = image.clone();
        for (i, pixel) in view.pixels.iter_mut().enumerate() {
            if *pixel == crate::scene::GAP {
                let w = view.w as usize;
                *pixel = if ((i % w) / 16 + (i / w) / 16).is_multiple_of(2) {
                    [0.18; 3]
                } else {
                    [0.09; 3]
                };
            }
        }
        Surface::prepare(&view)
    } else {
        Surface::prepare(&image)
    };
    Reply::Editor(Box::new(session(
        target,
        image,
        record,
        stitched,
        began,
        Some(screen_image),
    )))
}
fn session(
    target: Screen,
    image: Scene,
    record: bool,
    stitched: bool,
    began: Instant,
    buffer: Option<Surface>,
) -> Session {
    let mut editor = Editor::new(Arc::new(image), 1. / target.scale);
    let workspace = stitched.then(|| {
        editor.all();
        crate::workspace::Workspace::new(target, &mut editor)
    });
    if let Some(screen_image) = &buffer {
        trace(format!(
            "prepared {:.2}ms {}x{} hdr={}",
            began.elapsed().as_secs_f64() * 1000.,
            target.w,
            target.h,
            matches!(screen_image, Surface::Pq(..))
        ));
    }
    Session {
        tag: 1,
        companions: Vec::new(),
        palette: Default::default(),
        editor,
        screen: target,
        scroll_source: None,
        waiting: buffer.is_none(),
        positioned: false,
        screen_image: buffer,
        picker: crate::picker::Picker::new(target, stitched),
        reader: Default::default(),
        readout: None,
        record,
        workspace,
        began,
        fallback: None,
    }
}
impl Studio {
    fn new(
        dir: PathBuf,
        profile: Settings,
        hidden: bool,
        sender: Sender<Job>,
        receiver: Receiver<Job>,
    ) -> Self {
        Self {
            dirty: false,
            pending_save: None,
            panel: Panel::default(),
            keys: None,
            listen: None,
            dir,
            profile,
            started: false,
            hidden,
            controls: None,
            #[cfg(target_os = "macos")]
            menu: None,
            status: "准备就绪".into(),
            page: Page::Home,
            task: None,
            sender,
            receiver,
            worker: None,
            editor: None,
            panorama: None,
            others: Vec::new(),
            early: false,
            queued: None,
            todo: None,
            action: None,
            pins: Vec::new(),
            menu_pin: None,
            sequence: 1,
            desk: None,
            recording: None,
            last_rate: usize::MAX,
            quitting: false,
        }
    }
    fn run(
        &mut self,
        app: &AppControl<'_>,
        mode: Option<Intent>,
        op: impl FnOnce(Arc<AtomicBool>) -> Job + Send + 'static,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        self.worker = Some(Worker {
            stop: stop.clone(),
            mode,
        });
        if mode.is_some() {
            self.refresh_menu()
        }
        worker(self.sender.clone(), app.waker(), move || op(stop))
    }
    fn refresh_menu(&self) {
        if let Some(c) = &self.controls {
            c.refresh(
                &self.profile.hotkeys,
                self.mode() == State::Recording,
                self.mode() == State::Scroll,
                self.pins.len(),
            )
        }
    }
    fn active_ink(&mut self) -> Option<&mut Ink> {
        self.recording
            .as_mut()
            .or_else(|| self.desk.as_mut().filter(|i| !i.suspended))
    }
    fn show(&self, app: &mut AppControl<'_>) {
        app.open_window(Window::MAIN, options());
        app.focus_window(Window::MAIN)
    }
    fn notice(&mut self, app: &mut AppControl<'_>, message: String) {
        trace(message.clone());
        self.status = message;
        if !self.quitting {
            self.show(app)
        }
    }
    fn dispatch(&mut self, app: &mut AppControl<'_>, action: Action) {
        if self.listen.is_some()
            && matches!(
                action,
                Action::Shot | Action::Film | Action::Paste | Action::RecordInk | Action::ScreenInk
            )
            && app.is_window_visible(Window::MAIN)
            && let Some(keys) = &mut self.keys
        {
            let current = &self.profile.hotkeys;
            let key = match action {
                Action::Shot => &current.capture,
                Action::Film => &current.record,
                Action::Paste => &current.pin_clipboard,
                Action::RecordInk => &current.record_ink,
                _ => &current.screen_ink,
            }
            .clone();
            if let Some(i) = self.listen.take()
                && i < 5
            {
                *shell::fields(keys)[i].1 = key
            }
            return;
        }
        if action == Action::CancelCapture {
            if self.early || self.editor.is_some() {
                self.todo = Some(Intent::Cancel);
                return;
            }
            if let Some(ctrl) = &self.panorama {
                ctrl.port.cancel();
                if let Some(w) = &self.worker {
                    w.stop.store(true, Ordering::Release)
                }
                platform_hide_scroll(app);
            }
            return;
        }
        if action == Action::Quit {
            self.quitting = true;
            if let Some(w) = &self.worker {
                w.stop.store(true, Ordering::Relaxed)
            } else {
                app.quit()
            }
            return;
        }
        match action {
            Action::Ink | Action::RecordInk | Action::ScreenInk => {
                if action == Action::ScreenInk
                    && self.recording.is_some()
                    && crate::controls::parse(&self.profile.hotkeys.screen_ink).ok()
                        != crate::controls::parse(&self.profile.hotkeys.record_ink).ok()
                {
                    return;
                }
                if self.editor.is_some() {
                    return;
                }
                if let Some(ink) = &mut self.recording {
                    ink.toggle();
                    return;
                }
                if self.worker.is_some() || action == Action::RecordInk {
                    return;
                }
                if let Some(target) = desktop::monitors().into_iter().next() {
                    if let Some(ink) = &mut self.desk
                        && (ink.toolbar || ink.ed.tool != Tool::Crop || ink.screen.id == target.id)
                    {
                        ink.toggle()
                    } else {
                        if let Some(ink) = &mut self.desk {
                            ink.pause()
                        }
                        self.desk = Some(Ink::new(target, Area::all(target.w, target.h), false));
                    }
                    if app.is_window_visible(Window::MAIN) {
                        app.hide_window(Window::MAIN)
                    }
                }
                return;
            }
            Action::Folder => {
                open_dir(&self.profile.output(&self.dir));
                return;
            }
            Action::Preferences | Action::Shortcuts => {
                if self.worker.is_none() && self.editor.is_none() {
                    self.navigate(if action == Action::Preferences {
                        Tab::Capture
                    } else {
                        Tab::Keys
                    });
                    self.show(app)
                }
                return;
            }
            Action::History => {
                if self.worker.is_none() && self.editor.is_none() {
                    self.navigate(Tab::Library);
                    self.show(app)
                }
                return;
            }
            Action::Panel => {
                self.navigate(Tab::Desk);
                self.show(app);
                return;
            }
            Action::Pass => {
                let next = !self.pins.iter().any(|p| p.pass);
                for pin in &mut self.pins {
                    pin.pass = next;
                }
                return;
            }
            Action::ClosePins => {
                for p in self.pins.drain(..) {
                    app.close_window(p.id)
                }
                self.refresh_menu();
                return;
            }
            _ => {}
        }
        if let Some(w) = &self.worker {
            match (w.mode, action) {
                (Some(Intent::Record), Action::Film)
                | (Some(Intent::Scroll), Action::End | Action::Shot) => {
                    if let Some(mut ink) = self.recording.take() {
                        ink.pause();
                        live::close(app)
                    }
                    w.stop.store(true, Ordering::Relaxed);
                    self.status = "正在收尾…".into()
                }
                _ => {}
            }
            return;
        }
        if let Some(ed) = &self.editor {
            if ed.record && action == Action::Film && ed.editor.area.is_some() {
                self.todo = Some(Intent::Record)
            }
            return;
        }
        if action == Action::Paste {
            match desktop::paste() {
                Ok(img) => self.run(app, None, move |_| {
                    let s = Surface::prepare(&img);
                    Ok(Reply::Pin(pin::Request::external(img, s)))
                }),
                Err(e) => self.notice(app, e),
            }
            return;
        }
        if !matches!(action, Action::Shot | Action::Film) {
            return;
        }
        let began = Instant::now();
        let mut screens = desktop::monitors();
        if !self.profile.all_displays {
            screens.truncate(1)
        }
        if screens.is_empty() {
            self.notice(app, "找不到显示器".into());
            return;
        };
        if self.panel.needs_access {
            self.notice(app, "请先点击下方的「授权屏幕录制」".into());
            return;
        }
        let record = action == Action::Film;
        if let Some(ink) = &mut self.desk {
            ink.pause();
            live::close(app)
        }
        let hdr = self.profile.hdr;
        let cursor = !record && self.profile.capture_cursor;
        let hide = app.is_window_visible(Window::MAIN);
        if hide {
            app.hide_window(Window::MAIN)
        }
        self.status = "正在获取画面…".into();
        // Accept a drag immediately while ScreenCaptureKit resolves the
        // original desktop. Never hide pins or replace the real cursor.
        #[cfg(target_os = "macos")]
        let early = {
            let s = screens[0];
            (!record
                && !cursor
                && (!hide || screens.len() == 1)
                && self.pins.is_empty()
                && self.desk.is_none()
                && desktop::early(s.id))
            .then_some(s)
        };
        #[cfg(target_os = "macos")]
        let hide = hide && early.is_none();
        self.run(app, None, move |_| {
            if hide {
                thread::sleep(Duration::from_millis(70))
            }
            freeze(screens, cursor, hdr, record, began)
        });
        #[cfg(target_os = "macos")]
        if let Some(s) = early {
            if let Some(c) = &mut self.controls {
                c.capture_escape(true)
            }
            let empty = Scene {
                w: s.w,
                h: s.h,
                pixels: Vec::new(),
            };
            let ed = session(s, empty, false, false, began, None);
            ed.open(app);
            self.editor = Some(ed);
            self.early = true;
        }
    }
    fn receive(&mut self, app: &mut AppControl<'_>, reply: Job) {
        if let Some(mut ink) = self.recording.take() {
            ink.pause();
            live::close(app)
        }
        if self.panorama.take().is_some() {
            if let Some(c) = &mut self.controls {
                c.capture_escape(false)
            }
            platform_hide_scroll(app)
        }
        self.worker = None;
        if let Some(c) = &self.controls {
            let _ = c._tray.set_tooltip(Some(PANEL));
        }
        self.refresh_menu();
        if self.quitting {
            app.quit();
            return;
        }
        if self.early {
            self.early = false;
            if let Some(c) = &mut self.controls {
                c.capture_escape(false)
            }
            #[cfg(target_os = "macos")]
            desktop::early(0);
            let queued = self.queued.take();
            if queued == Some(Intent::Cancel) {
                self.status = "已取消".into();
                return;
            }
            if let Ok(Reply::Editor(mut result)) = reply {
                if let Some(active) = &mut self.editor {
                    active.waiting = false;
                    active.editor.base = result.editor.base;
                    active.editor.layer.refresh(&active.editor.base);
                    active.editor.touch();
                    active.screen_image = result.screen_image;
                    self.others = std::mem::take(&mut result.companions);
                    for s in &self.others {
                        s.open(app)
                    }
                    self.todo = queued.or(self.todo);
                    self.status = "拖动选择范围 · F 全屏".into();
                    app.waker().wake();
                }
                return;
            }
            self.editor = None;
            app.close_window(stage());
        }
        match reply {
            Ok(Reply::Cancel) => self.status = "已取消".into(),
            Err(e) => self.notice(app, format!("未完成 · {e}")),
            Ok(Reply::Editor(mut session)) => {
                self.status = "拖动选择范围 · F 全屏".into();
                self.others = std::mem::take(&mut session.companions);
                session.open(app);
                for s in &self.others {
                    s.open(app)
                }
                self.editor = Some(*session);
            }
            Ok(Reply::Pin(request)) => {
                let Some(pin) = Pin::open(app, self.sequence, request) else {
                    self.notice(app, "没有可用的显示器".into());
                    return;
                };
                self.sequence += 1;
                self.pins.push(pin);
                self.refresh_menu();
                self.status = "已贴图 · 拖动移动，右键打开操作菜单".into();
            }
            Ok(Reply::Copy(img, bytes, history)) => {
                if desktop::copy_image(&bytes, &img) {
                    if let Some(entry) = history {
                        entry.background(bytes)
                    }
                    self.status = "已复制".into()
                } else {
                    self.notice(app, "剪贴板正在使用".into())
                }
            }
            Ok(Reply::Text(text)) => {
                self.page = Page::Text(Results::new(text));
                self.notice(app, "识别完成，可编辑或复制结果".into());
            }
            Ok(Reply::SaveAs(dialog)) => {
                self.page = Page::Save(dialog);
                self.show(app)
            }
            Ok(Reply::Done(text)) => self.notice(app, text),
        }
    }
    fn complete(&mut self, app: &mut AppControl<'_>, intent: Intent) {
        if self.early {
            self.queued = Some(intent);
            if intent == Intent::Cancel {
                self.editor = None;
                app.close_window(stage());
            }
            return;
        }
        let Some(session) = self.editor.take() else {
            return;
        };
        app.close_window(session.id());
        for aux in self.others.drain(..) {
            app.close_window(aux.id())
        }
        self.status = "准备就绪".into();
        if let Some(text) = session.readout {
            self.page = Page::Text(Results::new(text));
            self.show(app);
            return;
        }
        if intent == Intent::Cancel {
            return;
        }
        let Some(area) = session.editor.area else {
            return;
        };
        let screen = session.screen;
        let mut mode = self.profile.recording;
        if session.palette.single_window {
            mode.window = session.picker.window(area);
        }
        let feed = if intent == Intent::Record {
            let ink = Ink::new(screen, area, true);
            let mut feed = ink.feed.clone();
            feed.wake = Some(app.waker());
            self.recording = Some(ink);
            self.last_rate = usize::MAX;
            feed
        } else {
            Default::default()
        };
        let dir = self.profile.output(&self.dir);
        let mut opts = self.profile.clone();
        if intent == Intent::Png {
            opts.png = true;
        }
        let home = self.dir.clone();
        let pan = if intent == Intent::Scroll {
            if let Some(c) = &mut self.controls {
                c.capture_escape(true)
            }
            let ctrl = panorama::Control::new(app, screen, area);
            let port = ctrl.port.clone();
            self.panorama = Some(ctrl);
            Some(port)
        } else {
            None
        };
        let wake = app.waker();
        self.status = match intent {
            Intent::Record => "录制中 · 再按录制键停止",
            Intent::Scroll => "正在拼接 · 再按截图键完成",
            _ => "正在处理…",
        }
        .into();
        self.run(app, Some(intent), move |stop| match intent {
            Intent::Record => {
                drop(session.editor);
                thread::sleep(Duration::from_millis(110));
                let dest = settings::file(&dir, mode.format.extension());
                crate::media::run(screen, area, mode, dest, &stop, None, feed).map(Reply::Done)
            }
            Intent::Scroll => {
                let base = session.editor.base.crop(area)?;
                drop(session.editor);
                let (img, task) = pan
                    .unwrap()
                    .collect(screen, area, base, &stop, wake, opts.hdr)?;
                let op = match task {
                    Intent::Save => Operation::Save,
                    Intent::Copy => Operation::Copy,
                    Intent::Pin => Operation::Pin,
                    Intent::Cancel => return Ok(Reply::Cancel),
                    _ => {
                        let mut result = ready(screen, img, false, true, Instant::now());
                        if let Reply::Editor(e) = &mut result {
                            e.scroll_source = Some(area);
                        }
                        return Ok(result);
                    }
                };
                output(&home, &opts, op, img, screen, true, Some(area))
            }
            _ => {
                let img = session.editor.finish()?;
                let op = match intent {
                    Intent::Save | Intent::Png => Operation::Save,
                    Intent::Copy => Operation::Copy,
                    Intent::Pin => Operation::Pin,
                    Intent::Ocr => Operation::Text,
                    _ => unreachable!(),
                };
                output(
                    &home,
                    &opts,
                    op,
                    img,
                    screen,
                    true,
                    if session.workspace.is_some() {
                        session.scroll_source
                    } else {
                        Some(area)
                    },
                )
            }
        })
    }
    fn operate(&mut self, app: &mut AppControl<'_>, op: Operation, item: Item) {
        if op == Operation::Close {
            self.page = Page::Home;
            return;
        }
        if self.worker.is_some() || self.editor.is_some() {
            return;
        }
        let Some(s) = desktop::monitors().first().copied() else {
            return;
        };
        let settings = self.profile.clone();
        let dir = self.dir.clone();
        if op == Operation::Edit || op == Operation::Pin {
            app.hide_window(Window::MAIN)
        }
        self.run(app, None, move |_| {
            let img = match item {
                Item::File(path) => {
                    Scene::decode(&std::fs::read(path).map_err(|e| e.to_string())?)?
                }
                Item::Image(img) => Arc::try_unwrap(img).unwrap_or_else(|shared| (*shared).clone()),
            };
            output(&dir, &settings, op, img, s, false, None)
        })
    }
    fn mode(&self) -> State {
        match self.worker.as_ref().map(|j| j.mode) {
            Some(Some(Intent::Record)) => State::Recording,
            Some(Some(Intent::Scroll)) => State::Scroll,
            Some(_) => State::Busy,
            None => State::Idle,
        }
    }
    fn shortcuts(&mut self, ui: &mut Ui<'_>) {
        let keys = self.keys.as_mut().unwrap();
        let mut close = false;
        let mut save = false;
        if let Some(i) = self.listen {
            if ui.take_key(Key::Escape) || ui.input().pressed {
                self.listen = None;
            } else if i < 5 {
                if let Some(key) = shell::read_chord(ui) {
                    *shell::fields(keys)[i].1 = key;
                    self.listen = None;
                }
            } else if let Some(c) = ui.input().text.chars().find(char::is_ascii_alphanumeric) {
                let c = c.to_ascii_uppercase();
                let n = i - 5;
                if keys.tools.len() == 10 && keys.tools.is_ascii() && !"FLSGTOP".contains(c) {
                    let mut values = keys.tools.as_bytes().to_vec();
                    if let Some(old) = values
                        .iter()
                        .position(|v| v.eq_ignore_ascii_case(&(c as u8)))
                    {
                        values.swap(n, old)
                    }
                    values[n] = c as u8;
                    keys.tools = String::from_utf8(values).unwrap();
                    self.listen = None;
                }
            }
        } else {
            close = ui.take_key(Key::Escape);
            save = shortcut(ui, 's');
        }
        ui.column().w_fill().h_fill().p(24).gap(10).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                shell::title(ui, "快捷键");
                ui.spacer();
                if ui
                    .button(crate::locale::t("恢复默认快捷键"))
                    .icon(cpui::IconName::RotateCcw)
                    .small()
                    .ghost()
                    .clicked()
                {
                    *keys = settings::Keys::default();
                    self.listen = None;
                }
            });
            shell::group(ui, "全局操作");
            for (i, (label, field)) in shell::fields(keys).into_iter().enumerate() {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(crate::locale::t(label)).w(146);
                    let display = shell::hint(field);
                    let b = ui
                        .button(if self.listen == Some(i) {
                            "请按下组合键…"
                        } else {
                            &display
                        })
                        .w_fill();
                    if (if self.listen == Some(i) {
                        b.primary()
                    } else {
                        b
                    })
                    .clicked()
                    {
                        self.listen = Some(i);
                    }
                    if ui
                        .button("移除")
                        .icon(cpui::IconName::Close)
                        .icon_only()
                        .ghost()
                        .tooltip("清除这组快捷键")
                        .clicked()
                    {
                        field.clear();
                        self.listen = None
                    }
                });
            }
            shell::group(ui, "标注工具");
            for row in 0..2 {
                ui.row().w_fill().gap(6).children(|ui| {
                    for j in 0..5 {
                        let i = row * 5 + j;
                        let tool = crate::locale::t(TOOLS[i + 1].1);
                        let key = keys
                            .tools
                            .chars()
                            .nth(i)
                            .unwrap_or('–')
                            .to_ascii_uppercase();
                        let b = ui
                            .button(format!(
                                "{tool}   {}",
                                if self.listen == Some(i + 5) {
                                    '…'
                                } else {
                                    key
                                }
                            ))
                            .w_fill()
                            .small();
                        if (if self.listen == Some(i + 5) {
                            b.primary()
                        } else {
                            b
                        })
                        .clicked()
                        {
                            self.listen = Some(i + 5)
                        }
                    }
                });
            }
            ui.text(if self.listen.is_some_and(|v| v >= 5) {
                "按一个字母或数字。F、L、S、G、T、O、P 留给选区命令。"
            } else if self.listen.is_some() {
                "按下新组合键，Esc 取消。"
            } else {
                "点按键位即可重设。屏幕标注和录制标注可以共用组合键。"
            })
            .text_size(12)
            .muted();
            ui.spacer();
            shell::rule(ui);
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                ui.text(self.status.chars().take(28).collect::<String>())
                    .text_size(12)
                    .text_color(Color::hex(chrome::ACTIVE));
                ui.spacer();
                let cancel =
                    |ui: &mut Ui<'_>| ui.button(crate::locale::t("取消")).ghost().clicked();
                if cfg!(target_os = "macos") && cancel(ui) {
                    close = true
                }
                if ui
                    .button(crate::locale::t("保存并应用"))
                    .tooltip(shell::command('S'))
                    .primary()
                    .clicked()
                    || save
                {
                    let result = self
                        .controls
                        .as_mut()
                        .ok_or("无法连接系统快捷键".to_string())
                        .and_then(|c| c.replace(keys));
                    match result {
                        Ok(()) => {
                            self.profile.hotkeys = keys.clone();
                            if let Some(c) = &self.controls {
                                c.refresh(keys, false, false, self.pins.len())
                            }
                            self.status = self
                                .profile
                                .save(&self.dir)
                                .map(|()| "快捷键已更新".into())
                                .unwrap_or_else(|e| e);
                            close = true
                        }
                        Err(e) => self.status = e,
                    }
                }
                if cfg!(windows) && cancel(ui) {
                    close = true
                }
            });
        });
        if close {
            self.keys = None;
            self.listen = None;
            ui.clear_focus();
            ui.request_repaint()
        }
    }
    fn tab(&self) -> Tab {
        if self.keys.is_some() {
            return Tab::Keys;
        }
        match &self.page {
            Page::Home => Tab::Desk,
            Page::Prefs(p) if p.other => Tab::Recognition,
            Page::Prefs(_) => Tab::Capture,
            Page::Library(_) => Tab::Library,
            Page::Text(_) => Tab::Result,
            Page::Save(_) => Tab::Save,
        }
    }
    fn navigate(&mut self, dest: Tab) {
        self.listen = None;
        if dest == self.tab() || matches!(self.page, Page::Save(_)) {
            return;
        }
        if dest == Tab::Keys {
            self.keys = Some(self.profile.hotkeys.clone());
            return;
        }
        self.keys = None;
        self.page = match dest {
            Tab::Capture | Tab::Recognition => {
                let mut prefs = if matches!(self.page, Page::Prefs(_)) {
                    let Page::Prefs(prefs) = std::mem::replace(&mut self.page, Page::Home) else {
                        unreachable!()
                    };
                    prefs
                } else {
                    Preferences::new(&self.profile)
                };
                prefs.other = dest == Tab::Recognition;
                Page::Prefs(prefs)
            }
            Tab::Library => Page::Library(Library::open(&self.dir)),
            _ => Page::Home,
        };
    }
    fn home(&mut self, ui: &mut Ui<'_>) {
        if self.listen.is_some() && !ui.window_focused() {
            self.listen = None
        }
        let current = self.tab();
        let idle = self.mode() == State::Idle;
        let mut choice = None;
        if self.listen.is_none() && shortcut(ui, ',') && idle {
            choice = Some(Choice::Page(Tab::Capture))
        }
        if self.listen.is_none() && shortcut(ui, 'w') {
            ui.hide_window();
            return;
        }
        if self.listen.is_none() && cfg!(target_os = "macos") && shortcut(ui, 'q') {
            self.action = Some(Action::Quit);
            ui.waker().wake();
            return;
        }
        if cfg!(target_os = "macos") && self.listen.is_none() && shortcut(ui, 'h') {
            ui.hide_window();
            return;
        }
        if current == Tab::Desk && ui.take_key(Key::Escape) {
            ui.hide_window();
            return;
        }
        ui.row().w_fill().h_fill().gap(0).children(|ui| {
            if let Some(c) = shell::rail(ui, current, idle && current != Tab::Save) {
                choice = Some(c)
            }
            ui.column()
                .w_fill()
                .h_fill()
                .children(|ui| self.page_content(ui));
        });
        if let Some(choice) = choice {
            self.choose(ui, choice)
        }
    }
    fn choose(&mut self, ui: &mut Ui<'_>, choice: Choice) {
        match choice {
            Choice::Page(tab) => {
                self.navigate(tab);
                ui.clear_focus();
                ui.request_repaint()
            }
            Choice::Folder => open_dir(&self.profile.output(&self.dir)),
            Choice::Run(a) => {
                self.action = Some(a);
                ui.waker().wake()
            }
            Choice::Authorize => {
                #[cfg(target_os = "macos")]
                {
                    self.panel.needs_access = !unsafe { desktop::sy_request() };
                    self.status = if self.panel.needs_access {
                        "允许后请退出并重新打开瞬影"
                    } else {
                        "已授权，可以开始截图"
                    }
                    .into()
                }
            }
        }
    }
    fn page_content(&mut self, ui: &mut Ui<'_>) {
        if self.keys.is_some() {
            self.shortcuts(ui);
            return;
        }
        match &mut self.page {
            Page::Home => {}
            Page::Save(save) => {
                if let Some(finish) = save.ui(ui) {
                    self.page = Page::Home;
                    ui.request_repaint();
                    if let Some(file) = finish {
                        self.pending_save = Some(file);
                        ui.waker().wake()
                    }
                }
                return;
            }
            Page::Library(list) => {
                if let Some((op, path)) = list.ui(ui, &self.dir) {
                    self.task = Some((op, Item::File(path)));
                    ui.waker().wake()
                }
                return;
            }
            Page::Prefs(p) => {
                let before = self.profile.language.clone();
                if p.ui(ui, &mut self.profile, &self.dir) {
                    self.page = Page::Home;
                    ui.request_repaint()
                }
                if before != self.profile.language {
                    self.refresh_menu()
                }
                return;
            }
            Page::Text(text) => {
                if text.ui(ui) {
                    self.page = Page::Home;
                    ui.request_repaint()
                }
                return;
            }
        }
        let mode = self.mode();
        let old = self.profile.recording;
        let old_pointer = self.profile.capture_cursor;
        let message = self
            .controls
            .as_ref()
            .and_then(|c| c.warnings.first())
            .unwrap_or(&self.status);
        if let Some(choice) =
            self.panel
                .dashboard(ui, &mut self.profile, mode, self.pins.len(), message)
        {
            self.choose(ui, choice)
        }
        self.dirty |= old != self.profile.recording || old_pointer != self.profile.capture_cursor;
        if self.dirty && !ui.input().down {
            if let Err(e) = self.profile.save(&self.dir) {
                self.status = e
            }
            self.dirty = false;
        }
    }
}
enum Item {
    File(PathBuf),
    Image(Arc<Scene>),
}
fn output(
    home: &std::path::Path,
    p: &Settings,
    op: Operation,
    img: Scene,
    s: Screen,
    remember: bool,
    anchor: Option<Area>,
) -> Job {
    if op == Operation::Edit {
        return Ok(ready(s, img, false, true, Instant::now()));
    }
    if op == Operation::Text {
        return crate::recognition::read(&img, &p.ocr)
            .map(|t| Reply::Text(crate::recognition::plain(&t)));
    }
    let bytes = if op != Operation::Pin || (remember && p.history) {
        if p.png {
            img.png()?
        } else {
            img.encode(p.quality)?
        }
    } else {
        vec![]
    };
    let history = crate::archive::Pending::prepare(home, &img, p, remember);
    match op {
        Operation::Pin => {
            let surface = Surface::prepare(&img);
            Ok(Reply::Pin(pin::Request {
                data: Arc::new(img),
                surface,
                origin: anchor.map(|a| (s, a)),
                history: history.map(|entry| (entry, bytes)),
            }))
        }
        Operation::Save => {
            let target = crate::browser::SaveAs::new(p.output(home), p.png, bytes, img.w, img.h)
                .with_history(history);
            if p.ask_name {
                Ok(Reply::SaveAs(target))
            } else {
                target.destination()?.write().map(Reply::Done)
            }
        }
        Operation::Copy => Ok(Reply::Copy(img, bytes, history)),
        _ => unreachable!(),
    }
}
pub(crate) fn open_dir(p: &std::path::Path) {
    let _ = std::process::Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "open"
    })
    .arg(p)
    .spawn();
}

pub(crate) fn shortcut(ui: &Ui<'_>, letter: char) -> bool {
    ui.input().shortcuts.iter().any(|k| {
        (k.mods.ctrl || k.mods.cmd)
            && matches!(k.key,cpui::KeyCode::Char(c) if c.eq_ignore_ascii_case(&letter))
    })
}
fn canvas(ui: &mut Ui<'_>, s: &mut Session, prefs: &Settings) -> Option<Intent> {
    let tool_keys = &prefs.hotkeys.tools;
    s.attach(ui);
    if s.palette.bindings != *tool_keys {
        s.palette.bindings.clone_from(tool_keys)
    }
    let doc = s.workspace.is_some();
    let ed = &mut s.editor;
    let reported = ui.pointer();
    let p = if doc {
        crate::platform::local(STAGE, reported)
    } else if ed.area.is_none() && !ed.dragging() {
        // Hover uses current screen coordinates, including the first frame
        // before any move. A press belongs to its original event position.
        if ui.input().pressed {
            reported.or_else(|| desktop::cursor(s.screen))
        } else {
            desktop::cursor(s.screen)
        }
    } else {
        #[cfg(windows)]
        let reported = reported.or_else(|| desktop::cursor(s.screen));
        reported
    };
    if !s.record
        && !s.waiting
        && !ed.dragging()
        && let Some(a) = ed.area
        && (s.reader.active || prefs.silent_ocr)
    {
        let active = s.reader.active;
        let text = s
            .reader
            .update(ui, &ed.base, a, (ed.zoom, ed.offset), &prefs.ocr, p);
        if let Some(lines) = text {
            s.readout = Some(lines);
            return Some(Intent::Ocr);
        }
        if active || s.reader.active {
            ed.touch();
            ui.custom_area(s.tag, Sizing::FILL, Sizing::FILL);
            return None;
        }
    }
    let abort = ui.input().keys.contains(&Key::Escape);
    let typing = s.palette.typing && !ui.input().pressed && !ui.input().released && !abort;
    let consumed = typing || ed.commands(ui, tool_keys);
    if !consumed && (abort || ui.input().secondary) {
        return Some(Intent::Cancel);
    }
    let (press, release) = (ui.input().pressed, ui.input().released);

    if std::env::var_os("SHUNYING_INPUT_TRACE").is_some() && (press || release) {
        trace(format!(
            "input press={} up={} pos={:?} text={} combos={} crop={:?} tool={:?}",
            press,
            release,
            p,
            ui.input().text.len(),
            ui.input().shortcuts.len(),
            ed.area,
            ed.tool
        ));
    }
    if !consumed && !ed.building && ed.pending_text.is_none() {
        let keys = ui.input().text.to_ascii_lowercase();
        if keys.contains('f') {
            ed.all()
        }
        if !s.record {
            if let Some(n) = keys
                .chars()
                .find_map(|c| tool_keys.chars().position(|k| k.eq_ignore_ascii_case(&c)))
            {
                ed.choose(TOOLS[(n + 1).min(10)].0);
                ed.touch()
            }
            if ui.take_key(Key::Undo) || shortcut(ui, 'z') {
                ed.undo(false)
            }
            if ui.take_key(Key::Redo) {
                ed.undo(true)
            }
            if ed.area.is_some() {
                if keys.contains('l') && !doc {
                    return Some(Intent::Scroll);
                }
                if keys.contains('g') {
                    return Some(Intent::Png);
                }
                if shortcut(ui, 's') || keys.contains('s') {
                    return Some(Intent::Save);
                }
                if keys.contains('t') || keys.contains('p') {
                    return Some(Intent::Pin);
                }
                if keys.contains('o') {
                    return Some(Intent::Ocr);
                }
                if ui.take_key(Key::Copy) {
                    return Some(Intent::Copy);
                }
            }
        }
        if ui.take_key(Key::Enter) && ed.area.is_some() {
            return Some(if s.record {
                Intent::Record
            } else {
                Intent::Copy
            });
        }
    }
    if ed.area.is_none() && !doc && s.picker.update(ui, p) {
        ed.touch()
    }
    if s.record && cfg!(target_os = "macos") {
        s.palette.allow_window = ed.area.is_some_and(|a| s.picker.window(a).is_some());
        if !s.palette.allow_window {
            s.palette.single_window = false
        }
    }
    let (result, on_bar) = s.palette.input(ed, ui, p, s.record, doc);
    let blocked = if let Some(ws) = &mut s.workspace {
        let footer = if s.palette.anchor.is_none() {
            crate::palette::Palette::height(ed)
        } else {
            0.
        };
        ws.layout(ed, ui.window_size(), footer);
        let handled = ws.input(ed, ui, p, on_bar);
        if s.fallback.is_none() {
            ws.sync(ed, STAGE, ui.window_size())
        }
        handled
    } else {
        on_bar
    };
    if !blocked {
        ui.set_cursor(cpui::CursorIcon::Crosshair);
        if let Some(p) = p
            && !consumed
            && (press || ed.building || (ed.dragging() && (release || ui.input().down)))
        {
            ed.pointer(p, press, release);
            if release {
                if doc && ed.area.is_none() {
                    ed.all()
                }
                if let Some(choice) = s.picker.released(p) {
                    ed.area = Some(choice);
                    ed.touch()
                }
                ui.request_repaint_after(Duration::ZERO)
            }
        }
    }
    if !doc && !s.record {
        ed.align_to(p);
    }
    let _ = ui
        .custom_area(s.tag, Sizing::FILL, Sizing::FILL)
        .revision(ed.revision)
        .focusable()
        .response();
    result
}
impl App for Studio {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if !self.started {
            self.started = true;
            #[cfg(target_os = "macos")]
            {
                self.panel.needs_access = !unsafe { desktop::sy_authorized() };
                if self.panel.needs_access {
                    self.status = "可先修改设置或使用剪贴板贴图".into();
                }
            }
            desktop::warm();
            match Controls::new(&self.profile.hotkeys, app.waker()) {
                Ok(sys) => {
                    if let Some(path) = std::env::var_os("SHUNYING_REPORT") {
                        let _ = std::fs::write(
                            path,
                            format!(
                                "version={} hotkeys={} conflicts={} capture_access={} login={:?} missing={:?}",
                                env!("CARGO_PKG_VERSION"),
                                sys.bound_count(),
                                sys.warnings.len(),
                                !self.panel.needs_access,
                                crate::platform::login(None),
                                sys.warnings
                            ),
                        );
                    }
                    if !sys.warnings.is_empty() {
                        self.hidden = false
                    }
                    self.controls = Some(sys);
                    trace("ready".into());
                }
                Err(e) => {
                    self.status = e;
                    self.hidden = false;
                }
            }
            if !self.hidden {
                self.show(app)
            }
        } else if app.reopened() && self.editor.is_none() && self.worker.is_none() {
            self.show(app)
        }
        #[cfg(target_os = "macos")]
        if self.editor.is_some()
            || self.worker.is_some()
            || self.panel.needs_access
            || self.controls.as_ref().is_none_or(|s| !s.shot_ready())
        {
            self.menu = None;
        } else if self.menu.as_ref().is_none_or(|m| {
            m.key != self.profile.hotkeys.capture
                || m.cursor != self.profile.capture_cursor
                || m.hdr != self.profile.hdr
                || m.multi != self.profile.all_displays
        }) {
            self.menu = menu_capture::Observer::new(
                self.profile.hotkeys.capture.clone(),
                self.profile.capture_cursor,
                self.profile.hdr,
                self.profile.all_displays,
                self.sender.clone(),
                app.waker(),
            )
        }
        if self.quitting && self.worker.is_none() {
            app.quit();
            return;
        }
        while let Ok(msg) = self.receiver.try_recv() {
            self.receive(app, msg)
        }
        let events: Vec<_> = self
            .controls
            .iter()
            .flat_map(|c| c.events.try_iter())
            .chain(self.action.take())
            .collect();
        for command in events {
            self.dispatch(app, command)
        }
        if let Some(dest) = self.pending_save.take() {
            self.run(app, None, move |_| dest.write().map(Reply::Done))
        }
        if let Some((op, item)) = self.task.take() {
            self.operate(app, op, item)
        }
        if let Some(intent) = self.todo.take() {
            self.complete(app, intent)
        }
        if let Some(ink) = self.active_ink() {
            ink.sync(app)
        } else {
            live::close(app)
        }
        if let Some(ink) = &self.recording
            && let Some(controls) = &self.controls
        {
            let rate = ink.feed.rate();
            if rate != self.last_rate {
                self.last_rate = rate;
                let _ = controls._tray.set_tooltip(Some(format!(
                    "瞬影 · 录制中  {rate}/{} fps",
                    self.profile.recording.rate()
                )));
            }
        }
        let pinned = self.pins.len();
        self.pins
            .retain(|p| app.windows().contains(&p.id) || p.initial());
        if pinned != self.pins.len() {
            self.refresh_menu()
        }
    }
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let id = ui.window();
        if id == panorama::frame_id() {
            if let Some(ctrl) = &mut self.panorama {
                if !ctrl.attach_frame(ui) {
                    self.action = Some(Action::CancelCapture);
                    ui.waker().wake();
                }
            } else {
                ui.close_window()
            }
            return;
        }
        if id == panorama::id() {
            if let Some(ctrl) = &mut self.panorama {
                if ctrl.ui(ui) {
                    self.action = Some(Action::End);
                    ui.waker().wake()
                }
            } else {
                ui.close_window()
            }
            return;
        }
        if live::is_live(id) {
            let keys = self.profile.hotkeys.tools.clone();
            if let Some(ink) = self.active_ink() {
                ink.ui(ui, &keys)
            } else {
                ui.close_window()
            }
            return;
        }
        if id == Window::MAIN {
            self.home(ui)
        } else if self.editor.as_ref().is_some_and(|s| s.id() == id)
            || self.others.iter().any(|s| s.id() == id)
        {
            let Some(active) = &mut self.editor else {
                ui.close_window();
                return;
            };
            if let Some(i) = self.others.iter().position(|s| s.id() == id) {
                let other = &mut self.others[i];
                other.attach(ui);
                let inside = desktop::cursor(other.screen).is_some();
                if !active.editor.dragging()
                    && (ui.input().pressed || active.editor.area.is_none() && inside)
                {
                    std::mem::swap(active, other);
                    active.editor.touch();
                    ui.focus_window();
                    other.editor.area = None;
                    other.editor.align_to(None);
                    other.editor.touch();
                    ui.waker().wake();
                } else {
                    if ui.take_key(Key::Escape) {
                        self.todo = Some(Intent::Cancel);
                        ui.waker().wake()
                    }
                    ui.custom_area(other.tag, Sizing::FILL, Sizing::FILL)
                        .revision(other.editor.revision);
                    return;
                }
            }
            if let Some(done) = canvas(ui, active, &self.profile) {
                if done == Intent::Ocr && active.readout.is_none() {
                    active.reader.show();
                    ui.request_repaint()
                } else {
                    self.todo = Some(done);
                    ui.waker().wake()
                }
            }
        } else if id == pin::popup() {
            if let Some(p) = self.pins.iter_mut().find(|p| Some(p.id) == self.menu_pin) {
                if let Some(op) = p.menu(ui) {
                    self.task = Some((op, Item::Image(p.data.clone())));
                    ui.waker().wake()
                }
            } else {
                ui.close_window()
            }
        } else if let Some((idx, p)) = self.pins.iter_mut().enumerate().find(|(_, p)| p.id == id)
            && let Some(op) = p.ui(ui, idx as u32 + 2, &mut self.menu_pin)
        {
            self.task = Some((op, Item::Image(p.data.clone())));
            ui.waker().wake()
        }
    }
    fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, bounds: Rect) {
        if tag == panorama::FRAME_TAG {
            panorama::outline(frame, bounds);
            return;
        }
        if tag == 10001 || tag == 10002 {
            if let Some(ink) = self.active_ink() {
                ink.paint(frame, bounds, tag == 10002)
            }
            return;
        }
        if tag == 1 || tag >= 20000 {
            if let Some(s) = self
                .editor
                .iter()
                .chain(self.others.iter())
                .find(|s| s.tag == tag)
            {
                if let Some(img) = &s.fallback {
                    frame.pixels_scaled(
                        s.editor.image_rect(),
                        s.editor.base.w,
                        s.editor.base.h,
                        img,
                        bounds,
                    )
                }
                if self.editor.as_ref().is_some_and(|v| v.tag == tag)
                    && s.editor.area.is_none()
                    && s.workspace.is_none()
                {
                    s.picker.paint(frame, bounds, s.record)
                }
                s.editor.preview(frame, bounds);
                if let Some(ws) = &s.workspace {
                    ws.draw(
                        &mut Canvas {
                            f: frame,
                            clip: bounds,
                        },
                        &s.editor,
                    )
                }
                if s.reader.active {
                    s.reader.paint(frame, s.editor.zoom, s.editor.offset);
                    return;
                }
                s.palette.draw(
                    &mut Canvas {
                        f: frame,
                        clip: bounds,
                    },
                    &s.editor,
                    s.record,
                    s.workspace.is_some(),
                );
            }
        } else if let Some(p) = self.pins.get((tag - 2) as usize) {
            p.paint(frame, bounds)
        }
    }
    fn close_requested(&mut self, window: Window) -> bool {
        if window == Window::MAIN {
            if matches!(self.page, Page::Save(_)) {
                self.page = Page::Home;
                self.pending_save = None;
            }
            self.listen = None;
            self.keys = None;
        }
        if window == panorama::id() || window == panorama::frame_id() {
            if let Some(ctrl) = &self.panorama {
                ctrl.port.cancel()
            }
            if let Some(worker) = &self.worker {
                worker.stop.store(true, Ordering::Relaxed)
            }
            return true;
        }
        if live::is_live(window) {
            if let Some(ink) = self.active_ink() {
                if window == live::bar() {
                    ink.toolbar = false
                } else {
                    ink.ed.choose(Tool::Crop)
                }
            }
            return true;
        }
        if self
            .editor
            .iter()
            .chain(self.others.iter())
            .any(|s| s.id() == window)
        {
            self.todo = Some(Intent::Cancel)
        }
        if window == Window::MAIN && self.controls.is_none() {
            self.quitting = true
        }
        true
    }
}

#[cfg(test)]
mod screens_test {
    use super::*;
    use cpui::{Context, Offscreen};
    #[test]
    fn navigation_and_dashboard_actions_across_scales() {
        for (w, h, scale) in [(772., 536., 1.), (844., 562., 1.5), (912., 640., 2.)] {
            let (tx, rx) = mpsc::channel();
            let mut studio = Studio::new(std::env::temp_dir(), Settings::default(), false, tx, rx);
            let mut ctx = Context::new(theme());
            let mut off = Offscreen::new(w, h, scale).unwrap();
            let mut click = |app: &mut Studio, x: f32, y: f32| {
                for _ in 0..3 {
                    ctx.frame(&mut off, app);
                }
                ctx.input.pointer = Some((x, y));
                ctx.input.pressed = true;
                ctx.input.down = true;
                ctx.frame(&mut off, app);
                ctx.input.down = false;
                ctx.input.released = true;
                ctx.frame(&mut off, app);
            };
            for (i, op) in [Action::Shot, Action::Film, Action::Paste, Action::Ink]
                .into_iter()
                .enumerate()
            {
                let x = 192. + (w - 216.) * (i as f32 + 0.5) / 4.;
                click(&mut studio, x, 105.);
                assert_eq!(studio.action.take(), Some(op));
            }
            click(&mut studio, 66., 305.);
            assert_eq!(studio.tab(), Tab::Keys);
            click(&mut studio, 68., 107.);
            assert_eq!(studio.tab(), Tab::Desk);
            click(&mut studio, 64., 155.);
            assert_eq!(studio.tab(), Tab::Library);
        }
    }
    #[test]
    fn pages_and_archive() {
        let sample = Scene::chart();
        let home = std::env::temp_dir().join(format!(
            "shunying-ui-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut profile = Settings::load(&home).unwrap();
        profile.history = true;
        crate::archive::store(&home, &sample, &profile, &sample.encode(92).unwrap()).unwrap();
        let (sender, receiver) = mpsc::channel();
        let mut studio = Studio::new(home.clone(), profile, false, sender, receiver);
        let mut ctx = Context::new(theme());
        let mut off = Offscreen::new(chrome::W, chrome::H, 1.5).unwrap();
        let mut render = |app: &mut Studio, tag: &str| {
            for _ in 0..4 {
                ctx.frame(&mut off, app);
            }
            if let Some(out) = std::env::var_os("SHUNYING_TEST_PANEL") {
                let path = PathBuf::from(out);
                std::fs::create_dir_all(&path).unwrap();
                let snapshot = off.snapshot();
                let bytes: Vec<_> = snapshot
                    .pixels
                    .iter()
                    .flat_map(|n| [(n >> 16) as u8, (n >> 8) as u8, *n as u8])
                    .collect();
                image::save_buffer(
                    path.join(format!("{tag}.png")),
                    &bytes,
                    snapshot.width,
                    snapshot.height,
                    image::ColorType::Rgb8,
                )
                .unwrap();
            }
        };
        render(&mut studio, "panel");
        crate::locale::select("en-US");
        render(&mut studio, "english");
        crate::locale::select("zh-CN");
        studio.keys = Some(studio.profile.hotkeys.clone());
        render(&mut studio, "keys");
        studio.keys = None;
        studio.page = Page::Library(Library::open(&home));
        render(&mut studio, "history");
        for n in 0..5 {
            let mut pic = Scene::chart();
            for v in &mut pic.pixels {
                v[n % 3] *= 0.3;
                v[(n + 1) % 3] *= 0.45;
            }
            crate::archive::store(&home, &pic, &studio.profile, &pic.encode(90).unwrap()).unwrap()
        }
        studio.page = Page::Library(Library::open(&home));
        render(&mut studio, "many");
        studio.page = Page::Prefs(Preferences::new(&studio.profile));
        render(&mut studio, "preferences");
        if let Page::Prefs(p) = &mut studio.page {
            p.other = true
        }
        render(&mut studio, "ocrSettings");
        studio.profile.ocr.external = true;
        render(&mut studio, "external");
        studio.profile.ocr.external = false;
        studio.page = Page::Save(crate::browser::SaveAs::new(
            "Shunying".into(),
            false,
            vec![],
            640,
            320,
        ));
        render(&mut studio, "save");
        studio.page = Page::Text(Results::new("瞬影  ·  文字识别\nSHUNYING TEST".into()));
        render(&mut studio, "text");
        std::fs::remove_dir_all(home).unwrap();
    }
}
