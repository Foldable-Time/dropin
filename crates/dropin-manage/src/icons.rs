//! 把系统里的图标名称解析成前端能直接放进 `<img>` 的 data URL。
//!
//! WebView 的 CSP 只允许 `self` 和 `data:`，所以这里统一读文件并 base64。
//! 图标索引按进程缓存，避免每次刷新列表都遍历图标目录。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use base64::Engine as _;

#[derive(Default)]
struct IconCache {
    index: Option<HashMap<String, (PathBuf, u64)>>,
    data: HashMap<String, Option<String>>,
}

fn cache() -> &'static Mutex<IconCache> {
    static CACHE: OnceLock<Mutex<IconCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(IconCache::default()))
}

pub fn invalidate() {
    if let Ok(mut cache) = cache().lock() {
        cache.index = None;
        cache.data.clear();
    }
}

pub fn resolve(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }

    if name.starts_with('/') {
        return read_data_url(Path::new(name));
    }

    if let Ok(mut guard) = cache().lock() {
        if let Some(value) = guard.data.get(name) {
            return value.clone();
        }
        if guard.index.is_none() {
            guard.index = Some(build_index());
        }
        let path = guard
            .index
            .as_ref()
            .and_then(|index| lookup(index, name))
            .cloned();
        drop(guard);

        let value = path.as_deref().and_then(read_data_url);
        if let Ok(mut guard) = cache().lock() {
            guard.data.insert(name.to_string(), value.clone());
        }
        return value;
    }

    None
}

fn lookup<'a>(index: &'a HashMap<String, (PathBuf, u64)>, name: &str) -> Option<&'a PathBuf> {
    if let Some((path, _)) = index.get(name) {
        return Some(path);
    }
    let stem = Path::new(name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())?;
    if stem != name {
        return index.get(&stem).map(|(path, _)| path);
    }
    None
}

fn read_data_url(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 1024 * 1024 {
        return None;
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match extension.as_str() {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return None,
    };
    let bytes = std::fs::read(path).ok()?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

fn build_index() -> HashMap<String, (PathBuf, u64)> {
    let mut index: HashMap<String, (PathBuf, u64)> = HashMap::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);

    let mut roots: Vec<(PathBuf, u64)> = Vec::new();
    if let Some(home) = home {
        roots.push((home.join(".local/share/icons"), 4));
        roots.push((home.join(".icons"), 4));
        roots.push((home.join(".local/share/flatpak/exports/share/icons"), 3));
        roots.push((home.join(".local/share/pixmaps"), 4));
    }
    roots.push((PathBuf::from("/var/lib/flatpak/exports/share/icons"), 3));
    roots.push((PathBuf::from("/var/lib/snapd/desktop/icons"), 3));
    roots.push((PathBuf::from("/usr/local/share/icons"), 2));
    roots.push((PathBuf::from("/usr/share/icons"), 2));
    roots.push((PathBuf::from("/usr/local/share/pixmaps"), 1));
    roots.push((PathBuf::from("/usr/share/pixmaps"), 1));

    for (root, priority) in roots {
        walk(&root, priority, 0, &mut index);
    }
    index
}

fn walk(root: &Path, priority: u64, depth: usize, index: &mut HashMap<String, (PathBuf, u64)>) {
    if depth > 7 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let is_symlink = meta.file_type().is_symlink();
        // 图标主题里大量使用符号链接；允许链接到文件，但不递归链接目录。
        let resolved = if is_symlink {
            std::fs::metadata(&path).ok()
        } else {
            Some(meta)
        };
        let Some(meta) = resolved else {
            continue;
        };
        if meta.is_dir() {
            if !is_symlink {
                walk(&path, priority, depth + 1, index);
            }
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let in_icon_dir = path.components().any(|component| {
            matches!(
                component.as_os_str().to_str(),
                Some("apps") | Some("pixmaps")
            )
        });
        if !in_icon_dir {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let format_score = match extension.as_str() {
            "svg" => 10_000_000,
            "png" | "jpg" | "jpeg" | "webp" => 5_000_000,
            _ => continue,
        };
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let score = priority * 1_000_000_000 + format_score + dimension_score(&path);
        let better = index
            .get(stem)
            .map(|(_, existing_score)| score > *existing_score)
            .unwrap_or(true);
        if better {
            index.insert(stem.to_string(), (path, score));
        }
    }
}

fn dimension_score(path: &Path) -> u64 {
    path.components()
        .filter_map(|component| component.as_os_str().to_str())
        .filter_map(|component| {
            let (width, height) = component.split_once('x')?;
            let width = width.parse::<u64>().ok()?;
            let height = height.parse::<u64>().ok()?;
            if width == height {
                Some(width)
            } else {
                None
            }
        })
        .max()
        .unwrap_or(0)
        .saturating_mul(10_000)
}
