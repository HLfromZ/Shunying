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
    Scan,
    Scroll,
    Record,
    Cancel,
}
struct Session {
    #[cfg(target_os = "linux")]
    portal: Option<crate::linux::Source>,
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
    scanner: Option<crate::scanner::Panel>,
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
    Copy(
        crate::clipboard::Image,
        Option<(crate::archive::Pending, Arc<Scene>)>,
    ),
    Text(String),
    SaveAs(crate::browser::SaveAs),
    Done(crate::saved::Saved),
}
type Job = Result<Reply, String>;
#[derive(Clone, Copy)]
enum Work {
    Task,
    Freeze,
    Early(Option<Intent>),
    Recording,
    Scroll,
}
impl Work {
    fn for_intent(intent: Intent) -> Self {
        match intent {
            Intent::Record => Self::Recording,
            Intent::Scroll => Self::Scroll,
            _ => Self::Task,
        }
    }
}
struct Worker {
    stop: Arc<AtomicBool>,
    mode: Work,
}
struct Studio {
    persisted: Settings,
    history: crate::archive::Writer,
    pending_save: Option<crate::browser::WriteImage>,
    save_return: Option<(Page, bool)>,
    popup: Option<crate::saved::Popup>,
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
    let folder = dir.clone();
    let days = if profile.history {
        profile.history_days
    } else {
        0
    };
    std::thread::spawn(move || {
        crate::clipboard::expire(&folder);
        crate::archive::expire(&folder, days);
    });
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
    fn scan(&mut self) {
        if let Some(area) = self.editor.area {
            self.scanner = Some(crate::scanner::Panel::start(
                Arc::clone(&self.editor.base),
                area,
            ));
            self.editor.touch();
        }
    }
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
                .fullscreen(
                    cfg!(target_os = "linux")
                        && self.workspace.is_none()
                        && std::env::var_os("WAYLAND_DISPLAY").is_some(),
                )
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
            self.fallback = buffer.present(&title, &self.editor.base);
            let ok = self.fallback.is_none();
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
impl Studio {
    fn new(
        dir: PathBuf,
        profile: Settings,
        hidden: bool,
        sender: Sender<Job>,
        receiver: Receiver<Job>,
    ) -> Self {
        Self {
            persisted: profile.clone(),
            history: Default::default(),
            pending_save: None,
            save_return: None,
            popup: None,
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
        mode: Work,
        op: impl FnOnce(Arc<AtomicBool>) -> Job + Send + 'static,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        self.worker = Some(Worker {
            stop: stop.clone(),
            mode,
        });
        if matches!(mode, Work::Recording | Work::Scroll) {
            self.refresh_menu()
        }
        worker(self.sender.clone(), app.waker(), move || op(stop))
    }
    fn refresh_menu(&self) {
        #[cfg(not(target_os = "linux"))]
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
    fn show(app: &mut AppControl<'_>) {
        app.open_window(Window::MAIN, options());
        app.focus_window(Window::MAIN)
    }
    fn notice(&mut self, app: &mut AppControl<'_>, message: String) {
        trace(message.clone());
        self.status = message;
        if !self.quitting {
            Self::show(app)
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
            let Some(key) = crate::controls::bindings(&self.profile.hotkeys)
                .into_iter()
                .find_map(|(key, a)| (a == action).then(|| key.clone()))
            else {
                return;
            };
            if let Some(i) = self.listen.take()
                && i < 5
            {
                *shell::fields(keys)[i].1 = key
            }
            return;
        }
        if action == Action::CancelCapture {
            if self.editor.is_some() {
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
                        if ink.suspended {
                            ink.ed.apply_preferences(&self.profile.annotations)
                        }
                        ink.toggle()
                    } else {
                        if let Some(ink) = &mut self.desk {
                            ink.pause()
                        }
                        let mut ink = Ink::new(target, Area::all(target.w, target.h), false);
                        ink.ed.apply_preferences(&self.profile.annotations);
                        self.desk = Some(ink);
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
                    Self::show(app)
                }
                return;
            }
            Action::History => {
                if self.worker.is_none() && self.editor.is_none() {
                    self.navigate(Tab::Library);
                    Self::show(app)
                }
                return;
            }
            Action::Panel => {
                self.navigate(Tab::Desk);
                Self::show(app);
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
                (Work::Recording, Action::Film) | (Work::Scroll, Action::End | Action::Shot) => {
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
            match desktop::paste_image() {
                Ok(pasted) => self.run(app, Work::Task, move |_| {
                    let img = pasted.decode()?;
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
        if self.popup.take().is_some() {
            app.close_window(crate::saved::window())
        }
        self.start_capture(app, action == Action::Film)
    }
    fn receive(&mut self, app: &mut AppControl<'_>, reply: Job) {
        if let Some(mut ink) = self.recording.take() {
            ink.pause();
            live::close(app)
        }
        if self.panorama.take().is_some() {
            #[cfg(not(target_os = "linux"))]
            if let Some(c) = &mut self.controls {
                c.capture_escape(false)
            }
            platform_hide_scroll(app)
        }
        let finished = self.worker.take().map(|job| job.mode);
        #[cfg(not(target_os = "linux"))]
        if let Some(c) = &self.controls {
            let _ = c._tray.set_tooltip(Some(PANEL));
        }
        self.refresh_menu();
        if self.quitting {
            app.quit();
            return;
        }
        if let Some(Work::Early(queued)) = finished {
            #[cfg(not(target_os = "linux"))]
            if let Some(c) = &mut self.controls {
                c.capture_escape(false)
            }
            #[cfg(target_os = "macos")]
            desktop::early(0);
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
                    for s in &mut self.others {
                        s.editor.apply_preferences(&self.profile.annotations);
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
                session.editor.apply_preferences(&self.profile.annotations);
                session.open(app);
                for s in &mut self.others {
                    s.editor.apply_preferences(&self.profile.annotations);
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
            Ok(Reply::Copy(mut copy, history)) => {
                #[cfg(target_os = "macos")]
                if let Err(err) = copy.publish() {
                    self.notice(app, err);
                    return;
                }
                if let Some((entry, img)) = history {
                    self.history.copy(entry, img, &mut copy)
                }
                self.status = "已复制".into()
            }
            Ok(Reply::Text(text)) => {
                self.page = Page::Text(Results::new(text));
                self.notice(app, "识别完成，可编辑或复制结果".into());
            }
            Ok(Reply::SaveAs(dialog)) => {
                let page = std::mem::replace(&mut self.page, Page::Save(dialog));
                self.save_return = Some((page, app.is_window_visible(Window::MAIN)));
                Self::show(app)
            }
            Ok(Reply::Done(saved)) => {
                trace(saved.message.clone());
                self.status = saved.message.clone();
                self.popup = Some(crate::saved::Popup::show(
                    app,
                    saved,
                    self.profile.saved_seconds,
                ));
            }
        }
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
        if matches!(op, Operation::Edit | Operation::Pin | Operation::Scan) {
            app.hide_window(Window::MAIN)
        }
        self.run(app, Work::Task, move |_| {
            let img = match item {
                Item::File(path) => {
                    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                    if op == Operation::Copy && output::unchanged(&bytes, false)?.is_some() {
                        let copy = crate::clipboard::Image::from_jpeg(
                            &dir,
                            bytes,
                            settings.clipboard_png,
                        )?;
                        return output::copy(copy, None);
                    }
                    if op == Operation::Save
                        && let Some(original) = output::unchanged(&bytes, settings.png)?
                    {
                        return output::save(&dir, &settings, bytes, original, None);
                    }
                    Arc::new(Scene::decode(&bytes)?)
                }
                Item::Image(img) => img,
            };
            output(&dir, &settings, op, img, s, false, None)
        })
    }
    fn mode(&self) -> State {
        match self.worker.as_ref().map(|j| j.mode) {
            Some(Work::Recording) => State::Recording,
            Some(Work::Scroll) => State::Scroll,
            // The panel can be in the frame. Keep its pre-capture appearance
            // while the worker guard still prevents overlapping captures.
            Some(Work::Freeze) | None => State::Idle,
            Some(_) => State::Busy,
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
            Page::Naming(_) => Tab::Naming,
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
            Tab::Naming => Page::Naming(self.profile.names.clone()),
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
                    let (page, visible) = self.save_return.take().unwrap_or((Page::Home, false));
                    self.page = page;
                    if !visible {
                        ui.hide_window()
                    }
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
            Page::Naming(names) => {
                if names.ui(ui, &mut self.profile) {
                    self.page = Page::Home;
                    ui.request_repaint()
                }
                return;
            }
            Page::Prefs(p) => {
                let before = self.profile.language.clone();
                if p.ui(ui, &mut self.profile) {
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
        let message = self
            .controls
            .as_ref()
            .and_then(|c| c.warnings.first())
            .unwrap_or(&self.status);
        #[cfg(target_os = "linux")]
        let message = if self.worker.is_none()
            && let Some(controls) = &self.controls
            && (controls.bound_count() == 0 || message == "已保存，实际按键以桌面授权为准")
            && matches!(
                message.as_str(),
                "准备就绪" | "已保存，实际按键以桌面授权为准"
            ) {
            controls.key_status()
        } else {
            message
        };
        if let Some(choice) =
            self.panel
                .dashboard(ui, &mut self.profile, mode, self.pins.len(), message)
        {
            self.choose(ui, choice)
        }
    }
    fn persist(&mut self) {
        if self.persisted == self.profile {
            return;
        }
        if let Err(error) = self.profile.save(&self.dir) {
            let message = format!("设置未保存 · {error}");
            if let Page::Prefs(p) = &mut self.page {
                p.changed = message.clone();
            }
            self.status = message;
        }
        self.persisted.clone_from(&self.profile);
    }
}
enum Item {
    File(PathBuf),
    Image(Arc<Scene>),
}
mod capture;
mod output;
mod shortcuts;
#[cfg(target_os = "macos")]
use capture::freeze;
use capture::{canvas, ready};
use output::output;
pub(crate) fn open_dir(p: &std::path::Path) {
    if let Err(e) = crate::platform::open_path(p, false) {
        trace(format!("open folder failed {e}"))
    }
}

pub(crate) fn shortcut(ui: &Ui<'_>, letter: char) -> bool {
    ui.input().shortcuts.iter().any(|k| {
        (k.mods.ctrl || k.mods.cmd)
            && matches!(k.key,cpui::KeyCode::Char(c) if c.eq_ignore_ascii_case(&letter))
    })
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
                Self::show(app)
            }
        } else if app.reopened() && self.editor.is_none() && self.worker.is_none() {
            Self::show(app)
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
            self.run(app, Work::Task, move |_| dest.write().map(Reply::Done))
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
                #[cfg(target_os = "linux")]
                let _ = controls;
                #[cfg(not(target_os = "linux"))]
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
        if id == crate::saved::window() {
            if self.popup.as_mut().is_none_or(|p| p.ui(ui)) {
                self.popup = None;
                ui.close_window()
            }
            return;
        }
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
                ink.ui(ui, &keys);
                if !ui.input().down
                    && let Some(styles) = ink.ed.changed_preferences()
                {
                    self.profile.annotations = styles;
                    self.persist();
                }
            } else {
                ui.close_window()
            }
            return;
        }
        if id == Window::MAIN {
            self.home(ui);
            if !ui.input().down {
                self.persist();
            }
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
                if active.scanner.is_some() {
                    if ui.take_key(Key::Escape) || ui.input().secondary {
                        active.scanner = None;
                        active.editor.touch();
                        ui.waker().wake();
                    }
                    ui.custom_area(other.tag, Sizing::FILL, Sizing::FILL)
                        .revision(other.editor.revision);
                    return;
                }
                if active.palette.choosing() {
                    if ui.take_key(Key::Escape) || ui.input().secondary {
                        active.palette.cancel_color(&mut active.editor);
                        ui.waker().wake();
                    }
                    ui.custom_area(other.tag, Sizing::FILL, Sizing::FILL)
                        .revision(other.editor.revision);
                    return;
                }
                if !active.editor.dragging()
                    && (ui.input().pressed || active.editor.area.is_none() && inside)
                {
                    std::mem::swap(active, other);
                    active.editor.apply_preferences(&self.profile.annotations);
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
            let done = canvas(ui, active, &mut self.profile);
            #[cfg(not(target_os = "linux"))]
            if !active.record && (active.editor.has_adjusted_ink() || active.editor.native_ink()) {
                let title = active.title();
                active
                    .editor
                    .sync_ink(&title, ui.window_size(), ui.scale_factor());
            }
            if !ui.input().down
                && let Some(styles) = active.editor.changed_preferences()
            {
                self.profile.annotations = styles;
            }
            if let Some(done) = done {
                if done == Intent::Scan {
                    active.scan();
                    ui.request_repaint()
                } else if done == Intent::Ocr && active.readout.is_none() {
                    active.reader.show();
                    ui.request_repaint()
                } else {
                    self.todo = Some(done);
                    ui.waker().wake()
                }
            }
            if !ui.input().down
                && (self.profile.recording != self.persisted.recording
                    || self.profile.annotations != self.persisted.annotations)
            {
                self.persist()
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
            && let Some(op) = p.ui(ui, idx as u32 + 2, &mut self.menu_pin, &mut self.history)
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
                if s.scanner.is_some() {
                    return;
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
        if window == crate::saved::window() {
            self.popup = None;
            return true;
        }
        if window == Window::MAIN {
            if matches!(self.page, Page::Save(_)) {
                self.page = self.save_return.take().map(|v| v.0).unwrap_or(Page::Home);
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
            click(&mut studio, 66., 267.);
            assert_eq!(studio.tab(), Tab::Naming);
            click(&mut studio, 66., 346.);
            assert_eq!(studio.tab(), Tab::Keys);
            click(&mut studio, 68., 107.);
            assert_eq!(studio.tab(), Tab::Desk);
            click(&mut studio, 64., 155.);
            assert_eq!(studio.tab(), Tab::Library);
        }
    }
    #[test]
    fn command_comma_keeps_the_current_page() {
        let (tx, rx) = mpsc::channel();
        let mut studio = Studio::new(std::env::temp_dir(), Settings::default(), false, tx, rx);
        let mut ctx = Context::new(theme());
        let mut off = Offscreen::new(chrome::W, chrome::H, 1.).unwrap();
        ctx.frame(&mut off, &mut studio);
        ctx.input.shortcuts.push(cpui::Shortcut::command(','));
        ctx.frame(&mut off, &mut studio);
        assert_eq!(studio.tab(), Tab::Desk);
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
        studio.page = Page::Naming(studio.profile.names.clone());
        render(&mut studio, "naming");
        studio.page = Page::Prefs(Preferences::new(&studio.profile));
        render(&mut studio, "preferences");
        if let Page::Prefs(p) = &mut studio.page {
            p.other = true
        }
        render(&mut studio, "ocrSettings");
        studio.profile.ocr.mode = crate::recognition::OcrMode::External;
        render(&mut studio, "external");
        studio.profile.ocr.mode = crate::recognition::OcrMode::System;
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
