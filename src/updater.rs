//! Manual opt-in version checker and downloader via GitHub Releases.
//!
//! Zero background networking: network access ONLY occurs when the user explicitly
//! clicks "Check for Updates" or "Download Update" in Settings.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use cpui::Waker;
use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_URL: &str = "https://github.com/fensu/dazi";
pub const RELEASES_URL: &str = "https://github.com/fensu/dazi/releases";
const LATEST_API_URL: &str = "https://api.github.com/repos/fensu/dazi/releases/latest";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub notes: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateOutcome {
    UpToDate { latest: String },
    Available(ReleaseInfo),
    Downloaded(PathBuf),
    Error(String),
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// Parses a `vX.Y.Z` or `X.Y.Z` version string into `(major, minor, patch)`.
pub fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let core = s
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => latest.trim_start_matches(['v', 'V']) != current.trim_start_matches(['v', 'V']),
    }
}

/// Picks the best release asset filename for the current OS and CPU architecture.
fn pick_platform_asset(assets: &[GhAsset]) -> Option<(String, String)> {
    let preferred: &[&str] = if cfg!(target_os = "windows") {
        &["windows-x86_64.exe", "windows-x86_64.zip", ".exe"]
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        &["macos-arm64.dmg", "macos-arm64.tar.gz"]
    } else if cfg!(target_os = "macos") {
        &["macos-x86_64.dmg", "macos-x86_64.tar.gz"]
    } else {
        &["linux-x86_64.tar.gz", "linux"]
    };

    for pat in preferred {
        if let Some(a) = assets.iter().find(|a| a.name.contains(pat)) {
            return Some((a.name.clone(), a.browser_download_url.clone()));
        }
    }
    None
}

fn curl_command() -> Command {
    let mut cmd = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Spawns a one-shot background thread to query the latest GitHub Release.
pub fn spawn_check_update(waker: Waker) -> Receiver<UpdateOutcome> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("dazi-update-check".into())
        .spawn(move || {
            let result = check_latest_blocking();
            let _ = tx.send(result);
            waker.wake();
        })
        .ok();
    rx
}

fn check_latest_blocking() -> UpdateOutcome {
    let output = curl_command()
        .args([
            "-fsSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: dazi/{CURRENT_VERSION}"),
            LATEST_API_URL,
        ])
        .output();

    let out = match output {
        Ok(o) => o,
        Err(e) => return UpdateOutcome::Error(format!("curl failed: {e}")),
    };

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        let detail = if stderr.is_empty() {
            format!("HTTP status {}", out.status)
        } else {
            stderr
        };
        return UpdateOutcome::Error(detail);
    }

    let release: GhRelease = match serde_json::from_slice(&out.stdout) {
        Ok(r) => r,
        Err(e) => return UpdateOutcome::Error(format!("Invalid JSON: {e}")),
    };

    let version = release.tag_name.trim_start_matches(['v', 'V']).to_owned();
    if is_newer(&version, CURRENT_VERSION) {
        let (asset_name, asset_url) = match pick_platform_asset(&release.assets) {
            Some((n, u)) => (Some(n), Some(u)),
            None => (None, None),
        };
        let notes = release
            .body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(4)
            .collect::<Vec<_>>()
            .join(" · ");
        UpdateOutcome::Available(ReleaseInfo {
            version,
            tag: release.tag_name,
            html_url: release.html_url,
            notes,
            asset_name,
            asset_url,
        })
    } else {
        UpdateOutcome::UpToDate { latest: version }
    }
}

/// Downloads a release asset into `<data_dir>/updates/<filename>` on a background thread.
pub fn spawn_download_asset(
    url: String,
    dest: PathBuf,
    waker: Waker,
) -> Receiver<UpdateOutcome> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("dazi-update-dl".into())
        .spawn(move || {
            let outcome = download_blocking(&url, &dest);
            let _ = tx.send(outcome);
            waker.wake();
        })
        .ok();
    rx
}

fn download_blocking(url: &str, dest: &PathBuf) -> UpdateOutcome {
    if let Some(parent) = dest.parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        return UpdateOutcome::Error(e.to_string());
    }
    let tmp = dest.with_extension("download");
    let output = curl_command()
        .args([
            "-fsSL",
            "--max-time",
            "120",
            "-H",
            &format!("User-Agent: dazi/{CURRENT_VERSION}"),
            "-o",
        ])
        .arg(&tmp)
        .arg(url)
        .output();

    match output {
        Ok(o) if o.status.success() => {
            if std::fs::rename(&tmp, dest).is_err() {
                if let Err(e) = std::fs::copy(&tmp, dest) {
                    return UpdateOutcome::Error(e.to_string());
                }
                let _ = std::fs::remove_file(&tmp);
            }
            UpdateOutcome::Downloaded(dest.clone())
        }
        Ok(o) => {
            let _ = std::fs::remove_file(&tmp);
            let msg = String::from_utf8_lossy(&o.stderr).trim().to_owned();
            UpdateOutcome::Error(if msg.is_empty() {
                format!("Download failed ({})", o.status)
            } else {
                msg
            })
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            UpdateOutcome::Error(e.to_string())
        }
    }
}

/// Opens a URL in the user's default browser.
pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url]);
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

/// Reveals a downloaded file or directory in the OS file manager.
pub fn reveal_path(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").args(["-R"]).arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(dir) = path.parent() {
            let _ = Command::new("xdg-open").arg(dir).spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.1.2", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }
}
