//! Flatpak：系统级和用户级安装都通过 `flatpak list --app` 枚举。

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::desktop;
use crate::icons;
use crate::model::{InstalledApp, Source};

pub fn list_apps() -> Vec<InstalledApp> {
    let output = match Command::new("flatpak")
        .args([
            "list",
            "--app",
            "--columns=application,name,version,size,origin,installation",
        ])
        .output()
    {
        Ok(output) if output.status.success() => output,
        _ => return Vec::new(),
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let mut apps = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 6 {
            continue;
        }
        let app_id = fields[0].trim();
        if app_id.is_empty() {
            continue;
        }
        let raw_size = fields[3].trim().to_string();
        let scope = match fields[5].trim() {
            "user" => "user",
            _ => "system",
        };
        let desktop_path = find_desktop(app_id, scope);
        let info = desktop_path.as_deref().and_then(desktop::parse_file);

        let mut app = InstalledApp::new(Source::Flatpak, app_id);
        // 同一个 Flatpak 可能同时装在 system 和 user；ID 必须带 scope，避免缓存/按钮串台。
        app.id = format!("flatpak:{scope}:{app_id}");
        app.name = fields[1]
            .trim()
            .to_string()
            .chars()
            .take(200)
            .collect::<String>();
        if app.name.is_empty() {
            app.name = info
                .as_ref()
                .map(|info| info.name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| app_id.to_string());
        }
        app.version = fields[2].trim().to_string();
        app.size = parse_size(&raw_size);
        app.size_display = if raw_size.is_empty() {
            None
        } else {
            Some(raw_size)
        };
        app.summary = info
            .as_ref()
            .map(|info| info.comment.clone())
            .unwrap_or_default();
        app.scope = scope.to_string();
        app.origin = Some(fields[4].trim().to_string()).filter(|value| !value.is_empty());
        app.icon = info
            .as_ref()
            .and_then(|info| info.icon.as_deref())
            .and_then(icons::resolve)
            .or_else(|| icons::resolve(app_id));
        if let Some(path) = &desktop_path {
            app.desktop_id = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned());
            app.desktop_path = Some(path.to_string_lossy().into_owned());
            app.has_desktop = true;
        }
        if let Some(info) = &info {
            app.exec = Some(info.exec.clone());
        }
        app.user_data = crate::userdata::existing_flatpak_data(app_id);
        apps.push(app);
    }
    apps
}

fn find_desktop(app_id: &str, scope: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut candidates = Vec::new();
    if let Some(home) = &home {
        candidates.push(
            home.join(".local/share/flatpak/exports/share/applications")
                .join(format!("{app_id}.desktop")),
        );
        candidates.push(
            home.join(".local/share/flatpak/app")
                .join(app_id)
                .join("current/active/files/share/applications")
                .join(format!("{app_id}.desktop")),
        );
    }
    candidates.push(
        Path::new("/var/lib/flatpak/exports/share/applications").join(format!("{app_id}.desktop")),
    );
    candidates.push(
        Path::new("/var/lib/flatpak/app")
            .join(app_id)
            .join("current/active/files/share/applications")
            .join(format!("{app_id}.desktop")),
    );

    if scope == "system" && candidates.len() >= 2 {
        candidates.rotate_left(2);
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn parse_size(raw: &str) -> u64 {
    let raw = raw.replace(['\u{00a0}', '\u{202f}'], " ");
    let raw = raw.trim();
    if raw.is_empty() {
        return 0;
    }
    let split = raw
        .find(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == ','))
        .unwrap_or(raw.len());
    let number = raw[..split].replace(',', ".").parse::<f64>().ok();
    let unit = raw[split..].trim().to_ascii_lowercase();
    let Some(number) = number else {
        return 0;
    };
    let factor = match unit.as_str() {
        "b" => 1.0,
        "kb" | "kib" => 1024.0,
        "mb" | "mib" => 1024.0 * 1024.0,
        "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1024.0 * 1024.0,
    };
    (number * factor) as u64
}
