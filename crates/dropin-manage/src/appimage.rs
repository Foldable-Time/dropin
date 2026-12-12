//! Dropin 安装到 `~/.local` 的 AppImage。

use std::path::{Path, PathBuf};

use crate::desktop;
use crate::icons;
use crate::model::{InstalledApp, Source};

pub fn list_apps() -> Vec<InstalledApp> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let dir = home.join(".local/share/applications");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut apps = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("desktop") {
            continue;
        }
        let Some(info) = desktop::parse_file(&path) else {
            continue;
        };
        if !info.dropin_installed {
            continue;
        }
        let Some(program) = info.exec_program() else {
            continue;
        };
        let binary = resolve_binary(&home, &program);
        let id = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| info.name.clone());
        let source = if info.dropin_source.as_deref() == Some("tarball") {
            Source::Tarball
        } else {
            Source::AppImage
        };

        let mut app = InstalledApp::new(source, id.clone());
        app.name = if info.name.is_empty() {
            id.clone()
        } else {
            info.name.clone()
        };
        app.version = info.version.clone().unwrap_or_default();
        app.summary = info.comment.clone();
        app.scope = "user".to_string();
        app.desktop_id = Some(id.clone());
        app.desktop_path = Some(path.to_string_lossy().into_owned());
        app.exec = Some(info.exec.clone());
        app.has_desktop = true;
        app.install_dir = info.install_dir.clone();
        app.size = if source == Source::Tarball {
            info.install_dir
                .as_deref()
                .map(|path| directory_size(Path::new(path)))
                .unwrap_or(0)
        } else {
            binary
                .as_deref()
                .and_then(|path| std::fs::metadata(path).ok())
                .map(|meta| meta.len())
                .unwrap_or(0)
        };
        app.binary_path = binary
            .as_deref()
            .map(|path| path.to_string_lossy().into_owned());
        app.icon = info
            .icon
            .as_deref()
            .and_then(icons::resolve)
            .or_else(|| icons::resolve(&id))
            .or_else(|| {
                Path::new(&program)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .and_then(icons::resolve)
            });

        let mut names = vec![id.clone()];
        if let Some(stem) = Path::new(&program)
            .file_stem()
            .and_then(|stem| stem.to_str())
        {
            names.push(stem.to_string());
        }
        if let Some(slug) = slugify(&info.name) {
            names.push(slug);
        }
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        app.user_data = crate::userdata::existing_candidates(&refs);
        apps.push(app);
    }
    apps
}

fn resolve_binary(home: &Path, program: &str) -> Option<PathBuf> {
    let program = program.trim();
    if program.is_empty() {
        return None;
    }
    let path = if program.starts_with('/') {
        PathBuf::from(program)
    } else {
        let mut found = home.join(".local/bin").join(program);
        if !found.is_file() {
            found = PathBuf::from("/usr/local/bin").join(program);
        }
        if !found.is_file() {
            found = PathBuf::from("/usr/bin").join(program);
        }
        found
    };
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let path = entry.path();
            let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                return 0;
            };
            if metadata.is_dir() {
                directory_size(&path)
            } else {
                metadata.len()
            }
        })
        .sum()
}

fn slugify(name: &str) -> Option<String> {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        None
    } else {
        Some(slug)
    }
}
