//! Single-instance desktop actions and user-approved global shortcuts.
use crate::{
    controls::{self, Action},
    settings::{Keys, Settings},
    studio,
};
use std::{
    ffi::{CString, c_char},
    fs::{File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    os::unix::net::UnixDatagram,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        mpsc::{self, Receiver, Sender},
    },
};

struct Endpoint {
    _lock: File,
    socket: UnixDatagram,
    first: Option<Action>,
}
static ENDPOINT: OnceLock<Endpoint> = OnceLock::new();
static EVENTS: OnceLock<(Sender<Action>, cpui::Waker)> = OnceLock::new();

fn action(s: &str) -> Option<Action> {
    Some(match s {
        "" | "--panel" => Action::Panel,
        "--shot" => Action::Shot,
        "--record-toggle" => Action::Film,
        "--ink" => Action::Ink,
        "--paste" => Action::Paste,
        "--history" => Action::History,
        "--folder" => Action::Folder,
        "--settings" => Action::Preferences,
        "--shortcuts" => Action::Shortcuts,
        "--pass" => Action::Pass,
        "--close-pins" => Action::ClosePins,
        "--cancel" => Action::CancelCapture,
        "--quit" => Action::Quit,
        _ => return None,
    })
}

fn endpoint(dir: &Path, command: &str) -> Result<bool, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.to_owned());
    let mut hash = DefaultHasher::new();
    dir.hash(&mut hash);
    let file = base.join(format!("shunying-{:x}.sock", hash.finish()));
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .open(file.with_extension("lock"))
        .map_err(|e| e.to_string())?;
    if lock.try_lock().is_err() {
        if command != "--background" {
            UnixDatagram::unbound()
                .and_then(|s| s.send_to(command.as_bytes(), &file))
                .map_err(|e| e.to_string())?;
        }
        return Ok(false);
    }
    if matches!(command, "--quit" | "--cancel" | "--close-pins" | "--pass") {
        return Ok(false);
    }
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    }
    let socket = UnixDatagram::bind(&file).map_err(|e| e.to_string())?;
    ENDPOINT
        .set(Endpoint {
            _lock: lock,
            socket,
            first: action(command),
        })
        .map_err(|_| "重复初始化")?;
    Ok(true)
}

pub fn dispatch(command: &str, dir: &Path, prefs: &Settings) -> Option<Result<String, String>> {
    if action(command).is_none() && command != "--background" {
        return None;
    }
    Some(endpoint(dir, command).and_then(|start| {
        if start {
            // Only the owner starts the display thread. Finish GTK/X11
            // initialization before CPUI starts using the window system.
            unsafe extern "C" {
                fn sy_linux_start();
            }
            unsafe { sy_linux_start() }
            studio::launch(dir.to_owned(), prefs.clone(), true, None)?;
        }
        Ok(String::new())
    }))
}

fn activate(a: Action) {
    if let Some((tx, waker)) = EVENTS.get()
        && tx.send(a).is_ok()
    {
        waker.wake()
    }
}

extern "C" fn portal_event(n: u32) {
    if let Some(&a) = [
        Action::Shot,
        Action::Film,
        Action::Paste,
        Action::ScreenInk,
        Action::RecordInk,
    ]
    .get(n as usize)
    {
        activate(a)
    } else if let Some((_, waker)) = EVENTS.get() {
        waker.wake()
    }
}
fn trigger(spec: &str) -> String {
    spec.split('+')
        .map(str::trim)
        .map(|v| match v.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmdorctrl" | "⌃" => "CTRL".into(),
            "alt" | "option" | "⌥" => "ALT".into(),
            "cmd" | "super" | "command" | "⌘" => "LOGO".into(),
            "shift" | "⇧" => "SHIFT".into(),
            _ if v.len() == 1 => v.to_ascii_lowercase(),
            _ => v.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub struct Controls {
    pub events: Receiver<Action>,
    pub warnings: Vec<String>,
}
impl Controls {
    pub fn new(keys: &Keys, wake: cpui::Waker) -> Result<Self, String> {
        let (send, events) = mpsc::channel();
        EVENTS.set((send, wake)).map_err(|_| "重复初始化")?;
        let configured = ENDPOINT.get();
        if let Some(ep) = configured {
            let socket = ep.socket.try_clone().map_err(|e| e.to_string())?;
            std::thread::spawn(move || {
                let mut buf = [0u8; 64];
                while let Ok(n) = socket.recv(&mut buf) {
                    if let Ok(s) = std::str::from_utf8(&buf[..n])
                        && let Some(a) = action(s)
                    {
                        activate(a)
                    }
                }
            });
            if let Some(a) = ep.first {
                activate(a)
            }
        }
        let controls = Self {
            events,
            warnings: vec![],
        };
        if configured.is_some() && cfg!(feature = "installed") {
            controls.configure(keys, false)?;
        }
        Ok(controls)
    }
    fn configure(&self, k: &Keys, interactive: bool) -> Result<(), String> {
        unsafe extern "C" {
            fn sy_keys(
                triggers: *const *const c_char,
                interactive: bool,
                notify: extern "C" fn(u32),
            );
        }
        let mut triggers = Vec::new();
        for (spec, _) in controls::bindings(k) {
            let t = trigger(spec);
            let v = CString::new(t).map_err(|e| e.to_string())?;
            if triggers.contains(&v) {
                triggers.push(CString::default())
            } else {
                triggers.push(v)
            }
        }
        let ptrs: Vec<_> = triggers.iter().map(|v| v.as_ptr()).collect();
        unsafe { sy_keys(ptrs.as_ptr(), interactive, portal_event) }
        Ok(())
    }
    pub fn replace(&mut self, keys: &Keys) -> Result<(), String> {
        controls::validated(keys)?;
        self.configure(keys, true)
    }
    pub fn bound_count(&self) -> usize {
        unsafe extern "C" {
            fn sy_key_count() -> u32;
        }
        unsafe { sy_key_count() as usize }
    }
    pub fn key_status(&self) -> &'static str {
        unsafe extern "C" {
            fn sy_key_status() -> i32;
        }
        match unsafe { sy_key_status() } {
            -2 => "未启用全局快捷键，可从应用菜单启动截图和录屏",
            -1 => "等待桌面确认快捷键…",
            0 => "首次设置全局快捷键，请到「快捷键」点「保存并应用」",
            1 => "已关闭全局快捷键",
            _ => "已启用全局快捷键，实际按键以桌面设置为准",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portal_triggers_and_desktop_actions() {
        assert_eq!(trigger("Ctrl + Shift + P"), "CTRL+SHIFT+p");
        assert_eq!(trigger("Option+A"), "ALT+a");
        assert_eq!(trigger("⌃+⌥+D"), "CTRL+ALT+d");
        for line in include_str!("../../linux/dev.shunying.Shunying.desktop").lines() {
            if let Some(command) = line.strip_prefix("Exec=shunying ") {
                assert!(action(command).is_some(), "{command}");
            }
        }
    }
}
