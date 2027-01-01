use crate::{locale::t, settings::Settings, shell};
use cpui::{Key, Ui};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    prefix: String,
    suffix: String,
    date: bool,
    time: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Names {
    pub screenshot: Rule,
    pub recording: Rule,
}
impl Default for Names {
    fn default() -> Self {
        let rule = |name: &str| Rule {
            prefix: format!("{name}_"),
            suffix: String::new(),
            date: true,
            time: true,
        };
        Self {
            screenshot: rule("ScreenShot"),
            recording: rule("ScreenRecord"),
        }
    }
}

fn local_time() -> Result<[u16; 6], String> {
    unsafe extern "C" {
        fn sy_local_time(out: *mut u16) -> bool;
    }
    let mut stamp = [0; 6];
    if unsafe { sy_local_time(stamp.as_mut_ptr()) } {
        Ok(stamp)
    } else {
        Err("无法读取本地时间".into())
    }
}
pub fn valid(stem: &str) -> bool {
    if stem.is_empty()
        || stem.trim() != stem
        || stem.ends_with('.')
        || stem
            .chars()
            .any(|c| c.is_control() || r#"/\<>:"|?*"#.contains(c))
    {
        return false;
    }
    let first = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !["COM", "LPT"].iter().any(|p| {
            first.strip_prefix(p).is_some_and(|s| {
                matches!(
                    s,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}
impl Rule {
    fn stem(&self, [y, m, d, h, min, s]: [u16; 6]) -> String {
        let mut name = self.prefix.clone();
        if self.date {
            name += &format!("{y:04}{m:02}{d:02}");
        }
        if self.time {
            name += &format!("{h:02}{min:02}{s:02}");
        }
        name += &self.suffix;
        name
    }
    pub fn destination(&self, folder: &Path, extension: &str) -> Result<PathBuf, String> {
        let stem = self.stem(local_time()?);
        if !valid(&stem) {
            return Err("请在「命名与提示」检查文件名".into());
        }
        for n in 0u32.. {
            let name = if n == 0 {
                format!("{stem}.{extension}")
            } else {
                format!("{stem}_{n}.{extension}")
            };
            let path = folder.join(name);
            if !path.try_exists().map_err(|e| e.to_string())? {
                return Ok(path);
            }
        }
        unreachable!()
    }
    fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        name: &str,
        ext: &str,
        stamp: [u16; 6],
        default: Self,
    ) -> bool {
        shell::group(ui, name);
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.text(t("前缀")).muted();
            ui.text_input(&mut self.prefix)
                .aria_label(format!("{} {}", t(name), t("前缀")))
                .w_fill();
            ui.text(t("后缀")).muted();
            ui.text_input(&mut self.suffix)
                .aria_label(format!("{} {}", t(name), t("后缀")))
                .w_fill();
        });
        ui.row().w_fill().gap(20).items_center().children(|ui| {
            ui.checkbox(&mut self.date, t("日期"));
            ui.checkbox(&mut self.time, t("时间"));
            ui.spacer();
            if ui.button(t("恢复默认")).small().ghost().clicked() {
                *self = default
            }
        });
        let stem = self.stem(stamp);
        let ok = valid(&stem);
        let example = if ok {
            format!("{stem}.{ext}")
        } else {
            t("文件名无效").to_owned()
        };
        ui.text(&example)
            .w_fill()
            .truncate()
            .tooltip(&example)
            .text_color(cpui::Color::hex(if ok {
                crate::chrome::ACTIVE
            } else {
                crate::shell::DANGER
            }));
        ok
    }
}
impl Names {
    pub fn ui(&mut self, ui: &mut Ui<'_>, settings: &mut Settings) -> bool {
        let close = ui.take_key(Key::Escape);
        let stamp = local_time().unwrap_or_default();
        ui.column().p(24).w_fill().h_fill().gap(10).children(|ui| {
            shell::title(ui, "命名与提示");
            let defaults = Self::default();
            if self.screenshot.ui(
                ui,
                "截图文件名",
                if settings.png { "png" } else { "jpg" },
                stamp,
                defaults.screenshot,
            ) {
                settings.names.screenshot.clone_from(&self.screenshot);
            }
            if self.recording.ui(
                ui,
                "录屏文件名",
                settings.recording.format.extension(),
                stamp,
                defaults.recording,
            ) {
                settings.names.recording.clone_from(&self.recording);
            }
            shell::group(ui, "保存提示");
            ui.row().w_fill().gap(12).items_center().children(|ui| {
                let delay = settings.saved_seconds;
                ui.text(if delay == 0 {
                    t("手动关闭").to_owned()
                } else {
                    format!("{delay} {}", t("秒后关闭"))
                })
                .w(120);
                settings.saved_seconds = shell::level(ui, "保存提示", delay, 0..=60, true);
                if ui.button(t("恢复默认")).small().ghost().clicked() {
                    settings.saved_seconds = 3
                }
            });
            ui.text(t("拖至最左侧可改为手动关闭")).muted().text_size(12);
        });
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_names_and_collision() {
        let mut rules = Names::default();
        let now = [2027, 1, 2, 3, 4, 5];
        assert_eq!(rules.screenshot.stem(now), "ScreenShot_20270102030405");
        assert_eq!(rules.recording.stem(now), "ScreenRecord_20270102030405");
        let rule = &mut rules.screenshot;
        rule.prefix = "设计 ".into();
        rule.suffix = "_版本甲".into();
        rule.date = false;
        assert_eq!(rule.stem(now), "设计 030405_版本甲");
        rule.time = false;
        let dir = crate::settings::file(&std::env::temp_dir(), "names");
        std::fs::create_dir(&dir).unwrap();
        let file = rule.destination(&dir, "jpg").unwrap();
        std::fs::write(&file, b"first").unwrap();
        assert_eq!(
            rule.destination(&dir, "jpg").unwrap(),
            dir.join("设计 _版本甲_1.jpg")
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"first");
        std::fs::remove_dir_all(dir).unwrap();
        for bad in [
            "../foo", "C:\\foo", "..", "NUL", "con.png", "测试|", " ", "file.", "aux",
        ] {
            assert!(!valid(bad));
        }
    }
}
