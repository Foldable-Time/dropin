//! Check for, download, and install new Dropin releases.

use std::cmp::Ordering as VersionOrdering;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;

const LATEST_API: &str = "https://api.github.com/repos/jiehua1995/dropin/releases/latest";

#[derive(Debug, Clone, Serialize)]
pub struct DropinUpdate {
    pub current: String,
    pub latest: String,
    pub url: String,
    pub asset_url: Option<String>,
    pub kind: String,
    pub installable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedUpdate {
    pub path: String,
    pub version: String,
    pub kind: String,
}

#[tauri::command]
pub async fn check_dropin_update() -> Result<Option<DropinUpdate>, String> {
    tauri::async_runtime::spawn_blocking(check)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn dropin_version() -> String {
    current_version()
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/jiehua1995/dropin/") {
        return Err("refusing to open an unexpected URL".to_string());
    }
    Command::new("xdg-open")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("could not open the release page: {error}"))?;
    Ok(())
}

#[tauri::command]
pub fn install_dropin_update(app: AppHandle) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        if state.self_updating.swap(true, Ordering::SeqCst) {
            return Err("i18n:error.selfUpdateBusy".to_string());
        }
    }

    let handle = app.clone();
    std::thread::spawn(move || {
        let result = install(&handle);
        match result {
            Ok(version) => emit(
                &handle,
                serde_json::json!({"event": "done", "version": version}),
            ),
            Err(message) => emit(
                &handle,
                serde_json::json!({"event": "error", "message": message}),
            ),
        }
        handle
            .state::<AppState>()
            .self_updating
            .store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command]
pub fn restart_dropin(app: AppHandle) {
    app.restart();
}

fn emit(app: &AppHandle, value: serde_json::Value) {
    let _ = app.emit("self-update://event", value);
}

fn emit_log(app: &AppHandle, line: impl Into<String>) {
    emit(
        app,
        serde_json::json!({"event": "log", "line": line.into()}),
    );
}

fn current_version() -> String {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("DROPIN_FAKE_CURRENT") {
        let value = value.trim().trim_start_matches('v').to_string();
        if !value.is_empty() {
            return value;
        }
    }
    env!("CARGO_PKG_VERSION").to_string()
}

fn check() -> Result<Option<DropinUpdate>, String> {
    let release = fetch_release()?;
    Ok(parse_update(&release))
}

fn parse_update(release: &serde_json::Value) -> Option<DropinUpdate> {
    let latest = release
        .get("tag_name")
        .and_then(|value| value.as_str())?
        .trim_start_matches('v')
        .to_string();
    let latest = override_latest(latest);
    let current = current_version();
    if dropin_core::compare_versions(&latest, &current) != VersionOrdering::Greater {
        return None;
    }
    let url = release
        .get("html_url")
        .and_then(|value| value.as_str())
        .unwrap_or("https://github.com/jiehua1995/dropin/releases")
        .to_string();
    let assets = release.get("assets").and_then(|value| value.as_array());
    let deb_asset = find_asset(assets, ".deb");
    let rpm_asset = find_asset(assets, ".rpm");
    let appimage_asset = find_asset(assets, ".AppImage");
    let (kind, asset) = if dpkg_has_dropin() {
        ("deb".to_string(), deb_asset)
    } else if rpm_has_dropin() {
        ("rpm".to_string(), rpm_asset)
    } else if std::env::var_os("APPIMAGE").is_some() {
        ("appimage".to_string(), appimage_asset)
    } else {
        ("unknown".to_string(), None)
    };
    let installable = matches!(kind.as_str(), "deb" | "rpm") && asset.is_some();
    Some(DropinUpdate {
        current,
        latest,
        url,
        asset_url: asset.map(|(url, _)| url),
        kind,
        installable,
    })
}

fn override_latest(latest: String) -> String {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("DROPIN_FAKE_LATEST") {
        let value = value.trim().trim_start_matches('v').to_string();
        if !value.is_empty() {
            return value;
        }
    }
    latest
}

fn find_asset(assets: Option<&Vec<serde_json::Value>>, suffix: &str) -> Option<(String, String)> {
    let assets = assets?;
    for asset in assets {
        let Some(name) = asset.get("name").and_then(|value| value.as_str()) else {
            continue;
        };
        if !name.ends_with(suffix) {
            continue;
        }
        let Some(url) = asset
            .get("browser_download_url")
            .and_then(|value| value.as_str())
        else {
            continue;
        };
        return Some((url.to_string(), name.to_string()));
    }
    None
}

fn dpkg_has_dropin() -> bool {
    let output = Command::new("dpkg-query")
        .args(["-W", "-f=${Status}", "dropin"])
        .env("LC_ALL", "C")
        .output();
    output
        .map(|output| {
            output.status.success()
                && String::from_utf8_lossy(&output.stdout).contains(" installed")
        })
        .unwrap_or(false)
}

fn rpm_has_dropin() -> bool {
    Command::new("rpm")
        .args(["-q", "dropin"])
        .env("LC_ALL", "C")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn fetch_release() -> Result<serde_json::Value, String> {
    let output = Command::new("curl")
        .args([
            "-sS",
            "-L",
            "--max-time",
            "8",
            "-H",
            "User-Agent: dropin",
            "-H",
            "Accept: application/vnd.github+json",
            LATEST_API,
        ])
        .output()
        .map_err(|error| format!("could not run curl: {error}"))?;
    if !output.status.success() {
        return Err("i18n:error.selfUpdateFetch".to_string());
    }
    serde_json::from_slice(&output.stdout).map_err(|_| "i18n:error.selfUpdateFetch".to_string())
}

fn install(app: &AppHandle) -> Result<String, String> {
    emit(
        app,
        serde_json::json!({"event": "phase", "phase": "download"}),
    );
    let downloaded = download()?;
    emit_log(
        app,
        format!(
            "Downloaded Dropin {} to {}",
            downloaded.version, downloaded.path
        ),
    );

    #[cfg(debug_assertions)]
    if std::env::var_os("DROPIN_SELF_UPDATE_DRY_RUN").is_some() {
        emit_log(app, "Debug dry run: skipping package installation");
        return Ok(downloaded.version);
    }

    emit(
        app,
        serde_json::json!({"event": "phase", "phase": "install"}),
    );
    let (program, args) = install_command(&downloaded)?;
    let mut command = Command::new("pkexec");
    command
        .arg("--disable-internal-agent")
        .arg(&program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    emit_log(app, format!("pkexec {program} {}", args.join(" ")));

    let mut child = command
        .spawn()
        .map_err(|error| format!("i18n:error.spawnHelper|{error}"))?;

    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(stderr) = child.stderr.take() {
        let handle = app.clone();
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                emit_log(&handle, line.clone());
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 80 {
                    tail.pop_front();
                }
            }
        });
    }
    if let Some(stdout) = child.stdout.take() {
        let handle = app.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                emit_log(&handle, line);
            }
        });
    }

    let status = child
        .wait()
        .map_err(|error| format!("i18n:error.waitHelper|{error}"))?;
    if status.success() {
        Ok(downloaded.version)
    } else {
        Err(crate::pkexec_message(&stderr_tail, status.code()))
    }
}

fn install_command(downloaded: &DownloadedUpdate) -> Result<(String, Vec<String>), String> {
    let path = downloaded.path.clone();
    match downloaded.kind.as_str() {
        "deb" => Ok((
            "apt-get".to_string(),
            vec![
                "install".to_string(),
                "-y".to_string(),
                "--allow-downgrades".to_string(),
                path,
            ],
        )),
        "rpm" => {
            if command_exists("dnf") {
                Ok((
                    "dnf".to_string(),
                    vec!["install".to_string(), "-y".to_string(), path],
                ))
            } else {
                Ok((
                    "rpm".to_string(),
                    vec!["-Uvh".to_string(), "--replacepkgs".to_string(), path],
                ))
            }
        }
        _ => Err("i18n:error.selfUpdateManual".to_string()),
    }
}

fn command_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join(name);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

fn download() -> Result<DownloadedUpdate, String> {
    let release = fetch_release()?;
    let update = parse_update(&release).ok_or("i18n:error.noUpdate")?;
    if !update.installable {
        return Err("i18n:error.selfUpdateManual".to_string());
    }
    let suffix = if update.kind == "rpm" { ".rpm" } else { ".deb" };
    let assets = release.get("assets").and_then(|value| value.as_array());
    let Some((asset_url, asset_name)) = find_asset(assets, suffix) else {
        return Err("i18n:error.selfUpdateAsset".to_string());
    };
    let file_name = asset_name
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .ok_or("i18n:error.selfUpdateAsset")?;
    let cache = cache_dir()?.join("updates");
    std::fs::create_dir_all(&cache).map_err(|error| format!("i18n:error.createDir|{error}"))?;
    let destination = cache.join(file_name);

    let status = Command::new("curl")
        .args(["-fL", "--retry", "2", "--max-time", "180", "-o"])
        .arg(&destination)
        .arg(&asset_url)
        .status()
        .map_err(|error| format!("i18n:error.selfUpdateDownload|{error}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&destination);
        return Err("i18n:error.selfUpdateDownload".to_string());
    }
    if let Err(error) = verify_checksum(assets, file_name, &destination) {
        let _ = std::fs::remove_file(&destination);
        return Err(error);
    }
    Ok(DownloadedUpdate {
        path: destination.to_string_lossy().into_owned(),
        version: update.latest,
        kind: update.kind,
    })
}

fn verify_checksum(
    assets: Option<&Vec<serde_json::Value>>,
    file_name: &str,
    path: &PathBuf,
) -> Result<(), String> {
    let Some((checksums_url, _)) = find_asset(assets, "checksums.txt") else {
        return Ok(());
    };
    let temp = path.with_extension("checksums.txt");
    let status = Command::new("curl")
        .args(["-fL", "--max-time", "20", "-o"])
        .arg(&temp)
        .arg(checksums_url)
        .status()
        .map_err(|error| format!("i18n:error.selfUpdateDownload|{error}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&temp);
        return Ok(());
    }
    let text = std::fs::read_to_string(&temp).unwrap_or_default();
    let _ = std::fs::remove_file(&temp);
    let expected = text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == file_name).then_some(hash.to_string())
    });
    let Some(expected) = expected else {
        return Ok(());
    };
    let output = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|error| format!("i18n:error.selfUpdateChecksum|{error}"))?;
    if !output.status.success() {
        return Err("i18n:error.selfUpdateChecksum".to_string());
    }
    let actual = String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    if actual.eq_ignore_ascii_case(&expected) {
        Ok(())
    } else {
        Err("i18n:error.selfUpdateChecksumMismatch".to_string())
    }
}

fn cache_dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("XDG_CACHE_HOME") {
        return Ok(PathBuf::from(path).join("dropin"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".cache/dropin"));
    }
    Err("i18n:error.homeMissing".to_string())
}
