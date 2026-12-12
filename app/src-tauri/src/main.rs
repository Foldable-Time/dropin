//! Dropin 的桌面端：Tauri 壳 + 安装流程编排。
//!
//! 这里没有任何 apt 逻辑，只是一个"传话人"：
//!   * 解析本地 .deb（dropin-core，用户态）
//!   * 用 apt-get -s 生成安装计划（用户态）
//!   * 用 pkexec 拉起 root 助手，转发 NDJSON 事件给前端
//!   * 把系统的深浅色 / 强调色通过事件推给前端

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cleanup;
mod self_update;
mod theme;
mod updates;

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use base64::Engine as _;
use serde_json::json;

use dropin_manage::{InstalledApp, RemovalPreview, Source};

pub(crate) fn ierr(key: &str) -> String {
    format!("i18n:{key}")
}

pub(crate) fn ierr_detail(key: &str, detail: impl std::fmt::Display) -> String {
    format!("i18n:{key}|{detail}")
}

pub(crate) struct AppState {
    pub(crate) initial: Mutex<Option<String>>,
    pub(crate) session: Mutex<Option<UnixStream>>,
    pub(crate) manage_mode: bool,
    pub(crate) apps: Mutex<HashMap<String, InstalledApp>>,
    pub(crate) updates: Mutex<HashMap<String, dropin_manage::UpdateEntry>>,
    pub(crate) remove_session: Mutex<Option<UnixStream>>,
    pub(crate) removing: AtomicBool,
    pub(crate) updating: AtomicBool,
    pub(crate) cleaning: AtomicBool,
    pub(crate) self_updating: AtomicBool,
}

#[derive(Serialize)]
struct SystemInfo {
    arch: String,
    foreign: Vec<String>,
    disk_free: u64,
}

// ---------------------------------------------------------------------------
// 命令
// ---------------------------------------------------------------------------

#[tauri::command]
async fn inspect_package(path: String) -> Result<dropin_core::PackageInfo, String> {
    tauri::async_runtime::spawn_blocking(move || dropin_core::inspect(&path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn simulate_deb(path: String) -> Result<dropin_core::SimPlan, String> {
    tauri::async_runtime::spawn_blocking(move || simulate(&path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn install_package(
    app: AppHandle,
    path: String,
    kind: String,
    reinstall: bool,
    conf_policy: String,
) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        if state.removing.load(Ordering::SeqCst) {
            return Err(ierr("error.busyRemoval"));
        }
        if state.updating.load(Ordering::SeqCst) {
            return Err(ierr("error.busyUpdate"));
        }
        if state.cleaning.load(Ordering::SeqCst) {
            return Err(ierr("error.busyCleanup"));
        }
        let session = state.session.lock().map_err(|_| ierr("error.stateLock"))?;
        if session.is_some() {
            return Err(ierr("error.busy"));
        }
    }

    if matches!(kind.as_str(), "appimage" | "tar") {
        let handle = app.clone();
        std::thread::spawn(move || {
            let result = if kind == "tar" {
                install_tarball(&handle, &path)
            } else {
                install_appimage(&handle, &path)
            };
            if let Err(message) = result {
                let _ = handle.emit(
                    "install://event",
                    json!({"event": "error", "message": message}),
                );
            }
        });
        return Ok(());
    }

    let metadata = std::fs::metadata(&path).map_err(|e| ierr_detail("error.fileNotFound", e))?;
    if !metadata.is_file() {
        return Err(ierr("error.notAFile"));
    }

    let helper = find_helper()?;
    let socket = socket_path("install")?;
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).map_err(|e| ierr_detail("error.socketCreate", e))?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;

    let app_handle = app.clone();
    std::thread::spawn(move || {
        if let Err(message) = run_install(
            app_handle.clone(),
            listener,
            socket,
            helper,
            path,
            kind,
            reinstall,
            conf_policy,
        ) {
            let _ = app_handle.emit(
                "install://event",
                json!({"event": "error", "message": message}),
            );
        }
    });

    Ok(())
}

#[tauri::command]
fn cancel_install(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut session = state.session.lock().map_err(|_| ierr("error.stateLock"))?;
    if let Some(stream) = session.as_mut() {
        stream
            .write_all(b"{\"cmd\":\"cancel\"}\n")
            .map_err(|e| ierr_detail("error.cancelSend", e))?;
    }
    Ok(())
}

#[tauri::command]
fn get_theme(state: State<'_, theme::ThemeState>) -> theme::ThemeInfo {
    state
        .0
        .lock()
        .map(|theme| theme.clone())
        .unwrap_or_else(|_| theme::read())
}

#[tauri::command]
fn get_initial_path(state: State<'_, AppState>) -> Option<String> {
    state.initial.lock().ok().and_then(|path| path.clone())
}

#[tauri::command]
async fn pick_deb(app: AppHandle, title: String, filter: String) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog()
        .file()
        .add_filter(
            filter.as_str(),
            &[
                "deb",
                "rpm",
                "AppImage",
                "pkg.tar.zst",
                "pkg.tar.xz",
                "tar.xz",
                "txz",
                "tar.gz",
                "tgz",
                "tar.zst",
                "tzst",
                "tar.bz2",
                "tbz2",
                "tar",
            ],
        )
        .set_title(title)
        .pick_file(move |path| {
            let picked = path
                .and_then(|file| file.into_path().ok())
                .map(|path| path.to_string_lossy().into_owned());
            let _ = tx.send(picked);
        });

    rx.recv_timeout(Duration::from_secs(600))
        .map_err(|_| ierr("error.pickerTimeout"))
}

#[tauri::command]
fn launch_app(exec: String) -> Result<(), String> {
    let mut argv = split_exec(&exec);
    if argv.is_empty() {
        return Err(ierr("error.launchNoCommand"));
    }
    let program = argv.remove(0);
    if program.contains('/') && !program.starts_with('/') {
        return Err(ierr("error.launchBadPath"));
    }
    Command::new(&program)
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| ierr_detail("error.launchFailed", format!("{program}: {e}")))?;
    Ok(())
}

#[tauri::command]
fn ui_log(message: String) {
    eprintln!("[ui] {message}");
}

#[tauri::command]
fn dev_flags() -> serde_json::Value {
    json!({
        "autoInstall": std::env::var("DROPIN_AUTO_INSTALL").is_ok(),
        "autoLauncher": std::env::var("DROPIN_AUTO_LAUNCHER").is_ok(),
        "demo": std::env::var("DROPIN_DEMO").ok(),
        "manageDemo": std::env::var("DROPIN_MANAGE_DEMO").ok(),
        "manageDemoPurge": std::env::var("DROPIN_MANAGE_DEMO_PURGE").is_ok(),
        "manageDemoRemove": std::env::var("DROPIN_MANAGE_DEMO_REMOVE").is_ok(),
        "manageUpdates": std::env::var("DROPIN_MANAGE_UPDATES").is_ok(),
        "manageCleanup": std::env::var("DROPIN_MANAGE_CLEANUP").is_ok(),
        "manageBatch": std::env::var("DROPIN_MANAGE_BATCH").ok(),
        "manageDetails": std::env::var("DROPIN_MANAGE_DETAILS").ok(),
        "manageAll": std::env::var("DROPIN_MANAGE_ALL").is_ok(),
        "selfUpdateDemo": std::env::var("DROPIN_MANAGE_SELF_UPDATE_DEMO").is_ok(),
    })
}

#[tauri::command]
fn installed_version(package: String) -> Option<String> {
    let output = Command::new("dpkg-query")
        .args(["-W", "-f=${Status}\t${Version}", &package])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let (status, version) = text.split_once('\t')?;
    if status.contains("installed") {
        let version = version.trim();
        if version.is_empty() {
            None
        } else {
            Some(version.to_string())
        }
    } else {
        None
    }
}

#[tauri::command]
fn get_manage_mode(state: State<'_, AppState>) -> bool {
    state.manage_mode
}

#[tauri::command]
async fn list_installed(
    include_all: bool,
    refresh: bool,
    state: State<'_, AppState>,
) -> Result<Vec<InstalledApp>, String> {
    let apps = tauri::async_runtime::spawn_blocking(move || {
        if refresh {
            dropin_manage::invalidate_caches();
        }
        dropin_manage::list(include_all)
    })
    .await
    .map_err(|error| error.to_string())??;
    if let Ok(mut cache) = state.apps.lock() {
        cache.clear();
        for app in &apps {
            cache.insert(app.id.clone(), app.clone());
        }
    }
    Ok(apps)
}

#[tauri::command]
async fn preview_removal(
    app_id: String,
    purge: bool,
    state: State<'_, AppState>,
) -> Result<RemovalPreview, String> {
    let app = state
        .apps
        .lock()
        .map_err(|_| ierr("error.stateLock"))?
        .get(&app_id)
        .cloned()
        .ok_or_else(|| ierr("error.appNotListed"))?;
    tauri::async_runtime::spawn_blocking(move || dropin_manage::preview_removal(&app, purge))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn remove_app(
    app: AppHandle,
    app_id: String,
    purge: bool,
    delete_user_data: bool,
    autoremove: bool,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.updating.load(Ordering::SeqCst) {
        return Err(ierr("error.busyUpdate"));
    }
    if state.cleaning.load(Ordering::SeqCst) {
        return Err(ierr("error.busyCleanup"));
    }
    if state.removing.swap(true, Ordering::SeqCst) {
        return Err(ierr("error.busyRemoval"));
    }
    let busy_install = match state.session.lock() {
        Ok(session) => session.is_some(),
        Err(_) => {
            state.removing.store(false, Ordering::SeqCst);
            return Err(ierr("error.stateLock"));
        }
    };
    if busy_install {
        state.removing.store(false, Ordering::SeqCst);
        return Err(ierr("error.busy"));
    }

    let target = match state.apps.lock() {
        Ok(cache) => cache.get(&app_id).cloned(),
        Err(_) => {
            state.removing.store(false, Ordering::SeqCst);
            return Err(ierr("error.stateLock"));
        }
    };
    let Some(target) = target else {
        state.removing.store(false, Ordering::SeqCst);
        return Err(ierr("error.appNotListed"));
    };
    if target.protected {
        state.removing.store(false, Ordering::SeqCst);
        return Err(ierr("error.protectedApp"));
    }

    let handle = app.clone();
    std::thread::spawn(move || {
        let result = run_removal(
            handle.clone(),
            target.clone(),
            purge,
            delete_user_data,
            autoremove,
        );
        if let Err(message) = result {
            let _ = handle.emit(
                "manage://event",
                json!({"event": "error", "message": message}),
            );
        }
        dropin_manage::invalidate_caches();
        let state = handle.state::<AppState>();
        state.removing.store(false, Ordering::SeqCst);
    });

    Ok(())
}

#[tauri::command]
fn cancel_removal(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut session = state
        .remove_session
        .lock()
        .map_err(|_| ierr("error.stateLock"))?;
    if let Some(stream) = session.as_mut() {
        stream
            .write_all(b"{\"cmd\":\"cancel\"}\n")
            .map_err(|e| ierr_detail("error.cancelSend", e))?;
    }
    Ok(())
}

const PACKAGE_MIMES: [&str; 11] = [
    "application/vnd.debian.binary-package",
    "application/x-rpm",
    "application/vnd.appimage",
    "application/x-iso9660-appimage",
    "application/x-appimage",
    "application/x-arch-package",
    "application/x-compressed-tar",
    "application/x-xz-compressed-tar",
    "application/x-bzip2-compressed-tar",
    "application/x-zstd-compressed-tar",
    "application/x-tar",
];

#[tauri::command]
fn is_default_handler() -> bool {
    PACKAGE_MIMES.iter().all(|mime| {
        Command::new("xdg-mime")
            .args(["query", "default", mime])
            .output()
            .map(|output| {
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).trim() == "dropin.desktop"
            })
            .unwrap_or(false)
    })
}

#[tauri::command]
fn set_default_handler() -> Result<(), String> {
    for mime in PACKAGE_MIMES {
        let status = Command::new("xdg-mime")
            .args(["default", "dropin.desktop", mime])
            .status()
            .map_err(|e| ierr_detail("error.mimeRun", e))?;
        if !status.success() {
            return Err(ierr_detail("error.mimeSet", mime));
        }
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LauncherSpec {
    name: String,
    exec: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    terminal: bool,
    #[serde(default)]
    categories: Option<String>,
    #[serde(default)]
    create_desktop: bool,
    #[serde(default)]
    existing_path: Option<String>,
}

#[derive(serde::Serialize)]
struct LauncherInfo {
    path: String,
    name: String,
    exec: String,
    system: bool,
}

#[tauri::command]
fn find_launcher(id: String, exec: String) -> Option<LauncherInfo> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let wanted_exec = exec.split_whitespace().next().unwrap_or("");
    let wanted_exec = wanted_exec.trim_matches('"');
    let wanted_base = Path::new(wanted_exec)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| wanted_exec.to_string());

    let dirs = [
        (home.join(".local/share/applications"), false),
        (PathBuf::from("/usr/share/applications"), true),
    ];

    for (dir, system) in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = desktop_field(&text, "Name").unwrap_or_default();
            let exec_line = desktop_field(&text, "Exec").unwrap_or_default();
            let exec_first = exec_line
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches('"');
            let exec_base = Path::new(exec_first)
                .file_name()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_else(|| exec_first.to_string());
            let stem = path
                .file_stem()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();

            let matches = stem == id
                || name == id
                || (!wanted_base.is_empty() && exec_base == wanted_base)
                || stem == wanted_base;
            if matches {
                return Some(LauncherInfo {
                    path: path.to_string_lossy().into_owned(),
                    name,
                    exec: exec_line,
                    system,
                });
            }
        }
    }

    None
}

fn desktop_field(text: &str, key: &str) -> Option<String> {
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((field, value)) = line.split_once('=') {
            if field.trim() == key {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

#[tauri::command]
fn create_launcher(spec: LauncherSpec) -> Result<String, String> {
    let name = spec.name.trim();
    if name.is_empty() {
        return Err(ierr("error.nameEmpty"));
    }
    let exec = spec.exec.trim();
    if exec.is_empty() {
        return Err(ierr("error.execEmpty"));
    }

    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ierr("error.homeMissing"))?;
    let apps_dir = home.join(".local/share/applications");
    let icons_root = home.join(".local/share/icons/hicolor");
    std::fs::create_dir_all(&apps_dir).map_err(|e| ierr_detail("error.createDir", e))?;

    let id = spec
        .existing_path
        .as_deref()
        .and_then(|path| Path::new(path).file_stem())
        .map(|stem| stem.to_string_lossy().into_owned())
        .map(|stem| launcher_id(&stem))
        .unwrap_or_else(|| launcher_id(name));
    let mut icon_name = "application-x-executable".to_string();
    if let Some(data) = spec.icon.as_deref() {
        if let Some((mime, bytes)) = decode_data_url(data) {
            let (dir, extension) = if mime.contains("svg") {
                (icons_root.join("scalable/apps"), "svg")
            } else {
                (icons_root.join("256x256/apps"), "png")
            };
            if std::fs::create_dir_all(&dir).is_ok()
                && std::fs::write(dir.join(format!("{id}.{extension}")), bytes).is_ok()
            {
                icon_name = id.clone();
            }
        }
    }

    let terminal = if spec.terminal { "true" } else { "false" };
    let categories = spec
        .categories
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Utility;");

    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Exec={}\n\
         Icon={}\n\
         Terminal={}\n\
         Categories={}\n\
         StartupWMClass={}\n\
         X-Dropin-Launcher=true\n",
        sanitize_desktop_value(name),
        sanitize_desktop_value(exec),
        icon_name,
        terminal,
        categories,
        id,
    );

    let desktop_path = apps_dir.join(format!("{id}.desktop"));
    std::fs::write(&desktop_path, &content).map_err(|e| ierr_detail("error.writeLauncher", e))?;

    if spec.create_desktop {
        if let Some(dir) = desktop_directory(&home) {
            let target = dir.join(format!("{}.desktop", sanitize_filename(name)));
            if std::fs::write(&target, &content).is_ok() {
                let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755));
                let _ = Command::new("gio")
                    .args([
                        "set",
                        target.to_string_lossy().as_ref(),
                        "metadata::trusted",
                        "true",
                    ])
                    .output();
            }
        }
    }

    let _ = Command::new("update-desktop-database")
        .arg(&apps_dir)
        .output();
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(&icons_root)
        .output();

    Ok(desktop_path.to_string_lossy().into_owned())
}

fn launcher_id(name: &str) -> String {
    let id: String = name
        .to_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let id = id.trim_matches('-').to_string();
    if id.is_empty() {
        "launcher".to_string()
    } else {
        id
    }
}

fn sanitize_filename(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|ch| {
            if ch == '/' || ch.is_control() {
                '-'
            } else {
                ch
            }
        })
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "launcher".to_string()
    } else {
        name.to_string()
    }
}

fn desktop_directory(home: &Path) -> Option<PathBuf> {
    if let Ok(output) = Command::new("xdg-user-dir").arg("DESKTOP").output() {
        if output.status.success() {
            let dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !dir.is_empty() && Path::new(&dir).is_dir() {
                return Some(PathBuf::from(dir));
            }
        }
    }
    let fallback = home.join("Desktop");
    std::fs::create_dir_all(&fallback).ok()?;
    Some(fallback)
}

#[tauri::command]
fn get_locale() -> String {
    system_locale()
}

fn system_locale() -> String {
    let raw = std::env::var("DROPIN_LANG")
        .ok()
        .or_else(session_locale)
        .or_else(|| std::env::var("LC_ALL").ok())
        .or_else(|| std::env::var("LC_MESSAGES").ok())
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if raw.starts_with("zh") {
        if raw.contains("tw") || raw.contains("hk") || raw.contains("mo") || raw.contains("hant") {
            "zh-TW".to_string()
        } else {
            "zh-CN".to_string()
        }
    } else if raw.starts_with("de") {
        "de".to_string()
    } else if raw.starts_with("ko") {
        "ko".to_string()
    } else {
        "en".to_string()
    }
}

/// 会话语言（systemd user manager）比进程继承的 LANG 更接近“系统语言”，
/// 尤其是从 zh_CN 的文件管理器启动、但系统本身是 en_US 的情况。
fn session_locale() -> Option<String> {
    let output = Command::new("systemctl")
        .args(["--user", "show-environment"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lang = None;
    let mut language = None;
    let mut messages = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("LANGUAGE=") {
            language = Some(value);
        } else if let Some(value) = line.strip_prefix("LC_MESSAGES=") {
            messages = Some(value);
        } else if let Some(value) = line.strip_prefix("LANG=") {
            lang = Some(value);
        }
    }
    let value = language.or(messages).or(lang)?;
    let first = value.split(':').next().unwrap_or(value);
    if first.is_empty() {
        None
    } else {
        Some(first.to_string())
    }
}

#[tauri::command]
fn system_info() -> SystemInfo {
    let arch = command_line("dpkg", &["--print-architecture"])
        .or_else(|| command_line("uname", &["-m"]))
        .unwrap_or_else(|| "unknown".into());
    let foreign = command_line("dpkg", &["--print-foreign-architectures"])
        .map(|text| {
            text.lines()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let disk_free = Command::new("df")
        .args(["-B1", "--output=avail", "/"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .last()
                .and_then(|line| line.trim().parse::<u64>().ok())
        })
        .unwrap_or(0);

    SystemInfo {
        arch,
        foreign,
        disk_free,
    }
}

// ---------------------------------------------------------------------------
// 安装流程
// ---------------------------------------------------------------------------

fn run_install(
    app: AppHandle,
    listener: UnixListener,
    socket: String,
    helper: String,
    deb: String,
    kind: String,
    reinstall: bool,
    conf_policy: String,
) -> Result<(), String> {
    let mut command = Command::new("pkexec");
    command
        .arg("--disable-internal-agent")
        .arg(&helper)
        .arg("--socket")
        .arg(&socket)
        .arg("--kind")
        .arg(&kind)
        .arg("--conf-policy")
        .arg(&conf_policy)
        .arg("--deb")
        .arg(&deb);
    if reinstall {
        command.arg("--reinstall");
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ierr_detail("error.spawnHelper", e))?;

    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(stderr) = child.stderr.take() {
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 60 {
                    tail.pop_front();
                }
            }
        });
    }
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(
            move || {
                for _ in BufReader::new(stdout).lines().map_while(Result::ok) {}
            },
        );
    }

    listener
        .set_nonblocking(true)
        .map_err(|e| ierr_detail("error.socketSetup", e))?;

    let deadline = Instant::now() + Duration::from_secs(300);
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    let _ = std::fs::remove_file(&socket);
                    let message = pkexec_message(&stderr_tail, status.code());
                    let _ = app.emit(
                        "install://event",
                        json!({"event": "error", "message": message}),
                    );
                    return Ok(());
                }
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = std::fs::remove_file(&socket);
                    let _ = app.emit(
                        "install://event",
                        json!({"event": "error", "message": ierr("error.authTimeout")}),
                    );
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&socket);
                return Err(ierr_detail("error.waitHelper", e));
            }
        }
    };
    let _ = std::fs::remove_file(&socket);

    let write_half = stream.try_clone().map_err(|e| e.to_string())?;
    {
        let state = app.state::<AppState>();
        *state.session.lock().map_err(|_| ierr("error.stateLock"))? = Some(write_half);
    }

    let mut finished = false;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(value) => {
                let event = value.get("event").and_then(|v| v.as_str()).unwrap_or("");
                if event == "done" {
                    dropin_manage::invalidate_caches();
                }
                if matches!(event, "done" | "error" | "cancelled") {
                    finished = true;
                }
                let _ = app.emit("install://event", value);
            }
            Err(_) => {
                let _ = app.emit("install://event", json!({"event": "log", "line": line}));
            }
        }
    }

    let _ = child.wait();
    {
        let state = app.state::<AppState>();
        if let Ok(mut session) = state.session.lock() {
            *session = None;
        };
    }

    if !finished {
        let _ = app.emit(
            "install://event",
            json!({"event": "error", "message": ierr("error.helperExited")}),
        );
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// 卸载流程
// ---------------------------------------------------------------------------

fn emit_manage(app: &AppHandle, value: serde_json::Value) {
    let _ = app.emit("manage://event", value);
}

fn emit_manage_log(app: &AppHandle, line: impl Into<String>) {
    emit_manage(app, json!({"event": "log", "line": line.into()}));
}

fn run_removal(
    app: AppHandle,
    target: InstalledApp,
    purge: bool,
    delete_user_data: bool,
    autoremove: bool,
) -> Result<(), String> {
    emit_manage(&app, json!({"event": "phase", "phase": "remove"}));

    match target.source {
        Source::AppImage => run_appimage_removal(app, target, delete_user_data),
        Source::Tarball => run_tarball_removal(app, target, delete_user_data),
        Source::Flatpak if target.scope == "user" => {
            run_flatpak_user_removal(app, target, delete_user_data)
        }
        _ => run_root_removal(app, target, purge, delete_user_data, autoremove),
    }
}

fn run_appimage_removal(
    app: AppHandle,
    target: InstalledApp,
    delete_user_data: bool,
) -> Result<(), String> {
    emit_manage(&app, json!({"event": "started"}));
    emit_manage(&app, json!({"event": "indeterminate"}));
    match dropin_manage::remove_appimage(&target, delete_user_data, &mut |line| {
        emit_manage_log(&app, line)
    }) {
        Ok(()) => {
            emit_manage(&app, json!({"event": "done", "reboot": false}));
        }
        Err(error) => {
            emit_manage(&app, json!({"event": "error", "message": error}));
        }
    }
    Ok(())
}

fn run_tarball_removal(
    app: AppHandle,
    target: InstalledApp,
    delete_user_data: bool,
) -> Result<(), String> {
    emit_manage(&app, json!({"event": "started"}));
    emit_manage(&app, json!({"event": "indeterminate"}));
    match dropin_manage::remove_tarball(&target, delete_user_data, &mut |line| {
        emit_manage_log(&app, line)
    }) {
        Ok(()) => {
            emit_manage(&app, json!({"event": "done", "reboot": false}));
        }
        Err(error) => {
            emit_manage(&app, json!({"event": "error", "message": error}));
        }
    }
    Ok(())
}

fn run_flatpak_user_removal(
    app: AppHandle,
    target: InstalledApp,
    delete_user_data: bool,
) -> Result<(), String> {
    emit_manage(&app, json!({"event": "started"}));
    emit_manage(&app, json!({"event": "indeterminate"}));
    emit_manage_log(
        &app,
        format!("Running: flatpak uninstall --user {}", target.package),
    );

    let mut command = Command::new("flatpak");
    command
        .args([
            "uninstall",
            "--user",
            "--noninteractive",
            "--assumeyes",
            &target.package,
        ])
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| ierr_detail("error.spawnFlatpak", error))?;

    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(stdout) = child.stdout.take() {
        let app = app.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                emit_manage_log(&app, line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app = app.clone();
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                emit_manage_log(&app, line.clone());
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 120 {
                    tail.pop_front();
                }
            }
        });
    }

    let status = child
        .wait()
        .map_err(|error| format!("waiting for flatpak failed: {error}"))?;
    if !status.success() {
        emit_manage(
            &app,
            json!({
                "event": "error",
                "message": tail_message(&stderr_tail, status.code()),
                "code": status.code().unwrap_or(-1),
            }),
        );
        return Ok(());
    }

    let mut removed = Vec::new();
    let mut errors = Vec::new();
    if delete_user_data {
        let result = dropin_manage::delete_user_data(&target.user_data, &mut |line| {
            emit_manage_log(&app, line)
        });
        removed = result.removed;
        errors = result.errors;
    }
    emit_manage(
        &app,
        json!({
            "event": "done",
            "reboot": false,
            "userDataRemoved": removed,
            "userDataErrors": errors,
        }),
    );
    Ok(())
}

fn run_root_removal(
    app: AppHandle,
    target: InstalledApp,
    purge: bool,
    delete_user_data: bool,
    autoremove: bool,
) -> Result<(), String> {
    let helper = find_helper()?;
    ensure_helper_capability(&helper, "remove")?;
    let socket = socket_path("remove")?;
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).map_err(|e| ierr_detail("error.socketCreate", e))?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;

    let mut command = Command::new("pkexec");
    command
        .arg("--disable-internal-agent")
        .arg(&helper)
        .arg("--socket")
        .arg(&socket)
        .arg("--action")
        .arg("remove")
        .arg("--source")
        .arg(target.source.as_str())
        .arg("--target")
        .arg(&target.package)
        .arg("--scope")
        .arg("system");
    if purge {
        command.arg("--purge");
    }
    if autoremove {
        command.arg("--autoremove");
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ierr_detail("error.spawnHelper", e))?;

    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(stderr) = child.stderr.take() {
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 80 {
                    tail.pop_front();
                }
            }
        });
    }
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(
            move || {
                for _ in BufReader::new(stdout).lines().map_while(Result::ok) {}
            },
        );
    }

    listener
        .set_nonblocking(true)
        .map_err(|e| ierr_detail("error.socketSetup", e))?;

    let deadline = Instant::now() + Duration::from_secs(300);
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    let _ = std::fs::remove_file(&socket);
                    emit_manage(
                        &app,
                        json!({
                            "event": "error",
                            "message": pkexec_message(&stderr_tail, status.code()),
                        }),
                    );
                    return Ok(());
                }
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = std::fs::remove_file(&socket);
                    emit_manage(
                        &app,
                        json!({"event": "error", "message": ierr("error.authTimeout")}),
                    );
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(error) => {
                let _ = std::fs::remove_file(&socket);
                return Err(ierr_detail("error.waitHelper", error));
            }
        }
    };
    let _ = std::fs::remove_file(&socket);

    let write_half = stream.try_clone().map_err(|e| e.to_string())?;
    {
        let state = app.state::<AppState>();
        *state
            .remove_session
            .lock()
            .map_err(|_| ierr("error.stateLock"))? = Some(write_half);
    }

    let mut finished = false;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(mut value) => {
                let event = value
                    .get("event")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string();
                if event == "done" {
                    finished = true;
                    if delete_user_data {
                        let result =
                            dropin_manage::delete_user_data(&target.user_data, &mut |line| {
                                emit_manage_log(&app, line)
                            });
                        if let Some(object) = value.as_object_mut() {
                            object.insert("userDataRemoved".into(), json!(result.removed));
                            object.insert("userDataErrors".into(), json!(result.errors));
                        }
                    }
                } else if matches!(event.as_str(), "error" | "cancelled") {
                    finished = true;
                }
                emit_manage(&app, value);
            }
            Err(_) => emit_manage(&app, json!({"event": "log", "line": line})),
        }
    }

    let _ = child.wait();
    {
        let state = app.state::<AppState>();
        if let Ok(mut session) = state.remove_session.lock() {
            *session = None;
        };
    }

    if !finished {
        emit_manage(
            &app,
            json!({"event": "error", "message": ierr("error.helperExited")}),
        );
    }
    Ok(())
}

pub(crate) fn tail_message(tail: &Mutex<VecDeque<String>>, code: Option<i32>) -> String {
    let tail = tail.lock().unwrap();
    tail.iter()
        .rev()
        .find(|line| !line.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| format!("command exited with {}", code.unwrap_or(-1)))
}

/// AppImage 安装流程：完全在用户态完成，不调用 helper。
fn install_appimage(app: &AppHandle, path: &str) -> Result<(), String> {
    let info = dropin_core::inspect(path).map_err(|error| error.to_string())?;
    if info.kind != dropin_core::PackageKind::AppImage {
        return Err(ierr("error.notAppImage"));
    }

    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ierr("error.homeMissing"))?;
    let bin_dir = home.join(".local/bin");
    let apps_dir = home.join(".local/share/applications");
    let icons_root = home.join(".local/share/icons/hicolor");

    std::fs::create_dir_all(&bin_dir).map_err(|e| ierr_detail("error.createDir", e))?;
    std::fs::create_dir_all(&apps_dir).map_err(|e| ierr_detail("error.createDir", e))?;

    let _ = app.emit("install://event", json!({"event": "started"}));
    let _ = app.emit(
        "install://event",
        json!({"event": "phase", "phase": "install"}),
    );
    emit_progress(app, 10.0, "i18n:progress.copying");

    let destination = bin_dir.join(format!("{}.AppImage", info.id));
    std::fs::copy(path, &destination).map_err(|e| {
        ierr_detail(
            "error.copyFailed",
            format!("{}: {e}", destination.display()),
        )
    })?;
    std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| ierr_detail("error.permissionFailed", e))?;

    let _ = app.emit(
        "install://event",
        json!({"event": "log", "line": format!("Copied to {}", destination.display())}),
    );
    emit_progress(app, 55.0, "i18n:progress.installingIcon");

    if let Some(data) = info.icon.as_deref() {
        if let Some((mime, bytes)) = decode_data_url(data) {
            let (dir, extension) = if mime.contains("svg") {
                (icons_root.join("scalable/apps"), "svg")
            } else {
                (icons_root.join("256x256/apps"), "png")
            };
            if std::fs::create_dir_all(&dir).is_ok() {
                let icon_path = dir.join(format!("{}.{extension}", info.id));
                let _ = std::fs::write(icon_path, bytes);
            }
        }
    }

    emit_progress(app, 80.0, "i18n:progress.creatingLauncher");

    let desktop = build_desktop_entry(&info, &destination);
    let desktop_path = apps_dir.join(format!("{}.desktop", info.id));
    std::fs::write(&desktop_path, desktop).map_err(|e| ierr_detail("error.desktopWrite", e))?;

    let _ = Command::new("update-desktop-database")
        .arg(&apps_dir)
        .output();
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(&icons_root)
        .output();

    emit_progress(app, 100.0, "i18n:progress.finishing");
    dropin_manage::invalidate_caches();
    let _ = app.emit(
        "install://event",
        json!({
            "event": "done",
            "reboot": false,
            "exec": destination.to_string_lossy(),
        }),
    );
    Ok(())
}

/// Generic tar archive install: extract into `~/.local/opt/<id>` and create a
/// user-level launcher. No root is required.
fn install_tarball(app: &AppHandle, path: &str) -> Result<(), String> {
    let info = dropin_core::inspect(path).map_err(|error| error.to_string())?;
    if info.kind != dropin_core::PackageKind::Tar {
        return Err(ierr("error.notTarball"));
    }
    let entry_exec = info
        .entry_exec
        .as_deref()
        .ok_or_else(|| ierr("error.tarNoExec"))?;

    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ierr("error.homeMissing"))?;
    let install_root = home.join(".local/opt");
    let apps_dir = home.join(".local/share/applications");
    let icons_root = home.join(".local/share/icons/hicolor");
    let destination = install_root.join(&info.id);

    std::fs::create_dir_all(&install_root).map_err(|e| ierr_detail("error.createDir", e))?;
    std::fs::create_dir_all(&apps_dir).map_err(|e| ierr_detail("error.createDir", e))?;

    let _ = app.emit("install://event", json!({"event": "started"}));
    let _ = app.emit(
        "install://event",
        json!({"event": "phase", "phase": "install"}),
    );
    emit_progress(app, 10.0, "i18n:progress.copying");

    if destination.exists() {
        std::fs::remove_dir_all(&destination)
            .map_err(|e| ierr_detail("error.removeOldArchive", e))?;
    }
    dropin_core::extract_tarball(Path::new(path), &destination)
        .map_err(|e| ierr_detail("error.tarExtract", e))?;
    let _ = app.emit(
        "install://event",
        json!({"event": "log", "line": format!("Extracted to {}", destination.display())}),
    );

    let exec_path = destination.join(entry_exec);
    if !exec_path.is_file() {
        return Err(ierr_detail("error.tarNoExec", exec_path.to_string_lossy()));
    }
    std::fs::set_permissions(&exec_path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| ierr_detail("error.permissionFailed", e))?;

    emit_progress(app, 65.0, "i18n:progress.installingIcon");
    if let Some(data) = info.icon.as_deref() {
        if let Some((mime, bytes)) = decode_data_url(data) {
            let (dir, extension) = if mime.contains("svg") {
                (icons_root.join("scalable/apps"), "svg")
            } else {
                (icons_root.join("256x256/apps"), "png")
            };
            if std::fs::create_dir_all(&dir).is_ok() {
                let icon_path = dir.join(format!("{}.{extension}", info.id));
                let _ = std::fs::write(icon_path, bytes);
            }
        }
    }

    emit_progress(app, 85.0, "i18n:progress.creatingLauncher");
    let desktop = build_tarball_desktop_entry(&info, &exec_path, &destination);
    let desktop_path = apps_dir.join(format!("{}.desktop", info.id));
    std::fs::write(&desktop_path, desktop).map_err(|e| ierr_detail("error.desktopWrite", e))?;

    let _ = Command::new("update-desktop-database")
        .arg(&apps_dir)
        .output();
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(&icons_root)
        .output();

    emit_progress(app, 100.0, "i18n:progress.finishing");
    dropin_manage::invalidate_caches();
    let _ = app.emit(
        "install://event",
        json!({
            "event": "done",
            "reboot": false,
            "exec": exec_path.to_string_lossy(),
        }),
    );
    Ok(())
}

fn build_tarball_desktop_entry(
    info: &dropin_core::PackageInfo,
    exec_path: &Path,
    install_dir: &Path,
) -> String {
    let name = sanitize_desktop_value(&info.name);
    let comment = sanitize_desktop_value(&info.synopsis);
    let categories = if info.section.is_empty() {
        "Utility;".to_string()
    } else {
        sanitize_desktop_value(&info.section)
    };
    let version = if info.version.is_empty() {
        String::new()
    } else {
        format!("X-Dropin-Version={}\n", info.version)
    };
    let exec = exec_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let install_dir = install_dir.to_string_lossy().replace('\n', " ");

    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Comment={comment}\n\
         Exec=\"{exec}\"\n\
         Icon={id}\n\
         Terminal=false\n\
         Categories={categories}\n\
         StartupWMClass={id}\n\
         {version}\
         X-Dropin-Installed=true\n\
         X-Dropin-Source=tarball\n\
         X-Dropin-InstallDir={install_dir}\n",
        id = info.id,
    )
}

fn emit_progress(app: &AppHandle, percent: f64, message: &str) {
    let _ = app.emit(
        "install://event",
        json!({
            "event": "progress",
            "pkg": message,
            "stage": "work",
            "percent": percent,
        }),
    );
}

fn decode_data_url(data: &str) -> Option<(String, Vec<u8>)> {
    let (meta, payload) = data.split_once(',')?;
    if !meta.contains("base64") {
        return None;
    }
    let mime = meta.strip_prefix("data:")?.split(';').next()?.to_string();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .ok()?;
    Some((mime, bytes))
}

fn build_desktop_entry(info: &dropin_core::PackageInfo, destination: &Path) -> String {
    let name = sanitize_desktop_value(&info.name);
    let comment = sanitize_desktop_value(&info.synopsis);
    let categories = if info.section.is_empty() {
        "Utility;".to_string()
    } else {
        sanitize_desktop_value(&info.section)
    };
    let version = if info.version.is_empty() {
        String::new()
    } else {
        format!("X-AppImage-Version={}\n", info.version)
    };
    let exec = destination.to_string_lossy().replace('"', "\\\"");

    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Comment={comment}\n\
         Exec=\"{exec}\" %U\n\
         Icon={id}\n\
         Terminal=false\n\
         Categories={categories}\n\
         StartupWMClass={id}\n\
         {version}\
         X-Dropin-Installed=true\n",
        id = info.id,
    )
}

fn sanitize_desktop_value(value: &str) -> String {
    value.replace(['\n', '\r'], " ").trim().to_string()
}

pub(crate) fn pkexec_message(tail: &Mutex<VecDeque<String>>, code: Option<i32>) -> String {
    let tail = tail.lock().unwrap();
    tail.iter()
        .rev()
        .find(|line| line.starts_with("dropin-helper:"))
        .or_else(|| tail.iter().rev().find(|line| line.starts_with("E: ")))
        .or_else(|| tail.iter().rev().find(|line| !line.trim().is_empty()))
        .map(|line| line.trim_start_matches("dropin-helper:").trim().to_string())
        .unwrap_or_else(|| ierr_detail("error.authDenied", code.unwrap_or(-1)))
}

fn simulate(path: &str) -> dropin_core::SimPlan {
    let output = Command::new("apt-get")
        .args([
            "install",
            "-s",
            "--allow-downgrades",
            "-o",
            "Debug::NoLocking=1",
            "-o",
            "APT::Get::Show-User-Simulation-Note=false",
            path,
        ])
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output();

    match output {
        Ok(output) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let mut plan = dropin_core::parse_simulate(&text);
            if !output.status.success() && plan.error.is_none() {
                plan.error = Some(fallback_error(&text));
            }
            plan
        }
        Err(error) => dropin_core::SimPlan {
            items: Vec::new(),
            error: Some(ierr_detail("error.aptRun", error)),
        },
    }
}

fn fallback_error(text: &str) -> String {
    text.lines()
        .rev()
        .map(|line| line.trim().to_string())
        .find(|line| !line.is_empty())
        .unwrap_or_else(|| ierr("error.depCheck"))
}

// ---------------------------------------------------------------------------
// 工具
// ---------------------------------------------------------------------------

fn command_line(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

pub(crate) fn find_helper() -> Result<String, String> {
    if let Ok(path) = std::env::var("DROPIN_HELPER") {
        if Path::new(&path).is_file() {
            return Ok(path);
        }
    }

    for path in [
        "/usr/local/lib/dropin/dropin-helper",
        "/usr/lib/dropin/dropin-helper",
    ] {
        if Path::new(path).is_file() {
            if safe_helper(path) {
                return Ok(path.to_string());
            }
            eprintln!("dropin: {path} 不是 root 所有或权限不安全，已忽略");
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [dir.join("dropin-helper"), dir.join("../dropin-helper")] {
                if candidate.is_file() && safe_helper(&candidate.to_string_lossy()) {
                    return candidate
                        .canonicalize()
                        .map(|path| path.to_string_lossy().into_owned())
                        .map_err(|e| e.to_string());
                }
            }
        }
    }

    Err(ierr("error.helperNotFound"))
}

/// pkexec 自己也会拒绝不安全的 helper；这里提前检查，给出更清楚的错误。
fn safe_helper(path: &str) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    meta.is_file() && meta.uid() == 0 && (meta.mode() & 0o022) == 0
}

pub(crate) fn ensure_helper_capability(helper: &str, capability: &str) -> Result<(), String> {
    let output = Command::new(helper).arg("--capabilities").output();
    let Ok(output) = output else {
        return Err(ierr("error.helperOutdated"));
    };
    if !output.status.success() {
        return Err(ierr("error.helperOutdated"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let caps = text
        .split("capabilities=")
        .nth(1)
        .and_then(|value| value.split(';').next())
        .unwrap_or("");
    if caps.split(',').any(|value| value.trim() == capability) {
        Ok(())
    } else {
        Err(ierr("error.helperOutdated"))
    }
}

pub(crate) fn socket_path(kind: &str) -> Result<String, String> {
    let base = std::env::var("XDG_RUNTIME_DIR").map_err(|_| ierr("error.xdgRuntime"))?;
    let dir = PathBuf::from(base).join("dropin");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    Ok(dir
        .join(format!("{kind}-{}.sock", std::process::id()))
        .to_string_lossy()
        .into_owned())
}

/// 解析 .desktop 的 Exec 字段：去掉 %f 之类的字段码，处理引号。
fn split_exec(exec: &str) -> Vec<String> {
    let mut cleaned = String::new();
    let mut chars = exec.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            chars.next();
        } else {
            cleaned.push(ch);
        }
    }

    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut started = false;

    for ch in cleaned.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
                started = true;
            }
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    started = true;
                }
                ' ' | '\t' => {
                    if started || !current.is_empty() {
                        out.push(std::mem::take(&mut current));
                        started = false;
                    }
                }
                _ => {
                    current.push(ch);
                    started = true;
                }
            },
        }
    }
    if started || !current.is_empty() {
        out.push(current);
    }
    out
}

fn main() {
    let manage_flag = std::env::args()
        .skip(1)
        .any(|arg| arg == "--manage" || arg == "-m");

    let mut initial = std::env::args().skip(1).find_map(|arg| {
        let path = Path::new(&arg);
        if path.is_file() && dropin_core::detect(path).is_ok() {
            std::fs::canonicalize(path)
                .ok()
                .map(|path| path.to_string_lossy().into_owned())
        } else {
            None
        }
    });
    if initial.is_none() {
        initial = std::env::args().skip(1).find_map(|arg| {
            let path = Path::new(&arg);
            path.is_file()
                .then(|| std::fs::canonicalize(path).ok())
                .flatten()
                .map(|path| path.to_string_lossy().into_owned())
        });
    }

    // One app, one launcher: opening Dropin without a package shows the manager.
    // A package argument still opens the installer preview.
    let manage_mode = manage_flag || initial.is_none();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let mut handled = false;
            for arg in argv.iter().skip(1) {
                if arg == "--manage" || arg == "-m" {
                    let _ = app.emit("app://manage", ());
                    handled = true;
                } else if Path::new(arg).is_file() {
                    let _ = app.emit("app://open", arg.clone());
                    handled = true;
                }
            }
            if !handled {
                let _ = app.emit("app://manage", ());
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .manage(AppState {
            initial: Mutex::new(initial),
            session: Mutex::new(None),
            manage_mode,
            apps: Mutex::new(HashMap::new()),
            updates: Mutex::new(HashMap::new()),
            remove_session: Mutex::new(None),
            removing: AtomicBool::new(false),
            updating: AtomicBool::new(false),
            cleaning: AtomicBool::new(false),
            self_updating: AtomicBool::new(false),
        })
        .manage(theme::ThemeState(Mutex::new(theme::read())))
        .setup(move |app| {
            let native_chrome = app
                .state::<theme::ThemeState>()
                .0
                .lock()
                .map(|theme| theme.native_chrome)
                .unwrap_or(false);

            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("Dropin")
            .inner_size(820.0, 700.0)
            .min_inner_size(620.0, 560.0)
            .center()
            .resizable(true)
            .decorations(native_chrome)
            .build()?;

            theme::start_watch(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inspect_package,
            simulate_deb,
            install_package,
            cancel_install,
            get_theme,
            get_locale,
            get_initial_path,
            pick_deb,
            launch_app,
            system_info,
            ui_log,
            dev_flags,
            installed_version,
            is_default_handler,
            set_default_handler,
            create_launcher,
            find_launcher,
            get_manage_mode,
            list_installed,
            updates::list_updates,
            updates::update_app,
            updates::update_all,
            cleanup::preview_cleanup,
            cleanup::run_cleanup,
            self_update::check_dropin_update,
            self_update::dropin_version,
            self_update::install_dropin_update,
            self_update::open_url,
            self_update::restart_dropin,
            preview_removal,
            remove_app,
            cancel_removal
        ])
        .run(tauri::generate_context!())
        .expect("Failed to start Dropin");
}
