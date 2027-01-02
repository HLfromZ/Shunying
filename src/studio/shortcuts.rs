use super::*;
impl Studio {
    pub(super) fn shortcuts(&mut self, ui: &mut Ui<'_>) {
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
                if keys.tools.len() == 10
                    && keys.tools.is_ascii()
                    && crate::controls::allowed_tool_key(c)
                {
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
                if cfg!(target_os = "linux") {
                    "保存并应用后，请在桌面授权窗口确认。实际按键以系统设置为准"
                } else {
                    "点按键位即可重设。屏幕标注和录制标注可以共用组合键。"
                }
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
                            #[cfg(not(target_os = "linux"))]
                            if let Some(c) = &self.controls {
                                c.refresh(keys, false, false, self.pins.len())
                            }
                            self.status = if cfg!(target_os = "linux") {
                                "已保存，实际按键以桌面授权为准"
                            } else {
                                "快捷键已更新"
                            }
                            .into();
                            close = true
                        }
                        Err(e) => self.status = e,
                    }
                }
                if !cfg!(target_os = "macos") && cancel(ui) {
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
}
