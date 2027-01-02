#[cfg(target_os = "linux")]
pub use crate::linux::Controls;
use crate::settings::Keys;
use global_hotkey::hotkey::HotKey;

#[cfg(not(target_os = "linux"))]
use cpui::Waker;
#[cfg(not(target_os = "linux"))]
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
#[cfg(not(target_os = "linux"))]
use std::sync::mpsc::{self, Receiver};
#[cfg(not(target_os = "linux"))]
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Shot,
    Ink,
    ScreenInk,
    RecordInk,
    History,
    Film,
    Paste,
    Panel,
    Preferences,
    Shortcuts,
    Folder,
    End,
    CancelCapture,
    Quit,
    Pass,
    ClosePins,
}
#[cfg(not(target_os = "linux"))]
pub struct Controls {
    manager: GlobalHotKeyManager,
    escape: Option<HotKey>,
    bindings: std::sync::Arc<std::sync::Mutex<Vec<(HotKey, Action)>>>,
    pub _tray: TrayIcon,
    items: Vec<(MenuItem, String, Action)>,
    pub events: Receiver<Action>,
    pub warnings: Vec<String>,
}
pub fn bindings(k: &Keys) -> [(&String, Action); 5] {
    [
        (&k.capture, Action::Shot),
        (&k.record, Action::Film),
        (&k.pin_clipboard, Action::Paste),
        (&k.screen_ink, Action::ScreenInk),
        (&k.record_ink, Action::RecordInk),
    ]
}
pub fn allowed_tool_key(c: char) -> bool {
    c.is_ascii_alphanumeric() && !"FLSGTOP".contains(c.to_ascii_uppercase())
}
pub fn parse(spec: &str) -> Result<HotKey, String> {
    let normalized = spec
        .split('+')
        .map(|s| match s.trim().to_ascii_lowercase().as_str() {
            "option" | "⌥" => "Alt",
            "command" | "cmd" | "⌘" => "Super",
            "cmdorctrl" => {
                if cfg!(target_os = "macos") {
                    "Super"
                } else {
                    "Control"
                }
            }
            "control" | "⌃" => "Control",
            "⇧" => "Shift",
            _ => s.trim(),
        })
        .collect::<Vec<_>>()
        .join("+");
    normalized.parse::<HotKey>().map_err(|e| e.to_string())
}
pub(crate) fn validated(k: &Keys) -> Result<Vec<(HotKey, Action)>, String> {
    let tools = k.tools.to_ascii_lowercase();
    if tools.len() != 10
        || !tools.chars().all(allowed_tool_key)
        || tools
            .bytes()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != 10
    {
        return Err("工具键需为 10 个不重复的数字或字母，避开 F L S G T O P".into());
    }
    let mut next = Vec::<(HotKey, Action)>::new();
    for (label, action) in bindings(k) {
        if label.is_empty() {
            continue;
        }
        let h = parse(label).map_err(|_| format!("{label} 不是有效的组合键"))?;
        if action == Action::RecordInk && next.iter().any(|p| p.0 == h && p.1 == Action::ScreenInk)
        {
            continue;
        }
        if next.iter().any(|p| p.0 == h) {
            return Err("两个操作不能使用同一快捷键".into());
        }
        next.push((h, action))
    }
    Ok(next)
}
pub fn symbol_pixels() -> Vec<u8> {
    let mut rgb = vec![0u8; 32 * 32 * 4];
    let [_, r, g, b] = crate::chrome::ACTIVE.to_be_bytes();
    for i in 0..32 * 32 {
        let x = i % 32;
        let y = i / 32;
        let cross = |x: usize, y: usize| (3..=15).contains(&x) && (3..=6).contains(&y);
        if cross(x, y)
            || cross(31 - x, 31 - y)
            || cross(y, x)
            || cross(31 - y, 31 - x)
            || ((9..=22).contains(&y) && (28..=35).contains(&(x + y)))
        {
            rgb[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    rgb
}
#[cfg(not(target_os = "linux"))]
fn symbol() -> Result<Icon, String> {
    Icon::from_rgba(symbol_pixels(), 32, 32).map_err(|e| e.to_string())
}
#[cfg(not(target_os = "linux"))]
impl Controls {
    #[cfg(target_os = "macos")]
    pub fn shot_ready(&self) -> bool {
        self.bindings
            .lock()
            .unwrap()
            .iter()
            .any(|k| k.1 == Action::Shot)
    }
    pub fn bound_count(&self) -> usize {
        self.bindings.lock().unwrap().len()
    }
    pub fn refresh(&self, k: &Keys, film: bool, scroll: bool, pins: usize) {
        for (item, name, op) in &self.items {
            let label = match op {
                Action::Film if film => "停止录制",
                Action::Ink if film => "显示或隐藏录制标注工具栏",
                _ => name.as_str(),
            };
            let key = match op {
                Action::Shot if !scroll => &k.capture,
                Action::Film => &k.record,
                Action::End if scroll => &k.capture,
                Action::Paste => &k.pin_clipboard,
                Action::Ink if film => &k.record_ink,
                Action::Ink => &k.screen_ink,
                _ => "",
            };
            let mut caption = crate::locale::t(label).to_owned();
            let accelerator = if !key.is_empty() {
                crate::shell::hint(key)
            } else if *op == Action::Quit && cfg!(target_os = "macos") {
                crate::shell::command('Q')
            } else {
                String::new()
            };
            if !accelerator.is_empty() {
                caption.push_str(if cfg!(windows) { "\t" } else { "      " });
                caption.push_str(&accelerator)
            }
            item.set_text(caption);
            item.set_enabled(match op {
                Action::End => scroll,
                Action::Pass | Action::ClosePins => pins > 0,
                Action::Ink | Action::Film => !scroll,
                Action::Shot => !film && !scroll,
                Action::History | Action::Preferences | Action::Shortcuts | Action::Paste => {
                    !film && !scroll
                }
                _ => true,
            })
        }
    }
    pub fn replace(&mut self, k: &Keys) -> Result<(), String> {
        let next = validated(k)?;
        let mut old = self.bindings.lock().unwrap();
        let mut fresh = vec![];
        for &(key, _) in &next {
            if old.iter().any(|pair| pair.0 == key) {
                continue;
            }
            if self.manager.register(key).is_err() {
                let _ = self.manager.unregister_all(&fresh);
                return Err("快捷键已被占用，原快捷键保持不变".into());
            }
            fresh.push(key)
        }
        for &(key, _) in old.iter() {
            if !next.iter().any(|pair| pair.0 == key) {
                let _ = self.manager.unregister(key);
            }
        }
        *old = next;
        self.warnings.clear();
        Ok(())
    }
    // Reserve Escape while another app still owns keyboard focus.
    pub fn capture_escape(&mut self, on: bool) {
        if on && self.escape.is_none() {
            let key = parse("Escape").unwrap();
            if self.manager.register(key).is_ok() {
                self.escape = Some(key);
            } else {
                crate::studio::trace("Escape already assigned".into());
            }
        } else if !on && let Some(key) = self.escape.take() {
            let _ = self.manager.unregister(key);
        }
    }
    pub fn new(keys: &Keys, wake: Waker) -> Result<Self, String> {
        let (tx, events) = mpsc::channel();
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let mut bindings = vec![];
        let mut warnings = Vec::new();
        for (s, action) in self::bindings(keys) {
            if s.is_empty() {
                continue;
            }
            if action == Action::RecordInk && parse(s).ok() == parse(&keys.screen_ink).ok() {
                continue;
            }
            match parse(s) {
                Ok(h) if manager.register(h).is_ok() => bindings.push((h, action)),
                _ => warnings.push(format!("{s} 未注册，请检查按键冲突")),
            }
        }
        let dispatch = move |a| {
            if tx.send(a).is_ok() {
                wake.wake()
            }
        };
        let bindings = std::sync::Arc::new(std::sync::Mutex::new(bindings));
        let registered = bindings.clone();
        let hot = dispatch.clone();
        let escape = parse("Escape").unwrap().id();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state != HotKeyState::Pressed {
                return;
            }
            if let Some((_, action)) = registered
                .lock()
                .unwrap()
                .iter()
                .find(|(key, _)| key.id() == e.id)
            {
                hot(*action)
            } else if e.id == escape {
                hot(Action::CancelCapture)
            }
        }));
        let menu = Menu::new();
        let mut ids = vec![];
        let mut items = Vec::new();
        let mut add = |name: &str, a: Action| -> Result<MenuItem, String> {
            let it = MenuItem::new(crate::locale::t(name), true, None);
            items.push((it.clone(), name.to_owned(), a));
            menu.append(&it).map_err(|e| e.to_string())?;
            ids.push((it.id().clone(), a));
            Ok(it)
        };
        let divider = || {
            menu.append(&PredefinedMenuItem::separator())
                .map_err(|e| e.to_string())
        };
        add("截取屏幕", Action::Shot)?;
        add("开始录制", Action::Film)?;
        add("屏幕标注", Action::Ink)?;
        add("结束滚动截图", Action::End)?;
        divider()?;
        add("贴出剪贴板图片", Action::Paste)?;
        add("切换贴图鼠标穿透", Action::Pass)?;
        add("关闭全部贴图", Action::ClosePins)?;
        divider()?;
        add("打开瞬影面板", Action::Panel)?;
        add("截图历史", Action::History)?;
        add("打开目录", Action::Folder)?;
        add("偏好设置", Action::Preferences)?;
        add("快捷键", Action::Shortcuts)?;
        divider()?;
        add(
            if cfg!(feature = "installed") {
                "退出瞬影"
            } else {
                "退出实验版"
            },
            Action::Quit,
        )?;
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, action)) = ids.iter().find(|(id, _)| *id == e.id) {
                dispatch(*action)
            }
        })));
        let tray = TrayIconBuilder::new();
        #[cfg(target_os = "macos")]
        let tray = tray.with_icon_templated(symbol()?);
        #[cfg(windows)]
        let tray = tray.with_icon(symbol()?);
        let tray = tray
            .with_tooltip(crate::PRODUCT)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(true)
            .build()
            .map_err(|e| e.to_string())?;
        let result = Self {
            manager,
            escape: None,
            bindings,
            _tray: tray,
            items,
            events,
            warnings,
        };
        result.refresh(keys, false, false, 0);
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases() {
        assert_eq!(parse("Option+A").unwrap(), parse("Alt+A").unwrap());
        assert_eq!(
            parse("Control+Option+D").unwrap(),
            parse("Ctrl+Alt+D").unwrap()
        );
        assert!(parse("Ctrl+?!!").is_err());
    }
}
