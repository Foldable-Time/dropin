//! APT / dpkg：从已安装的二进制包和 .desktop 文件生成应用列表。

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::Command;

use crate::desktop::{self, DesktopInfo};
use crate::icons;
use crate::model::{InstalledApp, Source};

#[derive(Debug, Clone)]
struct AptPackage {
    binary: String,
    package: String,
    version: String,
    installed_size: u64,
    section: String,
    priority: String,
    essential: bool,
    summary: String,
}

impl AptPackage {
    fn protected_reason(&self) -> Option<&'static str> {
        if matches!(
            self.package.as_str(),
            "dropin" | "dropin-manager" | "dropin-helper"
        ) {
            return Some("protect.self");
        }
        if self.essential {
            return Some("protect.essential");
        }
        if self.priority == "required" || self.priority == "important" {
            return Some("protect.required");
        }
        if matches!(
            self.package.as_str(),
            "cutefish-core"
                | "cutefish-compositor"
                | "cutefish-desktop"
                | "cutefish-toolkit"
                | "cutefish-framework"
        ) {
            return Some("protect.desktop");
        }
        None
    }
}

pub fn list_apps(include_all: bool) -> Result<Vec<InstalledApp>, String> {
    let packages = match query_packages() {
        Ok(packages) => packages,
        Err(error) => {
            eprintln!("dropin-manage: {error}");
            return Ok(Vec::new());
        }
    };
    let mut by_binary: HashMap<String, AptPackage> = HashMap::new();
    let mut by_name: HashMap<String, AptPackage> = HashMap::new();
    for package in packages {
        by_name
            .entry(package.package.clone())
            .or_insert_with(|| package.clone());
        by_binary.entry(package.binary.clone()).or_insert(package);
    }

    let mut groups: HashMap<String, Vec<(PathBuf, DesktopInfo)>> = HashMap::new();
    for (path, package_key) in desktop_owners(&by_binary, &by_name) {
        if !by_binary.contains_key(&package_key)
            && !by_name.contains_key(package_key.split(':').next().unwrap_or(&package_key))
        {
            continue;
        }
        let Some(info) = desktop::parse_file(&path) else {
            continue;
        };
        if !info.visible() {
            continue;
        }
        groups.entry(package_key).or_default().push((path, info));
    }

    let mut apps = Vec::new();
    let mut covered: HashMap<String, ()> = HashMap::new();

    let mut group_keys: Vec<String> = groups.keys().cloned().collect();
    group_keys.sort();
    for key in group_keys {
        let Some(package) = by_binary
            .get(&key)
            .or_else(|| by_name.get(key.split(':').next().unwrap_or(&key)))
        else {
            continue;
        };
        let mut candidates = groups.remove(&key).unwrap_or_default();
        candidates.sort_by(|a, b| a.0.cmp(&b.0));
        let Some((path, info)) = choose_desktop(&candidates, package) else {
            continue;
        };
        let app = app_from_desktop(package, &path, &info);
        covered.insert(package.binary.clone(), ());
        covered.insert(package.package.clone(), ());
        apps.push(app);
    }

    if include_all {
        let mut all: Vec<&AptPackage> = by_binary.values().collect();
        all.sort_by(|a, b| a.package.cmp(&b.package).then(a.binary.cmp(&b.binary)));
        for package in all {
            if covered.contains_key(&package.binary) || covered.contains_key(&package.package) {
                continue;
            }
            apps.push(app_from_package(package));
        }
    }

    Ok(apps)
}

fn query_packages() -> Result<Vec<AptPackage>, String> {
    let format = "${binary:Package}\\t${Package}\\t${Version}\\t${Installed-Size}\\t${Status}\\t${Section}\\t${Priority}\\t${Essential}\\t${binary:Summary}\\n";
    let output = Command::new("dpkg-query")
        .args(["-W", "-f", format])
        .output()
        .map_err(|error| format!("could not run dpkg-query: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "dpkg-query failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut packages = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.splitn(9, '\t').collect();
        if fields.len() < 9 {
            continue;
        }
        let status = fields[4];
        if !status.ends_with(" installed") {
            continue;
        }
        let binary = fields[0].trim();
        if binary.is_empty() {
            continue;
        }
        let package = if fields[1].trim().is_empty() {
            binary.split(':').next().unwrap_or(binary).to_string()
        } else {
            fields[1].trim().to_string()
        };
        let installed_size = fields[3].trim().parse::<u64>().unwrap_or(0) * 1024;
        packages.push(AptPackage {
            binary: binary.to_string(),
            package,
            version: fields[2].trim().to_string(),
            installed_size,
            section: fields[5].trim().to_string(),
            priority: fields[6].trim().to_string(),
            essential: fields[7].trim().eq_ignore_ascii_case("yes"),
            summary: fields[8].trim().to_string(),
        });
    }
    Ok(packages)
}

fn desktop_owners(
    by_binary: &HashMap<String, AptPackage>,
    by_name: &HashMap<String, AptPackage>,
) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/var/lib/dpkg/info") else {
        return out;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(package_key) = file_name.strip_suffix(".list") else {
            continue;
        };
        if !by_binary.contains_key(package_key)
            && !by_name.contains_key(package_key.split(':').next().unwrap_or(package_key))
        {
            continue;
        }
        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            let line = line.trim();
            if !line.ends_with(".desktop") {
                continue;
            }
            if !line.starts_with("/usr/share/applications/")
                && !line.starts_with("/usr/local/share/applications/")
            {
                continue;
            }
            out.push((PathBuf::from(line), package_key.to_string()));
        }
    }
    out
}

fn choose_desktop(
    candidates: &[(PathBuf, DesktopInfo)],
    package: &AptPackage,
) -> Option<(PathBuf, DesktopInfo)> {
    let mut best: Option<(&PathBuf, &DesktopInfo, i32)> = None;
    for (path, info) in candidates {
        let score = info.score(&package.package, &package.binary, &package.summary);
        match best {
            Some((_, _, best_score)) if score <= best_score => {}
            _ => best = Some((path, info, score)),
        }
    }
    best.map(|(path, info, _)| (path.clone(), info.clone()))
}

fn app_from_desktop(package: &AptPackage, path: &PathBuf, info: &DesktopInfo) -> InstalledApp {
    let mut app = InstalledApp::new(Source::Apt, package.binary.clone());
    app.name = if info.name.is_empty() {
        package.package.clone()
    } else {
        info.name.clone()
    };
    app.version = package.version.clone();
    app.summary = if info.comment.is_empty() {
        package.summary.clone()
    } else {
        info.comment.clone()
    };
    app.size = package.installed_size;
    app.icon = info
        .icon
        .as_deref()
        .and_then(icons::resolve)
        .or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(icons::resolve)
        })
        .or_else(|| icons::resolve(&package.package));
    app.scope = "system".to_string();
    app.section = Some(package.section.clone()).filter(|value| !value.is_empty());
    app.desktop_id = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned());
    app.desktop_path = Some(path.to_string_lossy().into_owned());
    app.exec = Some(info.exec.clone());
    app.has_desktop = true;
    if let Some(reason) = package.protected_reason() {
        app.protected = true;
        app.protected_reason = Some(reason.to_string());
    }
    app.user_data = user_data(package, info);
    app
}

fn app_from_package(package: &AptPackage) -> InstalledApp {
    let mut app = InstalledApp::new(Source::Apt, package.binary.clone());
    app.name = package.package.clone();
    app.version = package.version.clone();
    app.summary = package.summary.clone();
    app.size = package.installed_size;
    app.scope = "system".to_string();
    app.section = Some(package.section.clone()).filter(|value| !value.is_empty());
    app.icon = icons::resolve(&package.package);
    if let Some(reason) = package.protected_reason() {
        app.protected = true;
        app.protected_reason = Some(reason.to_string());
    }
    app.user_data = crate::userdata::existing_candidates(&[
        &package.package,
        package.binary.split(':').next().unwrap_or(&package.binary),
    ]);
    app
}

fn user_data(package: &AptPackage, info: &DesktopInfo) -> Vec<String> {
    let mut names: Vec<String> = vec![package.package.clone()];
    if let Some(bare) = package.binary.split(':').next() {
        if bare != package.package {
            names.push(bare.to_string());
        }
    }
    if let Some(stem) = info.exec_program().as_deref().and_then(|exec| {
        std::path::Path::new(exec)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }) {
        names.push(stem);
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    crate::userdata::existing_candidates(&refs)
}
