//! Snap：仅在系统安装了 snapd 时出现。

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::desktop::{self, DesktopInfo};
use crate::icons;
use crate::model::{InstalledApp, Source};

#[derive(Debug, Clone)]
struct SnapPackage {
    name: String,
    version: String,
    publisher: String,
    summary: String,
}

pub fn list_apps(include_all: bool) -> Vec<InstalledApp> {
    let packages = match query_snaps() {
        Ok(packages) => packages,
        Err(_) => return Vec::new(),
    };

    let mut apps = Vec::new();
    for package in packages {
        let candidates = desktop_candidates(&package.name);
        let chosen = choose(&candidates, &package);
        if chosen.is_none() && !include_all {
            continue;
        }

        let mut app = InstalledApp::new(Source::Snap, package.name.clone());
        let info = chosen.as_ref().map(|(_, info)| info);
        app.name = info
            .map(|info| info.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| package.name.clone());
        app.version = package.version.clone();
        app.summary = info
            .map(|info| info.comment.clone())
            .filter(|comment| !comment.is_empty())
            .unwrap_or_else(|| package.summary.clone());
        app.scope = "system".to_string();
        app.origin = Some(package.publisher.clone()).filter(|value| !value.is_empty());
        app.icon = info
            .and_then(|info| info.icon.as_deref())
            .and_then(icons::resolve)
            .or_else(|| icons::resolve(&package.name));
        if let Some((path, info)) = chosen {
            app.desktop_id = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned());
            app.desktop_path = Some(path.to_string_lossy().into_owned());
            app.exec = Some(info.exec.clone());
            app.has_desktop = true;
        }
        if package.name == "snapd" || package.name == "bare" || package.name.starts_with("core") {
            app.protected = true;
            app.protected_reason = Some("protect.system".to_string());
        }
        app.user_data = crate::userdata::existing_candidates(&[&package.name]);
        apps.push(app);
    }
    apps
}

fn query_snaps() -> Result<Vec<SnapPackage>, String> {
    let output = Command::new("snap")
        .arg("list")
        .output()
        .map_err(|error| format!("could not run snap: {error}"))?;
    if !output.status.success() {
        return Err("snap list failed".to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines();
    let Some(header) = lines.next() else {
        return Ok(Vec::new());
    };

    let keys = [
        "Name",
        "Version",
        "Rev",
        "Tracking",
        "Publisher",
        "Notes",
        "Summary",
    ];
    let positions: Vec<Option<usize>> = keys.iter().map(|key| header.find(key)).collect();
    let fixed = positions.iter().all(Option::is_some);

    let mut packages = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Name ")
            || trimmed.starts_with("No snaps are installed")
        {
            continue;
        }

        let fields: Vec<String> = if fixed {
            let starts: Vec<usize> = positions.iter().map(|value| value.unwrap()).collect();
            (0..starts.len())
                .map(|index| {
                    let start = starts[index];
                    let end = starts.get(index + 1).copied().unwrap_or(line.len());
                    line.get(start..end.min(line.len()))
                        .unwrap_or("")
                        .trim()
                        .to_string()
                })
                .collect()
        } else {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 6 {
                continue;
            }
            let mut values: Vec<String> =
                parts[..6].iter().map(|value| value.to_string()).collect();
            values.push(parts[6..].join(" "));
            values
        };

        if fields.len() < 7
            || fields[0].is_empty()
            || !fields[0].chars().all(|ch| {
                ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_' | '.')
            })
        {
            continue;
        }
        packages.push(SnapPackage {
            name: fields[0].clone(),
            version: fields[1].clone(),
            publisher: fields[4].clone(),
            summary: fields[6].clone(),
        });
    }
    Ok(packages)
}

fn desktop_candidates(name: &str) -> Vec<(PathBuf, DesktopInfo)> {
    let dir = Path::new("/var/lib/snapd/desktop/applications");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let prefix = format!("{name}_");
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if !file_name.starts_with(&prefix) || !file_name.ends_with(".desktop") {
            continue;
        }
        if let Some(info) = desktop::parse_file(&path) {
            if info.visible() {
                out.push((path, info));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn choose(
    candidates: &[(PathBuf, DesktopInfo)],
    package: &SnapPackage,
) -> Option<(PathBuf, DesktopInfo)> {
    let mut best: Option<(&PathBuf, &DesktopInfo, i32)> = None;
    for (path, info) in candidates {
        let score = info.score(&package.name, &package.name, &package.summary);
        match best {
            Some((_, _, best_score)) if score <= best_score => {}
            _ => best = Some((path, info, score)),
        }
    }
    best.map(|(path, info, _)| (path.clone(), info.clone()))
}
