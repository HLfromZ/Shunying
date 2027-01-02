//! Coordinate one frozen multi-display capture from initial input to export.
use super::*;
#[cfg(not(target_os = "linux"))]
pub(super) fn freeze(
    screens: Vec<Screen>,
    cursor: bool,
    hdr: bool,
    record: bool,
    began: Instant,
    preloaded: Option<Vec<crate::platform::Target>>,
) -> Job {
    let early = preloaded.is_some();
    let targets = preloaded.unwrap_or_else(|| crate::platform::windows(!record));
    let targets = targets.as_slice();
    let mut images = std::thread::scope(|scope| {
        // Spawn every monitor before waiting for the first result.
        let mut pending = Vec::with_capacity(screens.len());
        for (i, s) in screens.into_iter().enumerate() {
            pending.push(scope.spawn(move || {
                let mut frame = s.freeze(cursor && i == 0)?;
                if !hdr && !record {
                    frame.sdr()
                }
                let list = if early && i == 0 { &[][..] } else { targets };
                let mut view = ready(s, frame, record, Some(list), began);
                if i != 0 {
                    view.tag = 20000 + i as u32;
                }
                Ok::<_, String>(view)
            }));
        }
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
pub(super) fn ready(
    target: Screen,
    image: Scene,
    record: bool,
    windows: Option<&[crate::platform::Target]>,
    began: Instant,
) -> Session {
    let mut screen_image = Surface::prepare(&image);
    if windows.is_none() {
        screen_image.checkerboard(image.w);
    }
    session(target, image, record, windows, began, Some(screen_image))
}
fn session(
    target: Screen,
    image: Scene,
    record: bool,
    windows: Option<&[crate::platform::Target]>,
    began: Instant,
    buffer: Option<Surface>,
) -> Session {
    let mut editor = Editor::new(Arc::new(image), 1. / target.scale);
    let workspace = windows.is_none().then(|| {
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
        #[cfg(target_os = "linux")]
        portal: None,
        tag: 1,
        companions: Vec::new(),
        palette: Default::default(),
        editor,
        screen: target,
        scroll_source: None,
        waiting: buffer.is_none(),
        positioned: false,
        screen_image: buffer,
        picker: crate::picker::Picker::new(target, windows.unwrap_or_default()),
        reader: Default::default(),
        readout: None,
        scanner: None,
        record,
        workspace,
        began,
        fallback: None,
    }
}
impl Studio {
    pub(super) fn start_capture(&mut self, app: &mut AppControl<'_>, record: bool) {
        let began = Instant::now();
        let mut screens = desktop::monitors();
        if !self.profile.all_displays && !cfg!(target_os = "linux") {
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
        if let Some(ink) = &mut self.desk {
            ink.pause();
            live::close(app)
        }
        let hdr = self.profile.hdr;
        let cursor = !record && self.profile.capture_cursor;
        let panel_visible = app.is_window_visible(Window::MAIN);
        let hide_for_recording = record && panel_visible;
        if hide_for_recording {
            app.hide_window(Window::MAIN)
        }
        // Early selection excludes the entire app to avoid capturing the new
        // canvas. With the panel or pins visible, freeze before opening it.
        #[cfg(target_os = "macos")]
        let early = {
            let s = screens[0];
            (!record
                && !cursor
                && !panel_visible
                && self.pins.is_empty()
                && self.desk.is_none()
                && desktop::early(s.id))
            .then_some(s)
        };
        #[cfg(not(target_os = "macos"))]
        let early: Option<Screen> = None;
        let preloaded = early.map(|_| crate::platform::windows(false));
        let mode = if let Some(s) = early {
            #[cfg(not(target_os = "linux"))]
            if let Some(c) = &mut self.controls {
                c.capture_escape(true)
            }
            let empty = Scene {
                w: s.w,
                h: s.h,
                pixels: Vec::new(),
            };
            let mut ed = session(s, empty, false, preloaded.as_deref(), began, None);
            ed.editor.apply_preferences(&self.profile.annotations);
            ed.open(app);
            self.editor = Some(ed);
            Work::Early(None)
        } else {
            Work::Freeze
        };
        #[cfg(target_os = "linux")]
        let record_cursor = self.profile.recording.cursor;
        self.run(app, mode, move |_| {
            if hide_for_recording {
                thread::sleep(Duration::from_millis(70))
            }
            #[cfg(target_os = "linux")]
            {
                let _ = preloaded;
                let (screen, mut image, source) =
                    crate::linux::freeze(&screens, if record { record_cursor } else { cursor })?;
                if !hdr && !record {
                    image.sdr()
                }
                let mut s = ready(
                    screen,
                    image,
                    record,
                    Some(&crate::platform::windows(!record)),
                    began,
                );
                s.portal = Some(source);
                Ok(Reply::Editor(Box::new(s)))
            }
            #[cfg(not(target_os = "linux"))]
            freeze(screens, cursor, hdr, record, began, preloaded)
        });
    }
    pub(super) fn complete(&mut self, app: &mut AppControl<'_>, intent: Intent) {
        if let Some(Work::Early(queued)) = self.worker.as_mut().map(|job| &mut job.mode) {
            *queued = Some(intent);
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
            Self::show(app);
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
            let mut ink = Ink::new(screen, area, true);
            ink.ed.hdr_enabled = mode.hdr && mode.format != crate::settings::RecordingFormat::Gif;
            ink.ed.apply_preferences(&self.profile.annotations);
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
            #[cfg(not(target_os = "linux"))]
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
        self.run(app, Work::for_intent(intent), move |stop| match intent {
            Intent::Record => {
                drop(session.editor);
                thread::sleep(Duration::from_millis(110));
                let dest = opts
                    .names
                    .recording
                    .destination(&dir, mode.format.extension())?;
                crate::media::run(
                    screen,
                    area,
                    mode,
                    dest,
                    &stop,
                    None,
                    feed,
                    #[cfg(target_os = "linux")]
                    session.portal,
                )
                .map(Reply::Done)
            }
            Intent::Scroll => {
                let base = session.editor.base.crop(area)?;
                drop(session.editor);
                let (img, task) = pan.unwrap().collect(
                    screen,
                    area,
                    base,
                    &stop,
                    wake,
                    opts.hdr,
                    #[cfg(target_os = "linux")]
                    session.portal,
                )?;
                let op = match task {
                    Intent::Save => Operation::Save,
                    Intent::Copy => Operation::Copy,
                    Intent::Pin => Operation::Pin,
                    Intent::Cancel => return Ok(Reply::Cancel),
                    _ => {
                        let mut result = ready(screen, img, false, None, Instant::now());
                        result.scroll_source = Some(area);
                        return Ok(Reply::Editor(Box::new(result)));
                    }
                };
                output(&home, &opts, op, Arc::new(img), screen, true, Some(area))
            }
            _ => {
                let img = session.editor.finish_shared()?;
                let op = match intent {
                    Intent::Save | Intent::Png => Operation::Save,
                    Intent::Copy => Operation::Copy,
                    Intent::Pin => Operation::Pin,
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
}
pub(super) fn canvas(ui: &mut Ui<'_>, s: &mut Session, prefs: &mut Settings) -> Option<Intent> {
    let tool_keys = &prefs.hotkeys.tools;
    s.attach(ui);
    if s.palette.bindings != *tool_keys {
        s.palette.bindings.clone_from(tool_keys)
    }
    let doc = s.workspace.is_some();
    let ed = &mut s.editor;
    ed.hdr_enabled = prefs.hdr;
    let reported = ui.pointer();
    let p = if doc {
        crate::platform::local(STAGE, reported)
    } else if ed.area.is_none() && !ed.dragging() {
        // Hover uses current screen coordinates, including the first frame
        // before any move. A press belongs to its original event position.
        if ui.input().pressed {
            reported.or_else(|| desktop::cursor(s.screen))
        } else {
            desktop::cursor(s.screen).or(reported)
        }
    } else {
        #[cfg(any(windows, target_os = "linux"))]
        let reported = reported.or_else(|| desktop::cursor(s.screen));
        reported
    };
    if let Some(panel) = &mut s.scanner
        && let Some(a) = ed.area
    {
        let region = Rect::new(
            a.x as f32 * ed.zoom + ed.offset.0,
            a.y as f32 * ed.zoom + ed.offset.1,
            a.w as f32 * ed.zoom,
            a.h as f32 * ed.zoom,
        );
        match panel.ui(ui, region, p) {
            crate::scanner::Action::Opened => return Some(Intent::Cancel),
            crate::scanner::Action::Back => {
                s.scanner = None;
                ed.touch();
                ui.clear_focus();
                ui.request_repaint();
            }
            crate::scanner::Action::Stay => {}
        }
        ui.custom_area(s.tag, Sizing::FILL, Sizing::FILL)
            .revision(ed.revision);
        return None;
    }
    if s.palette.choosing() {
        let pixel = p.filter(|q| {
            !s.palette.sampling() || s.workspace.as_ref().is_none_or(|ws| ws.contains(*q))
        });
        s.palette.color_input(ed, ui, pixel);
        // The magnifier must follow motion within the same image even without a button held.
        ui.custom_area(s.tag, Sizing::FILL, Sizing::FILL)
            .track_pointer()
            .revision(ed.revision);
        return None;
    }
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
            if let Some(tool) = Tool::shortcut(tool_keys, &keys) {
                ed.choose(tool);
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
                if keys.contains('q') && !tool_keys.to_ascii_lowercase().contains('q') {
                    return Some(Intent::Scan);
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
    let (result, on_bar) =
        s.palette
            .input(ed, ui, p, s.record.then_some(&mut prefs.recording), doc);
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
    if !doc {
        ed.align_to(p);
    }
    let _ = ui
        .custom_area(s.tag, Sizing::FILL, Sizing::FILL)
        .revision(ed.revision)
        .focusable()
        .response();
    result
}
