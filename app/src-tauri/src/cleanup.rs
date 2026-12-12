//! System cleanup orchestration.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use dropin_manage::CleanupPreview;

use crate::{
    ensure_helper_capability, find_helper, ierr, ierr_detail, pkexec_message, socket_path,
    tail_message, AppState,
};

#[tauri::command]
pub async fn preview_cleanup() -> Result<CleanupPreview, String> {
    tauri::async_runtime::spawn_blocking(dropin_manage::cleanup::preview)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn run_cleanup(app: AppHandle, kind: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.cleaning.swap(true, Ordering::SeqCst) {
        return Err(ierr("error.busyCleanup"));
    }
    if state.removing.load(Ordering::SeqCst) {
        state.cleaning.store(false, Ordering::SeqCst);
        return Err(ierr("error.busyRemoval"));
    }
    if state.updating.load(Ordering::SeqCst) {
        state.cleaning.store(false, Ordering::SeqCst);
        return Err(ierr("error.busyUpdate"));
    }
    let busy_install = match state.session.lock() {
        Ok(session) => session.is_some(),
        Err(_) => {
            state.cleaning.store(false, Ordering::SeqCst);
            return Err(ierr("error.stateLock"));
        }
    };
    if busy_install {
        state.cleaning.store(false, Ordering::SeqCst);
        return Err(ierr("error.busy"));
    }

    let handle = app.clone();
    std::thread::spawn(move || {
        let result = run_cleanup_flow(handle.clone(), &kind);
        if let Err(message) = result {
            emit_cleanup(&handle, json!({"event": "error", "message": message}));
        }
        dropin_manage::invalidate_caches();
        let state = handle.state::<AppState>();
        state.cleaning.store(false, Ordering::SeqCst);
    });
    Ok(())
}

fn emit_cleanup(app: &AppHandle, value: serde_json::Value) {
    let _ = app.emit("cleanup://event", value);
}

fn emit_cleanup_log(app: &AppHandle, line: impl Into<String>) {
    emit_cleanup(app, json!({"event": "log", "line": line.into()}));
}

fn run_cleanup_flow(app: AppHandle, kind: &str) -> Result<(), String> {
    emit_cleanup(&app, json!({"event": "started"}));
    let ok = match kind {
        "apt_autoremove" => run_root_cleanup(&app, "apt", "autoremove")?,
        "apt_cache" => run_root_cleanup(&app, "apt", "cache")?,
        "flatpak_unused" => {
            if run_root_cleanup(&app, "flatpak", "unused")? {
                run_user_flatpak_cleanup(&app)?
            } else {
                false
            }
        }
        other => return Err(format!("unknown cleanup task: {other}")),
    };
    if ok {
        emit_cleanup(&app, json!({"event": "done"}));
    }
    Ok(())
}

fn run_root_cleanup(app: &AppHandle, source: &str, target: &str) -> Result<bool, String> {
    let helper = find_helper()?;
    ensure_helper_capability(&helper, "cleanup")?;
    let socket = socket_path("cleanup")?;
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
        .arg("cleanup")
        .arg("--source")
        .arg(source)
        .arg("--target")
        .arg(target)
        .arg("--scope")
        .arg("system");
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
                    emit_cleanup(
                        app,
                        json!({
                            "event": "error",
                            "message": pkexec_message(&stderr_tail, status.code()),
                        }),
                    );
                    return Ok(false);
                }
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = std::fs::remove_file(&socket);
                    emit_cleanup(
                        app,
                        json!({"event": "error", "message": ierr("error.authTimeout")}),
                    );
                    return Ok(false);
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

    let mut finished = false;
    let mut success = true;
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
                } else if event == "error" {
                    finished = true;
                    success = false;
                    emit_cleanup(app, value);
                } else {
                    emit_cleanup(app, value);
                }
            }
            Err(_) => emit_cleanup_log(app, line),
        }
    }

    let _ = child.wait();
    if !finished {
        success = false;
        emit_cleanup(
            app,
            json!({"event": "error", "message": ierr("error.helperExited")}),
        );
    }
    Ok(success)
}

fn run_user_flatpak_cleanup(app: &AppHandle) -> Result<bool, String> {
    emit_cleanup(app, json!({"event": "indeterminate"}));
    emit_cleanup_log(app, "Running: flatpak uninstall --unused --user");

    let mut command = Command::new("flatpak");
    command
        .args([
            "uninstall",
            "--unused",
            "--user",
            "--noninteractive",
            "--assumeyes",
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
                emit_cleanup_log(&app, line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app = app.clone();
        let tail = Arc::clone(&stderr_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                emit_cleanup_log(&app, line.clone());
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
        emit_cleanup(
            app,
            json!({
                "event": "error",
                "message": tail_message(&stderr_tail, status.code()),
                "code": status.code().unwrap_or(-1),
            }),
        );
        return Ok(false);
    }
    Ok(true)
}
