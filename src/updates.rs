//! A release source is an opt-in build setting. Lab builds have none.
//! Network access occurs only in response to the explicit check button.
use cpui::Ui;
use semver::Version;
use std::{process::Command, sync::mpsc};
type Check = Result<Option<Version>, String>;
fn project(s: &str) -> bool {
    let Some((owner, repo)) = s.split_once('/') else {
        return false;
    };
    [owner, repo].iter().all(|p| {
        !p.is_empty()
            && !p.starts_with('.')
            && p.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    })
}
fn compare(s: &[u8]) -> Check {
    let info: serde_json::Value = serde_json::from_slice(s).map_err(|_| "版本信息格式错误")?;
    let tag = info["tag_name"]
        .as_str()
        .ok_or("没有可用的版本号")?
        .trim_start_matches('v');
    let version = Version::parse(tag).map_err(|_| "无法识别版本号")?;
    Ok((version > Version::parse(env!("CARGO_PKG_VERSION")).unwrap()).then_some(version))
}
fn latest(repo: &str) -> Check {
    if !project(repo) {
        return Err("版本来源未配置".into());
    }
    let mut cmd = Command::new(if cfg!(windows) {
        r"C:\Windows\System32\curl.exe"
    } else {
        "/usr/bin/curl"
    });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let result = cmd
        .args([
            "-q",
            "--max-time",
            "15",
            "--max-filesize",
            "1048576",
            "-fsS",
            &format!("https://api.github.com/repos/{repo}/releases/latest"),
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err("没有可用的公开版本或网络不可用".into());
    }
    compare(&result.stdout)
}
#[derive(Default)]
pub struct Updates {
    pending: Option<mpsc::Receiver<Check>>,
    note: String,
    newer: bool,
}
impl Updates {
    pub fn ui(&mut self, ui: &mut Ui<'_>) {
        let repo = option_env!("SHUNYING_LAB_REPOSITORY").filter(|repo| project(repo));
        if let Some(rx) = &self.pending
            && let Ok(response) = rx.try_recv()
        {
            self.pending = None;
            self.newer = matches!(response, Ok(Some(_)));
            self.note = match response {
                Ok(Some(v)) => format!("可下载 {v}"),
                Ok(None) => "已是最新版本".into(),
                Err(e) => e,
            }
        }
        ui.row().gap(8).items_center().children(|ui| {
            ui.text(format!(
                "{}  ·  {}",
                crate::PRODUCT,
                env!("CARGO_PKG_VERSION")
            ))
            .text_size(12)
            .muted();
            if let Some(repo) = repo {
                if ui
                    .button("检查更新")
                    .small()
                    .disabled(self.pending.is_some())
                    .clicked()
                {
                    let (tx, rx) = mpsc::channel();
                    let wake = ui.waker();
                    self.pending = Some(rx);
                    self.note = "检查中…".into();
                    self.newer = false;
                    std::thread::spawn(move || {
                        let _ = tx.send(latest(repo));
                        wake.wake()
                    });
                }
                if self.newer && ui.button("查看版本").small().clicked() {
                    let url = format!("https://github.com/{repo}/releases/latest");
                    #[cfg(windows)]
                    let _ = Command::new("rundll32.exe")
                        .args(["url.dll,FileProtocolHandler", &url])
                        .spawn();
                    #[cfg(target_os = "linux")]
                    let _ = Command::new("xdg-open").arg(url).spawn();
                    #[cfg(target_os = "macos")]
                    let _ = Command::new("open").arg(url).spawn();
                }
                ui.text(&self.note).muted().text_size(12);
            } else {
                if !cfg!(feature = "installed") {
                    ui.text("独立配置  ·  未连接更新源").muted().text_size(12);
                }
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_and_versions() {
        assert!(!project(""));
        assert!(!project("org/../drafts"));
        assert!(!project("org/project?a"));
        assert!(project("org/project"));
        assert!(compare(br#"{"tag_name":"v0.0.1"}"#).unwrap().is_none());
        assert!(compare(br#"{"tag_name":"v5.0.0"}"#).unwrap().is_some());
        assert!(compare(br#"{"tag_name":"no"}"#).is_err())
    }
}
