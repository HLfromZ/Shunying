//! Keep the frozen selection open while decoding, including on failure.
use super::{Code, read};
use crate::{
    chrome, desktop,
    editor::P,
    locale::t,
    scene::{Area, Scene},
};
use cpui::{Color, IconName as Icon, Key, Place, Rect, Style, Ui};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Duration;

pub struct Panel {
    inbox: Option<mpsc::Receiver<Result<Vec<Code>, String>>>,
    cancelled: Arc<AtomicBool>,
    codes: Vec<Code>,
    index: usize,
    status: &'static str,
    down: Option<P>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

// The payload remains plain text. Only a user click may launch a web URL.
// Do not pass file paths, custom schemes, credentials or commands to the OS.
fn web_link(raw: &str) -> Option<url::Url> {
    let (scheme, rest) = raw.split_once("://")?;
    if (!scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http"))
        || rest.starts_with('/')
        || raw.contains('\\')
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let link = url::Url::parse(raw).ok()?;
    (link.has_host() && link.username().is_empty() && link.password().is_none()).then_some(link)
}

fn open_browser(link: &url::Url) -> bool {
    #[cfg(windows)]
    {
        unsafe extern "C" {
            fn sy_open_path(path: *const u16, reveal: bool) -> bool;
        }
        let wide: Vec<u16> = link.as_str().encode_utf16().chain([0]).collect();
        unsafe { sy_open_path(wide.as_ptr(), false) }
    }
    #[cfg(not(windows))]
    {
        let app = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        let Ok(mut child) = std::process::Command::new(app).arg(link.as_str()).spawn() else {
            return false;
        };
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        true
    }
}

#[derive(PartialEq, Eq)]
pub enum Action {
    Stay,
    Back,
    Opened,
}

impl Panel {
    pub fn start(img: Arc<Scene>, area: Area) -> Self {
        let (sender, inbox) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| read(&img, area, &flag))
                .unwrap_or_else(|_| Err("扫码未完成".to_string()));
            let _ = sender.send(result);
        });
        Self {
            inbox: Some(inbox),
            cancelled,
            codes: vec![],
            index: 0,
            status: "正在扫码…",
            down: None,
        }
    }

    fn poll(&mut self, ui: &mut Ui<'_>) {
        let Some(rx) = &self.inbox else { return };
        match rx.try_recv() {
            Ok(Ok(items)) => {
                self.codes = items;
                self.status = if self.codes.is_empty() {
                    "未发现条形码或二维码"
                } else {
                    ""
                };
            }
            Err(mpsc::TryRecvError::Empty) => {
                ui.request_repaint_after(Duration::from_millis(24));
                return;
            }
            _ => self.status = "扫码未完成",
        }
        self.inbox = None;
        ui.request_repaint();
    }

    fn change(&mut self, forward: bool) {
        if self.codes.len() < 2 {
            return;
        }
        if forward {
            self.index = (self.index + 1) % self.codes.len()
        } else {
            self.index = (self.index + self.codes.len() - 1) % self.codes.len()
        }
        self.status = "";
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>, region: Rect, p: Option<P>) -> Action {
        self.poll(ui);
        if ui.take_key(Key::Escape) || ui.input().secondary {
            return Action::Back;
        }
        if ui.take_key(Key::Left) {
            self.change(false)
        }
        if ui.take_key(Key::Right) {
            self.change(true)
        }
        let (w, h) = ui.window_size();
        let width = (w - 16.).clamp(300., 520.);
        let height = if self.codes.is_empty() { 64. } else { 202. };
        let x = (region.x + region.w * 0.5 - width * 0.5).clamp(6., (w - width - 6.).max(6.));
        let y = if region.y + region.h + height + 18. < h {
            region.y + region.h + 10.
        } else if region.y > height + 18. {
            region.y - height - 10.
        } else {
            (h - height - 14.).max(6.)
        };
        if ui.input().pressed {
            self.down = p
        }
        let start = self.down;
        let up = ui.input().released;
        if up {
            self.down = None;
        }
        let clicked = |b: cpui::Response| {
            b.clicked()
                || (up
                    && start.is_some_and(|q| chrome::hit(b.rect(), q))
                    && p.is_some_and(|q| chrome::hit(b.rect(), q)))
        };
        let mut action = Action::Stay;
        let mut copy = ui.take_key(Key::Enter) || ui.take_key(Key::Copy);
        let mut all = false;
        let count = self.codes.len();
        ui.overlay(Place::At(x, y))
            .style(Style::column().p(14).gap(10).w(width))
            .bg_surface()
            .children(|ui| {
                ui.row().items_center().gap(8).w_fill().children(|ui| {
                    ui.icon(Icon::Search).text_color(Color::hex(chrome::ACTIVE));
                    ui.heading(t("扫码")).text_size(16);
                    if let Some(item) = self.codes.get(self.index) {
                        ui.text(item.label()).muted().text_size(13);
                    } else {
                        ui.text(t(self.status)).muted().text_size(13);
                    }
                    ui.spacer();
                    if count > 1 {
                        if clicked(
                            ui.button(t("上一个"))
                                .icon(Icon::ChevronLeft)
                                .icon_only()
                                .ghost()
                                .small()
                                .response(),
                        ) {
                            self.change(false);
                        }
                        ui.text(format!("{} / {count}", self.index + 1))
                            .text_size(13);
                        if clicked(
                            ui.button(t("下一个"))
                                .icon(Icon::ChevronRight)
                                .icon_only()
                                .ghost()
                                .small()
                                .response(),
                        ) {
                            self.change(true);
                        }
                    }
                    if clicked(
                        ui.button(t("关闭"))
                            .tooltip("Esc")
                            .icon(Icon::Close)
                            .icon_only()
                            .ghost()
                            .small()
                            .response(),
                    ) {
                        action = Action::Back;
                    }
                });
                if let Some(code) = self.codes.get_mut(self.index) {
                    ui.text_input(&mut code.text)
                        .read_only()
                        .multiline(4)
                        .w_fill()
                        .response();
                    let link = web_link(&code.text);
                    ui.row().w_fill().gap(7).items_center().children(|ui| {
                        ui.text(t(self.status))
                            .text_color(Color::hex(chrome::ACTIVE))
                            .text_size(12);
                        ui.spacer();
                        if let Some(link) = link
                            && clicked(
                                ui.button(t("打开链接"))
                                    .small()
                                    .icon(Icon::ExternalLink)
                                    .response(),
                            )
                        {
                            if open_browser(&link) {
                                action = Action::Opened
                            } else {
                                self.status = "无法打开链接";
                            }
                        }
                        if count > 1 && clicked(ui.button(t("复制全部")).small().response()) {
                            all = true;
                        }
                        if clicked(
                            ui.button(t("复制"))
                                .icon(Icon::Copy)
                                .small()
                                .primary()
                                .response(),
                        ) {
                            copy = true;
                        }
                    });
                }
            });
        if (copy || all)
            && let Some(code) = self.codes.get(self.index)
        {
            let ok = if all {
                desktop::copy_text(
                    &self
                        .codes
                        .iter()
                        .map(|v| v.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            } else {
                desktop::copy_text(&code.text)
            };
            self.status = if ok { "已复制" } else { "剪贴板正忙" };
            ui.request_repaint()
        }
        action
    }
}

#[test]
fn only_explicit_web_urls_are_openable() {
    for raw in [
        "file:///tmp/demo",
        "javascript:alert(1)",
        "data:text/plain,test",
        "hello",
        "https:///host",
        "https://a:b@example.org",
        "https://example.org\ncmd",
        "https://example.org\\path",
    ] {
        assert!(web_link(raw).is_none(), "{raw}");
    }
    assert_eq!(
        web_link("https://example.org/a?x=1&y=2")
            .unwrap()
            .host_str(),
        Some("example.org")
    );
}
