//! Arch Linux 软件包（.pkg.tar.*）的元数据读取。
//!
//! 同样依赖系统自带的 `pacman -Qip`。

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use crate::model::{PackageInfo, PackageKind};
use crate::{find_tool, Error};

pub fn inspect(path: &Path) -> Result<PackageInfo, Error> {
    let pacman = find_tool("pacman").ok_or_else(|| Error::MissingTool("pacman".into()))?;

    let output = Command::new(&pacman)
        .args(["-Qip", path.to_string_lossy().as_ref()])
        .output()
        .map_err(Error::Io)?;
    if !output.status.success() {
        return Err(Error::Corrupt(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once(':') {
            fields.insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    let id = fields.get("Name").cloned().unwrap_or_default();
    let mut info = PackageInfo::skeleton(PackageKind::Arch, path);
    info.id = id.clone();
    info.name = id;
    info.version = fields.get("Version").cloned().unwrap_or_default();
    info.architecture = fields.get("Architecture").cloned().unwrap_or_default();
    info.maintainer = fields.get("Packager").cloned().unwrap_or_default();
    info.synopsis = fields.get("Description").cloned().unwrap_or_default();
    info.description = info.synopsis.clone();
    info.homepage = fields
        .get("URL")
        .cloned()
        .filter(|value| !value.is_empty() && value != "None");
    info.installed_size = fields
        .get("Installed Size")
        .map(|value| parse_size(value))
        .unwrap_or(0);
    info.depends = fields
        .get("Depends On")
        .map(|value| {
            value
                .split_whitespace()
                .filter(|dep| *dep != "None")
                .map(|dep| dep.to_string())
                .collect()
        })
        .unwrap_or_default();
    info.requires_root = true;

    if let Ok(output) = Command::new(&pacman)
        .args(["-Qlp", path.to_string_lossy().as_ref()])
        .output()
    {
        if output.status.success() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let line = line.trim();
                if line.ends_with(".desktop") && line.contains("/applications/") {
                    info.desktop_file = Some(line.rsplit('/').next().unwrap_or(line).to_string());
                    break;
                }
            }
            info.provides_launcher = info.desktop_file.is_some();
        }
    }

    Ok(info)
}

/// 把 "12.34 MiB" 这类字符串转成字节数。
fn parse_size(value: &str) -> u64 {
    let mut parts = value.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<f64>().ok())
        .unwrap_or(0.0);
    let factor = match parts.next().unwrap_or("B") {
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (number * factor) as u64
}
