//! Save receipts keep the exact output path, independent of how a status is formatted.
use crate::{chrome, desktop, locale::t, platform};
use cpui::{AppControl, Color, IconName as Icon, Key, Options, Ui, Window};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub struct Saved {
    pub path: PathBuf,
    pub message: String,
    pub warning: Option<&'static str>,
}
pub struct Popup {
    item: Saved,
    seconds: u32,
    started: Option<Instant>,
    error: Option<String>,
}
pub fn window() -> Window {
    Window::named("saved-output")
}
const WIDTH: f32 = 476.;
const HEIGHT: f32 = 154.;

impl Popup {
    pub fn show(app: &mut AppControl<'_>, item: Saved, seconds: u32) -> Self {
        let options = Options::new("Shunying | Saved")
            .size(WIDTH, HEIGHT)
            .resizable(false)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .always_on_top(true)
            .theme(crate::studio::theme());
        let options = if let Some(screen) = desktop::monitors().first() {
            let (x, y) = screen.origin();
            options.position(
                x + (screen.w as f32 / screen.scale - WIDTH - 22.).max(0.),
                y + (screen.h as f32 / screen.scale - HEIGHT - 92.).max(0.),
            )
        } else {
            options.centered()
        };
        app.open_window(window(), options);
        Self {
            item,
            seconds,
            started: None,
            error: None,
        }
    }
    pub fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        if self.seconds > 0 {
            let start = self.started.get_or_insert_with(Instant::now);
            let left = Duration::from_secs(self.seconds as u64).saturating_sub(start.elapsed());
            if left.is_zero() {
                return true;
            }
            ui.request_repaint_after(left);
        }
        let mut close = ui.take_key(Key::Escape);
        let mut launch = None;
        ui.column().w_fill().h_fill().p(16).gap(6).children(|ui| {
            let path = self.item.path.to_string_lossy();
            #[cfg(windows)]
            let path = path.replace('/', "\\");
            let file = self
                .item
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            ui.row()
                .w_fill()
                .gap(9)
                .items_center()
                .h(26)
                .children(|ui| {
                    let issue = self.error.as_deref().or(self.item.warning);
                    ui.text(issue.unwrap_or(t("已保存"))).text_color(Color::hex(
                        if issue.is_some() {
                            crate::shell::DANGER
                        } else {
                            chrome::ACTIVE
                        },
                    ));
                    ui.heading(&file)
                        .w_fill()
                        .truncate()
                        .text_size(15)
                        .tooltip(&file);
                });
            ui.text(&path)
                .w_fill()
                .line_clamp(2)
                .text_size(13)
                .muted()
                .tooltip(&path)
                .selectable();
            ui.spacer();
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.spacer();
                if ui.button(t("打开")).primary().w(100).clicked() {
                    launch = Some(false)
                }
                if ui.button(t("前往")).icon(Icon::FolderOpen).w(106).clicked() {
                    launch = Some(true)
                }
                if ui.button(t("关闭")).ghost().w(86).clicked() {
                    close = true
                }
            });
        });
        if let Some(reveal) = launch {
            match platform::open_path(&self.item.path, reveal) {
                Ok(()) => return true,
                Err(e) => {
                    self.error = Some(e);
                    self.started = None;
                    ui.request_repaint();
                }
            }
        }
        close
    }
}
