//! 卸载前的模拟，以及用户态 AppImage 的清理。

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::model::{InstalledApp, RemovalPreview, Source};

pub fn preview(app: &InstalledApp, purge: bool) -> RemovalPreview {
    let mut preview = RemovalPreview {
        user_data: app.user_data.clone(),
        running: crate::running::is_running(app),
        ..RemovalPreview::default()
    };

    if app.source != Source::Apt {
        return preview;
    }

    let mode = if purge { "purge" } else { "remove" };
    let output = Command::new("apt-get")
        .args([
            mode,
            "-s",
            "-y",
            "-o",
            "Debug::NoLocking=1",
            "-o",
            "APT::Get::Show-User-Simulation-Note=false",
            &app.package,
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
            let plan = dropin_core::parse_simulate(&text);
            preview.items = plan.items.into_iter().map(|item| item.name).collect();
            if !output.status.success() && plan.error.is_none() {
                preview.error = Some(fallback_error(&text));
            } else {
                preview.error = plan.error;
            }
        }
        Err(error) => {
            preview.error = Some(format!("could not run apt-get: {error}"));
        }
    }
    preview
}

fn fallback_error(text: &str) -> String {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("apt-get simulation failed")
        .to_string()
}

/// 清理 Dropin 安装的 AppImage、启动器、图标和可选的用户数据。
/// 文件会优先通过 `gio trash` 移入回收站，失败时再永久删除。
pub fn remove_appimage(
    app: &InstalledApp,
    delete_user_data: bool,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    remove_portable(app, delete_user_data, false, log)
}

/// 清理 Dropin 以 tar 包形式安装的应用目录、启动器、图标和可选的用户数据。
pub fn remove_tarball(
    app: &InstalledApp,
    delete_user_data: bool,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    remove_portable(app, delete_user_data, true, log)
}

fn remove_portable(
    app: &InstalledApp,
    delete_user_data: bool,
    tarball: bool,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Err("HOME is not set".to_string());
    };
    let mut errors = Vec::new();

    if let Some(path) = app.desktop_path.as_deref() {
        let path = Path::new(path);
        if path.starts_with(home.join(".local/share/applications")) {
            trash_or_remove(path, log, &mut errors);
        }
    }

    remove_desktop_shortcuts(&home, app, log, &mut errors);

    if tarball {
        if let Some(directory) = app.install_dir.as_deref() {
            let path = Path::new(directory);
            let safe = !path
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir));
            let opt_root = home.join(".local/opt");
            if safe && path.starts_with(&opt_root) && path != opt_root {
                trash_or_remove_tree(path, log, &mut errors);
            } else {
                errors.push(format!(
                    "refusing to remove archive install outside ~/.local/opt: {directory}"
                ));
            }
        }
    } else if let Some(binary) = app.binary_path.as_deref() {
        let path = Path::new(binary);
        let safe = !path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir));
        if safe && path.starts_with(&home) && path.starts_with(home.join(".local/bin")) {
            trash_or_remove(path, log, &mut errors);
        } else {
            errors.push(format!(
                "refusing to remove binary outside ~/.local/bin: {binary}"
            ));
        }
    }

    if let Some(icon) = app.desktop_id.as_deref() {
        remove_icons(&home, icon, log, &mut errors);
    }

    if delete_user_data {
        let result = crate::userdata::delete(&app.user_data, log);
        errors.extend(result.errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn trash_or_remove(path: &Path, log: &mut dyn FnMut(String), errors: &mut Vec<String>) {
    if !path.exists() {
        return;
    }
    let trashed = Command::new("gio")
        .args(["trash"])
        .arg(path)
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if trashed && !path.exists() {
        log(format!("Moved to trash: {}", path.display()));
        return;
    }
    match std::fs::remove_file(path) {
        Ok(()) => log(format!("Removed {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            log(format!("Could not remove {}: {error}", path.display()));
            errors.push(format!("{}: {error}", path.display()));
        }
    }
}

fn trash_or_remove_tree(path: &Path, log: &mut dyn FnMut(String), errors: &mut Vec<String>) {
    if !path.exists() {
        return;
    }
    let trashed = Command::new("gio")
        .args(["trash"])
        .arg(path)
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if trashed && !path.exists() {
        log(format!("Moved to trash: {}", path.display()));
        return;
    }
    match std::fs::remove_dir_all(path) {
        Ok(()) => log(format!("Removed {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            log(format!("Could not remove {}: {error}", path.display()));
            errors.push(format!("{}: {error}", path.display()));
        }
    }
}

fn remove_desktop_shortcuts(
    home: &Path,
    app: &InstalledApp,
    log: &mut dyn FnMut(String),
    errors: &mut Vec<String>,
) {
    let mut dirs = vec![
        home.join("Desktop"),
        home.join("桌面"),
        home.join(".local/share/applications"),
    ];
    if let Ok(output) = Command::new("xdg-user-dir").arg("DESKTOP").output() {
        if output.status.success() {
            let dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !dir.is_empty() {
                dirs.push(PathBuf::from(dir));
            }
        }
    }
    dirs.sort();
    dirs.dedup();

    let binary = app.binary_path.as_deref().unwrap_or("");
    let id = app.desktop_id.as_deref().unwrap_or("");
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if !text.contains("X-Dropin-Installed=true") && !text.contains("X-Dropin-Launcher=true")
            {
                continue;
            }
            let matches = if binary.is_empty() {
                !id.is_empty() && text.contains(id)
            } else {
                text.contains(binary)
            };
            if matches {
                trash_or_remove(&path, log, errors);
            }
        }
    }
}

fn remove_icons(home: &Path, icon_id: &str, log: &mut dyn FnMut(String), errors: &mut Vec<String>) {
    let roots = [
        home.join(".local/share/icons/hicolor"),
        home.join(".local/share/flatpak/exports/share/icons/hicolor"),
    ];
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let apps = entry.path().join("apps");
            let Ok(files) = std::fs::read_dir(apps) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
                    continue;
                };
                if stem == icon_id {
                    trash_or_remove(&path, log, errors);
                }
            }
        }
    }
}
