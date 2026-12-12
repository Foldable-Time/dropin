//! Update discovery and update flows for APT, Flatpak, and Snap.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};

use dropin_manage::{Source, UpdateEntry};

use crate::{
    ensure_helper_capability, find_helper, ierr, ierr_detail, pkexec_message, socket_path,
    tail_message, AppState,
};

#[tauri::command]
pub async fn list_updates(state: State<'_, AppState>) -> Result<Vec<UpdateEntry>, String> {
    let updates = tauri::async_runtime::spawn_blocking(dropin_manage::list_updates)
        .await
        .map_err(|error| error.to_string())?;
    if let Ok(mut cache) = state.updates.lock() {
        cache.clear();
        for update in &updates {
            cache.insert(update.id.clone(), update.clone());
        }
    }
    Ok(updates)
}

#[tauri::command]
pub fn update_app(app: AppHandle, app_id: String) -> Result<(), String> {
    start_update(app, vec![app_id], false)
}

#[tauri::command]
pub fn update_all(app: AppHandle) -> Result<(), String> {
    start_update(app, Vec::new(), true)
}

fn start_update(app: AppHandle, ids: Vec<String>, all: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.updating.swap(true, Ordering::SeqCst) {
        return Err(ierr("error.busyUpdate"));
    }
    if state.removing.load(Ordering::SeqCst) {
        state.updating.store(false, Ordering::SeqCst);
        return Err(ierr("error.busyRemoval"));
    }
    if state.cleaning.load(Ordering::SeqCst) {
        state.updating.store(false, Ordering::SeqCst);
        return Err(ierr("error.busyCleanup"));
    }
    let busy_install = match state.session.lock() {
        Ok(session) => session.is_some(),
        Err(_) => {
            state.updating.store(false, Ordering::SeqCst);
            return Err(ierr("error.stateLock"));
        }
    };
    if busy_install {
        state.updating.store(false, Ordering::SeqCst);
        return Err(ierr("error.busy"));
    }

    let entries: Vec<UpdateEntry> = match state.updates.lock() {
        Ok(cache) if all => cache.values().cloned().collect(),
        Ok(cache) => ids.iter().filter_map(|id| cache.get(id).cloned()).collect(),
        Err(_) => {
            state.updating.store(false, Ordering::SeqCst);
            return Err(ierr("error.stateLock"));
        }
    };
    if entries.is_empty() {
        state.updating.store(false, Ordering::SeqCst);
        return Err(ierr("error.noUpdates"));
    }

    let handle = app.clone();
    std::thread::spawn(move || {
        if let Err(message) = run_update_entries(handle.clone(), entries, all) {
            emit_update(&handle, json!({"event": "error", "message": message}));
        }
        dropin_manage::invalidate_caches();
        let state = handle.state::<AppState>();
        state.updating.store(false, Ordering::SeqCst);
    });
    Ok(())
}

fn emit_update(app: &AppHandle, value: serde_json::Value) {
    let _ = app.emit("update://event", value);
}

fn emit_update_log(app: &AppHandle, line: impl Into<String>) {
    emit_update(app, json!({"event": "log", "line": line.into()}));
}

fn run_update_entries(app: AppHandle, entries: Vec<UpdateEntry>, all: bool) -> Result<(), String> {
    emit_update(&app, json!({"event": "started"}));

    let mut groups: BTreeMap<(u8, String), Vec<UpdateEntry>> = BTreeMap::new();
    for entry in entries {
        let rank = match entry.source {
            Source::Apt => 0,
            Source::Flatpak if entry.scope == "user" => 2,
            Source::Flatpak => 1,
            Source::Snap => 3,
            Source::AppImage => 4,
            Source::Tarball => 5,
        };
        groups
            .entry((rank, format!("{}:{}", entry.source.as_str(), entry.scope)))
            .or_default()
            .push(entry);
    }

    let mut reboot = false;
    for (_, group) in groups {
        let first = &group[0];
        let source = first.source;
        let scope = first.scope.clone();
        let target = if all || group.len() > 1 {
            "all".to_string()
        } else {
            first.package.clone()
        };
        emit_update(
            &app,
            json!({
                "event": "group",
                "source": source.as_str(),
                "scope": scope,
                "count": group.len(),
                "target": target,
            }),
        );

        let result = match source {
            Source::Apt => run_root_update(&app, "apt", &target, "system"),
            Source::Flatpak if scope == "user" => run_flatpak_user_update(&app, &target),
            Source::Flatpak => run_root_update(&app, "flatpak", &target, "system"),
            Source::Snap => run_root_update(&app, "snap", &target, "system"),
            Source::AppImage | Source::Tarball => Ok((true, false)),
        };

        match result {
            Ok((true, group_reboot)) => reboot |= group_reboot,
            Ok((false, _)) => return Ok(()),
            Err(message) => return Err(message),
        }
    }

    emit_update(&app, json!({"event": "done", "reboot": reboot}));
    Ok(())
}

fn run_root_update(
    app: &AppHandle,
    source: &str,
    target: &str,
    scope: &str,
) -> Result<(bool, bool), String> {
    let helper = find_helper()?;
    ensure_helper_capability(&helper, "update")?;
    let socket = socket_path("update")?;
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
        .arg("update")
        .arg("--source")
        .arg(source)
        .arg("--target")
        .arg(target)
        .arg("--scope")
        .arg(scope);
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
                    emit_update(
                        app,
                        json!({
                            "event": "error",
                            "message": pkexec_message(&stderr_tail, status.code()),
                        }),
                    );
                    return Ok((false, false));
                }
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = std::fs::remove_file(&socket);
                    emit_update(
                        app,
                        json!({"event": "error", "message": ierr("error.authTimeout")}),
                    );
                    return Ok((false, false));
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

    let mut success = true;
    let mut reboot = false;
    let mut finished = false;
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(value) => {
                let event = value
                    .get("event")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string();
                if event == "done" {
                    finished = true;
                    reboot = value
                        .get("reboot")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false);
                } else if event == "error" {
                    finished = true;
                    success = false;
                    emit_update(app, value);
                } else {
                    emit_update(app, value);
                }
            }
            Err(_) => emit_update_log(app, line),
        }
    }

    let _ = child.wait();
    if !finished {
        success = false;
        emit_update(
            app,
            json!({"event": "error", "message": ierr("error.helperExited")}),
        );
    }
    Ok((success, reboot))
}

fn run_flatpak_user_update(app: &AppHandle, target: &str) -> Result<(bool, bool), String> {
    emit_update(app, json!({"event": "indeterminate"}));
    emit_update_log(app, format!("Running: flatpak update --user {target}"));

    let mut command = Command::new("flatpak");
    command.args(["update", "--user", "--noninteractive", "--assumeyes"]);
    if target != "all" {
        command.arg(target);
    }
    command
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
                emit_update_log(&app, line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app = app.clone();
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                emit_update_log(&app, line.clone());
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
        emit_update(
            app,
            json!({
                "event": "error",
                "message": tail_message(&stderr_tail, status.code()),
                "code": status.code().unwrap_or(-1),
            }),
        );
        return Ok((false, false));
    }
    Ok((true, false))
}
