use super::*;
use crate::{
    locale::t,
    settings::{RecordingConfig, RecordingFormat},
    shell,
};

pub(super) const WIDTH: f32 = 624.;
pub(super) const HEIGHT: f32 = 140.;

pub(super) fn options(
    ui: &mut Ui<'_>,
    r: Rect,
    config: &mut RecordingConfig,
    press: Option<(f32, f32)>,
    p: Option<(f32, f32)>,
) {
    let released = ui.input().released;
    let clicked = |b: &cpui::Response| {
        b.clicked()
            || (released
                && press.is_some_and(|at| hit(b.rect(), at))
                && p.is_some_and(|at| hit(b.rect(), at)))
    };
    let toggle = |ui: &mut Ui<'_>, flag: &mut bool, label: &str| {
        let before = *flag;
        let b = ui.checkbox(flag, t(label)).response();
        if clicked(&b) {
            *flag = !before
        }
    };
    ui.overlay(Place::At(r.x + 14., r.y + 54.))
        .style(Style::column().w(r.w - 28.).gap(6))
        .children(|ui| {
            ui.row()
                .items_center()
                .w_fill()
                .gap(7)
                .h(34)
                .children(|ui| {
                    for (format, label) in [
                        (RecordingFormat::Mp4, "MP4"),
                        (RecordingFormat::Gif, "GIF"),
                        (RecordingFormat::Avif, "AVIF"),
                    ] {
                        let b = ui.button(label).small().w(55);
                        let b = if config.format == format {
                            b.primary()
                        } else {
                            b
                        };
                        if clicked(&b.response()) {
                            config.format = format
                        }
                    }
                    ui.spacer();
                    if config.format != RecordingFormat::Gif {
                        toggle(ui, &mut config.hdr, "HDR");
                    } else {
                        ui.text("SDR").muted();
                    }
                    toggle(ui, &mut config.cursor, "鼠标指针");
                    if config.format == RecordingFormat::Mp4 {
                        toggle(ui, &mut config.system_audio, "系统声音");
                        toggle(ui, &mut config.microphone, "麦克风");
                    } else {
                        ui.text(t("动态图片不含声音")).text_size(12).muted();
                    }
                });
            ui.row()
                .w_fill()
                .items_center()
                .gap(16)
                .h(34)
                .children(|ui| {
                    let control =
                        |ui: &mut Ui<'_>, label: &str, n: u32, limit: u32, suffix: &str| {
                            let mut next = n;
                            ui.row().w_fill().items_center().gap(6).children(|ui| {
                                ui.text(t(label)).text_size(13).muted();
                                ui.text(format!("{n}{suffix}"))
                                    .text_color(Color::hex(ACTIVE))
                                    .w(56);
                                if clicked(&ui.button("−").small().w(26).response()) {
                                    next = next.saturating_sub(1).max(1)
                                }
                                next = shell::slider(ui, label, next, 1..=limit, true, press, p);
                                if clicked(&ui.button("+").small().w(26).response()) {
                                    next = (next + 1).min(limit)
                                }
                            });
                            next
                        };
                    config.set_rate(control(ui, "帧率", config.rate(), 60, " fps"));
                    config.quality = control(ui, "质量", config.quality.into(), 100, "%") as u8;
                });
        });
}
