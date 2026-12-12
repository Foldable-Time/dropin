//! System cleanup discovery: unused APT dependencies and package cache.

use std::collections::HashMap;
use std::process::Command;

use dropin_core::{parse_simulate, SimAction};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CleanupPackage {
    pub name: String,
    pub version: String,
    pub size: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CleanupPreview {
    pub apt_autoremove: Vec<CleanupPackage>,
    pub apt_cache_bytes: u64,
    /// Reserved for a future precise Flatpak runtime preview. The cleanup action
    /// delegates the decision to `flatpak uninstall --unused`.
    pub flatpak_unused: Vec<String>,
    pub apt_available: bool,
    pub flatpak_available: bool,
}

pub fn preview() -> CleanupPreview {
    let mut preview = CleanupPreview::default();
    preview.apt_available = std::path::Path::new("/usr/bin/apt-get").is_file();
    preview.flatpak_available = Command::new("flatpak")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if preview.apt_available {
        preview.apt_autoremove = apt_autoremove();
        preview.apt_cache_bytes = apt_cache_bytes();
    }
    preview
}

fn apt_autoremove() -> Vec<CleanupPackage> {
    let output = Command::new("apt-get")
        .args([
            "autoremove",
            "-s",
            "-y",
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
    let names: Vec<String> = plan
        .items
        .into_iter()
        .filter(|item| item.action == SimAction::Remove)
        .map(|item| item.name)
        .collect();
    if names.is_empty() {
        return Vec::new();
    }

    let sizes = installed_sizes();
    names
        .into_iter()
        .map(|name| {
            let bare = name.split(':').next().unwrap_or(&name);
            let (version, size) = sizes
                .get(&name)
                .or_else(|| sizes.get(bare))
                .cloned()
                .unwrap_or_default();
            CleanupPackage {
                name,
                version,
                size,
            }
        })
        .collect()
}

fn installed_sizes() -> HashMap<String, (String, u64)> {
    let output = Command::new("dpkg-query")
        .args([
            "-W",
            "-f=${binary:Package}\t${Version}\t${Installed-Size}\n",
        ])
        .env("LC_ALL", "C")
        .output();
    let Ok(output) = output else {
        return HashMap::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut map = HashMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.splitn(3, '\t').collect();
        if fields.len() < 3 {
            continue;
        }
        let name = fields[0].trim();
        if name.is_empty() {
            continue;
        }
        let size = fields[2].trim().parse::<u64>().unwrap_or(0) * 1024;
        map.insert(name.to_string(), (fields[1].trim().to_string(), size));
    }
    map
}

fn apt_cache_bytes() -> u64 {
    let dir = std::path::Path::new("/var/cache/apt/archives");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}
