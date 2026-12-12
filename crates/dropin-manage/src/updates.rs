//! Available updates across APT, Flatpak, and Snap.

use std::collections::HashMap;
use std::process::Command;

use dropin_core::{parse_simulate, SimAction};
use serde::Serialize;

use crate::model::{InstalledApp, Source};
use crate::{apt, flatpak, snap};

#[derive(Debug, Clone, Serialize)]
pub struct UpdateEntry {
    /// Stable ID, e.g. `apt:chromium`, `flatpak:system:org.gnome.Builder`, `snap:firefox`.
    pub id: String,
    pub source: Source,
    /// APT binary package, Flatpak app ID, or Snap name.
    pub package: String,
    pub name: String,
    pub current_version: String,
    pub new_version: String,
    pub summary: String,
    pub size: u64,
    pub icon: Option<String>,
    pub scope: String,
    pub origin: Option<String>,
}

pub fn list_updates() -> Vec<UpdateEntry> {
    let mut updates = apt_updates();
    updates.extend(flatpak_updates());
    updates.extend(snap_updates());
    updates.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.source.label().cmp(b.source.label()))
    });
    updates
}

fn apt_updates() -> Vec<UpdateEntry> {
    let output = Command::new("apt-get")
        .args([
            "upgrade",
            "-s",
            "-o",
            "Debug::NoLocking=1",
            "-o",
            "APT::Get::Show-User-Simulation-Note=false",
        ])
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let plan = parse_simulate(&text);
    let apps = apt::list_apps(true).unwrap_or_default();
    let mut by_binary: HashMap<String, InstalledApp> = HashMap::new();
    let mut by_name: HashMap<String, InstalledApp> = HashMap::new();
    for app in apps {
        by_name
            .entry(
                app.package
                    .split(':')
                    .next()
                    .unwrap_or(&app.package)
                    .to_string(),
            )
            .or_insert_with(|| app.clone());
        by_binary.entry(app.package.clone()).or_insert(app);
    }

    let mut updates = Vec::new();
    for item in plan.items {
        if item.action != SimAction::Upgrade {
            continue;
        }
        let Some(new_version) = item.to.clone().filter(|value| !value.is_empty()) else {
            continue;
        };
        let bare = item.name.split(':').next().unwrap_or(&item.name);
        let app = by_binary.get(&item.name).or_else(|| by_name.get(bare));
        let mut update = UpdateEntry {
            id: format!("apt:{}", item.name),
            source: Source::Apt,
            package: item.name.clone(),
            name: app
                .map(|app| app.name.clone())
                .unwrap_or_else(|| bare.to_string()),
            current_version: item.from.clone().unwrap_or_default(),
            new_version,
            summary: app.map(|app| app.summary.clone()).unwrap_or_default(),
            size: app.map(|app| app.size).unwrap_or(0),
            icon: app.and_then(|app| app.icon.clone()),
            scope: "system".to_string(),
            origin: None,
        };
        if update.name.is_empty() {
            update.name = bare.to_string();
        }
        updates.push(update);
    }
    updates
}

fn flatpak_updates() -> Vec<UpdateEntry> {
    let installed = flatpak::list_apps();
    let mut updates = Vec::new();

    for scope in ["system", "user"] {
        let scope_flag = if scope == "user" {
            "--user"
        } else {
            "--system"
        };
        let output = Command::new("flatpak")
            .args([
                "remote-ls",
                "--updates",
                "--app",
                "--columns=application,version,branch,origin,download-size",
                scope_flag,
            ])
            .env("LC_ALL", "C")
            .output();
        let Ok(output) = output else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 5 {
                continue;
            }
            let app_id = fields[0].trim();
            if app_id.is_empty() {
                continue;
            }
            let new_version = fields[1].trim();
            let branch = fields[2].trim();
            let origin = fields[3].trim();
            let download_size = parse_size(fields[4].trim());
            let app = installed
                .iter()
                .find(|app| app.package == app_id && app.scope == scope)
                .or_else(|| installed.iter().find(|app| app.package == app_id));
            let current_version = app.map(|app| app.version.clone()).unwrap_or_default();
            let new_version = if new_version.is_empty() {
                branch.to_string()
            } else {
                new_version.to_string()
            };
            if !current_version.is_empty() && current_version == new_version {
                continue;
            }
            updates.push(UpdateEntry {
                id: format!("flatpak:{scope}:{app_id}"),
                source: Source::Flatpak,
                package: app_id.to_string(),
                name: app
                    .map(|app| app.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| app_id.to_string()),
                current_version,
                new_version,
                summary: app.map(|app| app.summary.clone()).unwrap_or_default(),
                size: if download_size > 0 {
                    download_size
                } else {
                    app.map(|app| app.size).unwrap_or(0)
                },
                icon: app.and_then(|app| app.icon.clone()),
                scope: scope.to_string(),
                origin: Some(origin.to_string()).filter(|value| !value.is_empty()),
            });
        }
    }
    updates
}

fn snap_updates() -> Vec<UpdateEntry> {
    let installed = snap::list_apps(true);
    let output = Command::new("snap")
        .args(["refresh", "--list"])
        .env("LC_ALL", "C")
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);

    let mut updates = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("Name ") || trimmed.starts_with("All snaps") {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let name = parts[0];
        if name.is_empty()
            || !name.chars().all(|ch| {
                ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_' | '.')
            })
        {
            continue;
        }
        let new_version = parts[1].to_string();
        let size = parse_size(parts[3]);
        let publisher = parts[4].to_string();
        let app = installed.iter().find(|app| app.package == name);
        let current_version = app.map(|app| app.version.clone()).unwrap_or_default();
        if !current_version.is_empty() && current_version == new_version {
            continue;
        }
        updates.push(UpdateEntry {
            id: format!("snap:{name}"),
            source: Source::Snap,
            package: name.to_string(),
            name: app
                .map(|app| app.name.clone())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| name.to_string()),
            current_version,
            new_version,
            summary: app.map(|app| app.summary.clone()).unwrap_or_default(),
            size,
            icon: app.and_then(|app| app.icon.clone()),
            scope: "system".to_string(),
            origin: Some(publisher).filter(|value| !value.is_empty()),
        });
    }
    updates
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
