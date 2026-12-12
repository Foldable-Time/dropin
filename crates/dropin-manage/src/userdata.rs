//! 用户目录下的配置 / 缓存候选，以及 purge 时的安全删除。
//!
//! 只删除 `$HOME` 下、由固定基础目录 + 单个应用名组成的路径；
//! 不跟随符号链接，也不会删除 `~/.config` 这类基础目录本身。

use std::path::{Path, PathBuf};

use crate::model::UserDataResult;

const BASES: [&str; 6] = [
    ".config",
    ".local/share",
    ".local/state",
    ".cache",
    ".var/app",
    "snap",
];

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn existing_candidates(names: &[&str]) -> Vec<String> {
    let Some(home) = home() else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();

    for name in names {
        for variant in name_variants(name) {
            for base in BASES {
                let path = home.join(base).join(&variant);
                if path.exists()
                    && valid_candidate(&home, &path)
                    && !out.contains(&path_string(&path))
                {
                    out.push(path_string(&path));
                }
            }
        }
    }
    out
}

pub fn existing_flatpak_data(app_id: &str) -> Vec<String> {
    let Some(home) = home() else {
        return Vec::new();
    };
    if !valid_name(app_id) {
        return Vec::new();
    }
    let path = home.join(".var/app").join(app_id);
    if path.exists() && valid_candidate(&home, &path) {
        vec![path_string(&path)]
    } else {
        Vec::new()
    }
}

pub fn delete(paths: &[String], log: &mut dyn FnMut(String)) -> UserDataResult {
    let Some(home) = home() else {
        return UserDataResult::default();
    };
    let mut result = UserDataResult::default();

    for path in paths {
        let path = Path::new(path);
        if !valid_candidate(&home, path) {
            result.errors.push(format!(
                "refusing to remove unsafe path: {}",
                path.display()
            ));
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        let outcome = if meta.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        };
        match outcome {
            Ok(()) => {
                log(format!("Removed user data: {}", path.display()));
                result.removed.push(path_string(path));
            }
            Err(error) => {
                log(format!(
                    "Could not remove user data {}: {error}",
                    path.display()
                ));
                result.errors.push(format!("{}: {error}", path.display()));
            }
        }
    }
    result
}

/// Flatpak 的系统安装卸载后，当前用户的数据目录由前端进程清理。
pub fn flatpak_data_path(app_id: &str) -> Option<String> {
    let home = home()?;
    if !valid_name(app_id) {
        return None;
    }
    Some(path_string(&home.join(".var/app").join(app_id)))
}

fn name_variants(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut value = name.trim().to_string();
    if let Some(stripped) = value.strip_suffix(".AppImage") {
        value = stripped.to_string();
    }
    if let Some(stripped) = value.strip_suffix(".appimage") {
        value = stripped.to_string();
    }
    if valid_name(&value) {
        out.push(value.clone());
        let lower = value.to_ascii_lowercase();
        if lower != value && valid_name(&lower) {
            out.push(lower);
        }
    }
    out
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | '+'))
}

fn valid_candidate(home: &Path, path: &Path) -> bool {
    if !path.is_absolute() || path == home {
        return false;
    }
    if !path.starts_with(home) {
        return false;
    }
    if path
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return false;
    }
    let Ok(relative) = path.strip_prefix(home) else {
        return false;
    };
    let first = relative
        .components()
        .next()
        .and_then(|component| component.as_os_str().to_str())
        .unwrap_or("");
    if !matches!(first, ".config" | ".local" | ".cache" | ".var" | "snap") {
        return false;
    }
    // 至少是 $HOME/<base>/<name>，不能是 $HOME/.config 本身。
    path.components().count() >= home.components().count() + 2
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
