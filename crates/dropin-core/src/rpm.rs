//! RPM 元数据读取。
//!
//! RPM 的头部解析在纯 Rust 里工作量不小，而 RPM 发行版一定自带 `rpm`，
//! 所以这里直接调用系统工具。图标/desktop 提取后续用 rpm2cpio + cpio 补上。

use std::path::Path;
use std::process::Command;

use crate::model::{PackageInfo, PackageKind};
use crate::{find_tool, Error};

pub fn inspect(path: &Path) -> Result<PackageInfo, Error> {
    let rpm = find_tool("rpm").ok_or_else(|| Error::MissingTool("rpm".into()))?;

    let base = run(
        &rpm,
        &[
            "-qp",
            "--nosignature",
            "--qf",
            "%{NAME}\n%{VERSION}-%{RELEASE}\n%{ARCH}\n%{SUMMARY}\n%{SIZE}\n%{URL}\n%{PACKAGER}\n",
            path.to_string_lossy().as_ref(),
        ],
    )?;

    let mut lines = base.lines();
    let id = lines.next().unwrap_or_default().trim().to_string();
    let version = lines.next().unwrap_or_default().trim().to_string();
    let architecture = lines.next().unwrap_or_default().trim().to_string();
    let synopsis = lines.next().unwrap_or_default().trim().to_string();
    let size = lines
        .next()
        .unwrap_or_default()
        .trim()
        .parse::<u64>()
        .unwrap_or(0);
    let homepage = lines
        .next()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty());
    let maintainer = lines
        .next()
        .map(|line| line.trim().to_string())
        .unwrap_or_default();

    let description = run(
        &rpm,
        &[
            "-qp",
            "--nosignature",
            "--qf",
            "%{DESCRIPTION}",
            path.to_string_lossy().as_ref(),
        ],
    )
    .unwrap_or_default()
    .trim()
    .to_string();

    let mut info = PackageInfo::skeleton(PackageKind::Rpm, path);
    info.id = id.clone();
    info.name = id;
    info.version = version;
    info.architecture = architecture;
    info.maintainer = maintainer;
    info.synopsis = synopsis;
    info.description = description;
    info.homepage = homepage;
    info.installed_size = size;
    info.requires_root = true;

    if let Ok(list) = run(&rpm, &["-qpl", path.to_string_lossy().as_ref()]) {
        for line in list.lines() {
            let line = line.trim();
            if line.ends_with(".desktop") && line.contains("/applications/") {
                info.desktop_file = Some(line.rsplit('/').next().unwrap_or(line).to_string());
                break;
            }
        }
        info.provides_launcher = info.desktop_file.is_some();
    }

    if let Ok(output) = Command::new(&rpm)
        .args(["--checksig", path.to_string_lossy().as_ref()])
        .output()
    {
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .to_ascii_lowercase();
        let bad = !output.status.success()
            || text.contains("not ok")
            || text.contains("nokey")
            || text.contains("not found");
        if bad {
            info.warnings.push("warning.rpmSignature".to_string());
        }
    }

    Ok(info)
}

fn run(program: &Path, args: &[&str]) -> Result<String, Error> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(Error::Io)?;
    if !output.status.success() {
        return Err(Error::Corrupt(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
