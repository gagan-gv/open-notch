use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const GITHUB_REPO: &str = "gagan-gv/open-notch";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    SystemDeb,
    UserLocal,
}

#[derive(Debug, Clone, Default)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub html_url: String,
    pub body: String,
    pub deb_url: Option<String>,
    pub tarball_url: Option<String>,
    pub is_newer: bool,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    UpdateAvailable(ReleaseInfo),
    Error(String),
}

/// Parses semantic version into (major, minor, patch)
pub fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch_part = parts.next().unwrap_or("0");
    let patch: u32 = patch_part.split('-').next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// Checks whether `remote` is newer than `current`
pub fn is_newer_version(current: &str, remote: &str) -> bool {
    match (parse_version(current), parse_version(remote)) {
        (Some(c), Some(r)) => r > c,
        _ => false,
    }
}

/// Simple JSON string value extractor for simple keys like "tag_name": "v0.1.1"
pub fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{}\":", key);
    let idx = json.find(&pattern)?;
    let rest = json[idx + pattern.len()..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let rest = &rest[1..];
    let mut out = String::new();
    let mut chars = rest.chars();
    let mut escaped = false;
    while let Some(c) = chars.next() {
        if escaped {
            match c {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                _ => {
                    out.push('\\');
                    out.push(c);
                }
            }
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

/// Extracts any asset download URL matching `suffix` from release JSON
pub fn extract_asset_url_by_suffix(json: &str, suffix: &str) -> Option<String> {
    let mut search_from = 0;
    while let Some(idx) = json[search_from..].find("\"browser_download_url\":") {
        let abs_idx = search_from + idx;
        if let Some(url) = extract_json_string(&json[abs_idx..], "browser_download_url") {
            if url.ends_with(suffix) {
                return Some(url);
            }
        }
        search_from = abs_idx + 23;
    }
    None
}

/// Extracts any .deb asset download URL from the release JSON
pub fn extract_deb_url(json: &str) -> Option<String> {
    extract_asset_url_by_suffix(json, ".deb")
}

/// Extracts any .tar.gz asset download URL from the release JSON
pub fn extract_tarball_url(json: &str) -> Option<String> {
    extract_asset_url_by_suffix(json, ".tar.gz")
}

/// Parse release info from JSON response
pub fn parse_release_json(json: &str, current_version: &str) -> Result<ReleaseInfo, String> {
    if json.contains("\"message\":") && json.contains("Not Found") {
        return Err("No public releases found yet on GitHub".to_string());
    }

    let tag_name = extract_json_string(json, "tag_name")
        .ok_or_else(|| "Could not parse tag_name from release JSON".to_string())?;

    let name = extract_json_string(json, "name").unwrap_or_else(|| tag_name.clone());
    let html_url = extract_json_string(json, "html_url").unwrap_or_else(|| {
        format!("https://github.com/{}/releases/tag/{}", GITHUB_REPO, tag_name)
    });
    let body = extract_json_string(json, "body").unwrap_or_default();
    let deb_url = extract_deb_url(json);
    let tarball_url = extract_tarball_url(json);
    let is_newer = is_newer_version(current_version, &tag_name);

    Ok(ReleaseInfo {
        tag_name,
        name,
        html_url,
        body,
        deb_url,
        tarball_url,
        is_newer,
    })
}

/// Path to cached last check file
fn get_cache_file_path() -> Option<std::path::PathBuf> {
    dirs::cache_dir().map(|p| p.join("open-notch/last_update_check"))
}

/// Checks if at least `hours` have passed since last check
pub fn should_auto_check(hours: u64) -> bool {
    let path = match get_cache_file_path() {
        Some(p) => p,
        None => return true,
    };

    if let Ok(metadata) = std::fs::metadata(&path) {
        if let Ok(modified) = metadata.modified() {
            if let Ok(elapsed) = SystemTime::now().duration_since(modified) {
                return elapsed.as_secs() >= hours * 3600;
            }
        }
    }
    true
}

/// Records the current timestamp as last checked
pub fn record_check_timestamp() {
    if let Some(path) = get_cache_file_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_default();
        let _ = std::fs::write(path, now);
    }
}

/// Synchronously checks GitHub for the latest release (call from background thread)
pub fn fetch_latest_release(repo: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo);

    let output = Command::new("curl")
        .args([
            "-s",
            "--connect-timeout",
            "5",
            "--max-time",
            "10",
            "-H",
            "User-Agent: open-notch",
            "-H",
            "Accept: application/vnd.github.v3+json",
            &url,
        ])
        .output()
        .map_err(|e| format!("Failed to run curl: {}", e))?;

    if !output.status.success() {
        return Err(format!("curl exited with status {}", output.status));
    }

    let body = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in response: {}", e))?;

    if body.trim().is_empty() {
        return Err("Empty response from GitHub".to_string());
    }

    Ok(body)
}

/// Perform update check synchronously and return `UpdateStatus`
pub fn check_updates_sync() -> UpdateStatus {
    record_check_timestamp();

    match fetch_latest_release(GITHUB_REPO) {
        Ok(json) => match parse_release_json(&json, CURRENT_VERSION) {
            Ok(info) => {
                if info.is_newer {
                    UpdateStatus::UpdateAvailable(info)
                } else {
                    UpdateStatus::UpToDate(CURRENT_VERSION.to_string())
                }
            }
            Err(e) => {
                // If no releases on GitHub yet, consider current version up to date
                if e.contains("No public releases found") {
                    UpdateStatus::UpToDate(CURRENT_VERSION.to_string())
                } else {
                    UpdateStatus::Error(e)
                }
            }
        },
        Err(e) => UpdateStatus::Error(e),
    }
}

/// Launch a URL in the user's default browser
pub fn open_url(url: &str) {
    let _ = Command::new("xdg-open").arg(url).spawn();
}

/// Classifies how OpenNotch is installed based on executable path
pub fn detect_install_kind_from_path(exe_path: &Path) -> InstallKind {
    let path_str = exe_path.to_string_lossy();
    if path_str.contains("/.local/bin/") {
        InstallKind::UserLocal
    } else if path_str.starts_with("/usr/") || path_str.starts_with("/bin/") {
        InstallKind::SystemDeb
    } else if is_deb_package_installed() {
        InstallKind::SystemDeb
    } else {
        InstallKind::UserLocal
    }
}

pub fn detect_install_kind() -> InstallKind {
    match std::env::current_exe() {
        Ok(exe) => detect_install_kind_from_path(&exe),
        Err(_) => {
            if is_deb_package_installed() {
                InstallKind::SystemDeb
            } else {
                InstallKind::UserLocal
            }
        }
    }
}

fn is_deb_package_installed() -> bool {
    Command::new("dpkg-query")
        .args(["-W", "-f=${Status}", "open-notch"])
        .output()
        .map(|o| {
            o.status.success() && String::from_utf8_lossy(&o.stdout).contains("install ok installed")
        })
        .unwrap_or(false)
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn create_staging_dir() -> Result<TempDirGuard, String> {
    let dir = PathBuf::from(format!("/tmp/open-notch-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create temp dir: {}", e))?;
    #[cfg(unix)]
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o755));
    Ok(TempDirGuard(dir))
}

fn download_asset(url: &str, dest: &Path) -> Result<(), String> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "180",
            "-H",
            "User-Agent: open-notch",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|e| format!("Failed to invoke curl: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Download failed: {}", err.trim()));
    }

    let meta = fs::metadata(dest).map_err(|e| format!("Missing downloaded file: {}", e))?;
    if meta.len() < 100_000 {
        return Err("Downloaded file is unexpectedly small".to_string());
    }

    #[cfg(unix)]
    let _ = fs::set_permissions(dest, fs::Permissions::from_mode(0o644));
    Ok(())
}

/// Synchronously downloads and installs the update in-app (call from background thread).
pub fn install_update_sync(info: &ReleaseInfo) -> Result<(), String> {
    let kind = detect_install_kind();
    let staging = create_staging_dir()?;

    match kind {
        InstallKind::SystemDeb => {
            if let Some(ref deb_url) = info.deb_url {
                let deb_path = staging.0.join("open-notch-update.deb");
                download_asset(deb_url, &deb_path)?;

                let status = Command::new("pkexec")
                    .args(["apt-get", "install", "-y", "--reinstall"])
                    .arg(&deb_path)
                    .status()
                    .map_err(|e| format!("Failed to launch pkexec: {}", e))?;

                if status.success() {
                    Ok(())
                } else if matches!(status.code(), Some(126) | Some(127)) {
                    Err("Authorization cancelled".to_string())
                } else {
                    Err(format!("Installer exited with {}", status))
                }
            } else if let Some(ref tar_url) = info.tarball_url {
                install_from_tarball(tar_url, &staging.0)
            } else {
                Err("No downloadable package found in release".to_string())
            }
        }
        InstallKind::UserLocal => {
            if let Some(ref tar_url) = info.tarball_url {
                install_from_tarball(tar_url, &staging.0)
            } else {
                Err("No portable tarball found in release".to_string())
            }
        }
    }
}

fn install_from_tarball(tar_url: &str, staging_dir: &Path) -> Result<(), String> {
    let tar_path = staging_dir.join("open-notch-update.tar.gz");
    download_asset(tar_url, &tar_path)?;

    let extract_dir = staging_dir.join("extracted");
    fs::create_dir_all(&extract_dir).map_err(|e| format!("Failed to prepare extract dir: {}", e))?;

    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&tar_path)
        .arg("-C")
        .arg(&extract_dir)
        .status()
        .map_err(|e| format!("Failed to run tar: {}", e))?;

    if !status.success() {
        return Err("Failed to extract update archive".to_string());
    }

    // Locate extracted bundle directory containing install.sh or open-notch binary
    let bundle_dir = fs::read_dir(&extract_dir)
        .map_err(|e| format!("Failed to read extracted archive: {}", e))?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_dir())
        .unwrap_or(extract_dir);

    let install_script = bundle_dir.join("install.sh");
    if install_script.exists() {
        let out = Command::new("bash")
            .arg(&install_script)
            .current_dir(&bundle_dir)
            .output()
            .map_err(|e| format!("Failed to execute install.sh: {}", e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("install.sh failed: {}", err.trim()));
        }
        return Ok(());
    }

    let bin_src = bundle_dir.join("open-notch");
    if !bin_src.exists() {
        return Err("Updated binary missing from archive".to_string());
    }
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let bin_dir = PathBuf::from(home).join(".local/bin");
    fs::create_dir_all(&bin_dir).map_err(|e| format!("Failed to create ~/.local/bin: {}", e))?;
    let dest = bin_dir.join("open-notch");
    let staged_dest = bin_dir.join("open-notch.new");
    fs::copy(&bin_src, &staged_dest).map_err(|e| format!("Failed to copy binary: {}", e))?;
    #[cfg(unix)]
    let _ = fs::set_permissions(&staged_dest, fs::Permissions::from_mode(0o755));
    fs::rename(&staged_dest, &dest).map_err(|e| format!("Failed to swap binary: {}", e))?;
    Ok(())
}

/// Spawns the updated OpenNotch binary cleanly with `--replace` so the caller can exit immediately.
pub fn restart_into_updated_app() {
    let target_bin = match detect_install_kind() {
        InstallKind::SystemDeb if Path::new("/usr/bin/open-notch").exists() => {
            PathBuf::from("/usr/bin/open-notch")
        }
        InstallKind::UserLocal => {
            if let Ok(home) = std::env::var("HOME") {
                let p = PathBuf::from(home).join(".local/bin/open-notch");
                if p.exists() {
                    p
                } else {
                    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("open-notch"))
                }
            } else {
                std::env::current_exe().unwrap_or_else(|_| PathBuf::from("open-notch"))
            }
        }
        _ => std::env::current_exe().unwrap_or_else(|_| PathBuf::from("open-notch")),
    };

    let _ = Command::new("sh")
        .args(["-c", "sleep 0.35 && exec \"$1\" --replace", "sh"])
        .arg(&target_bin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_parsing() {
        assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_version("v0.1.1"), Some((0, 1, 1)));
        assert_eq!(parse_version("V1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.1.0-beta"), Some((0, 1, 0)));
    }

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.0", "1.0.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.1", "0.1.0"));
    }

    #[test]
    fn test_extract_json_string() {
        let sample = r#"{"tag_name":"v0.1.1","name":"OpenNotch Release","html_url":"https://github.com/test"}"#;
        assert_eq!(extract_json_string(sample, "tag_name"), Some("v0.1.1".to_string()));
        assert_eq!(extract_json_string(sample, "name"), Some("OpenNotch Release".to_string()));
        assert_eq!(extract_json_string(sample, "html_url"), Some("https://github.com/test".to_string()));
        assert_eq!(extract_json_string(sample, "non_existent"), None);
    }

    #[test]
    fn test_parse_release_json() {
        let sample = r#"{
            "tag_name": "v0.1.1",
            "name": "OpenNotch v0.1.1",
            "html_url": "https://github.com/gagan-gv/open-notch/releases/tag/v0.1.1",
            "body": "Fixed icons and added updates",
            "assets": [
                {
                    "name": "open-notch_0.1.1-1_amd64.deb",
                    "browser_download_url": "https://github.com/gagan-gv/open-notch/releases/download/v0.1.1/open-notch_0.1.1-1_amd64.deb"
                },
                {
                    "name": "open-notch-v0.1.1-linux-x86_64.tar.gz",
                    "browser_download_url": "https://github.com/gagan-gv/open-notch/releases/download/v0.1.1/open-notch-v0.1.1-linux-x86_64.tar.gz"
                }
            ]
        }"#;

        let res = parse_release_json(sample, "0.1.0").unwrap();
        assert_eq!(res.tag_name, "v0.1.1");
        assert_eq!(res.name, "OpenNotch v0.1.1");
        assert!(res.is_newer);
        assert_eq!(
            res.deb_url,
            Some("https://github.com/gagan-gv/open-notch/releases/download/v0.1.1/open-notch_0.1.1-1_amd64.deb".to_string())
        );
        assert_eq!(
            res.tarball_url,
            Some("https://github.com/gagan-gv/open-notch/releases/download/v0.1.1/open-notch-v0.1.1-linux-x86_64.tar.gz".to_string())
        );
    }

    #[test]
    fn test_detect_install_kind_from_path() {
        assert_eq!(
            detect_install_kind_from_path(Path::new("/usr/bin/open-notch")),
            InstallKind::SystemDeb
        );
        assert_eq!(
            detect_install_kind_from_path(Path::new("/home/gagan/.local/bin/open-notch")),
            InstallKind::UserLocal
        );
    }
}
