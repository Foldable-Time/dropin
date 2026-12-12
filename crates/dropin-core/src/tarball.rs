//! Generic tar archive (`.tar.xz`, `.tar.gz`, `.tar.zst`, `.tar.bz2`, `.tar`)
//! inspection and extraction.
//!
//! Archives are not executed. Dropin reads the tar entries, looks for a
//! `.desktop` file, an icon, and the most likely launcher executable, then
//! installs the archive into the user's home without root.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Component, Path};

use base64::Engine as _;

use crate::desktop::parse_desktop;
use crate::model::{DesktopEntry, PackageInfo, PackageKind};

const MAX_DESKTOP_BYTES: usize = 256 * 1024;
const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum TarError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a valid tar archive")]
    NotArchive,
    #[error("failed to read tar archive: {0}")]
    Corrupt(String),
    #[error("the archive does not contain a runnable application")]
    NoExecutable,
}

pub fn is_tarball_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(".tar")
        || name.ends_with(".tar.xz")
        || name.ends_with(".txz")
        || name.ends_with(".tar.gz")
        || name.ends_with(".tgz")
        || name.ends_with(".tar.zst")
        || name.ends_with(".tzst")
        || name.ends_with(".tar.bz2")
        || name.ends_with(".tbz2")
}

pub fn inspect(path: &Path) -> Result<PackageInfo, TarError> {
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "application".to_string());

    let reader = open_reader(path)?;
    let mut archive = tar::Archive::new(reader);
    let mut roots = BTreeSet::new();
    let mut desktops: Vec<(usize, String, DesktopEntry)> = Vec::new();
    let mut execs: Vec<ExecCandidate> = Vec::new();
    let mut best_icon: Option<IconCandidate> = None;
    let mut installed_size = 0u64;

    for entry in archive
        .entries()
        .map_err(|error| TarError::Corrupt(error.to_string()))?
    {
        let mut entry = entry.map_err(|error| TarError::Corrupt(error.to_string()))?;
        let raw_path = entry
            .path()
            .map_err(|error| TarError::Corrupt(error.to_string()))?
            .into_owned();
        let name = normalize(&raw_path);
        if name.is_empty() {
            continue;
        }
        if let Some(first) = name.split('/').next() {
            if !first.is_empty() && first != "." {
                roots.insert(first.to_string());
            }
        }

        let header = entry.header();
        let entry_type = header.entry_type();
        let size = header.size().unwrap_or(0);
        if entry_type.is_dir() {
            continue;
        }
        if entry_type.is_file() {
            installed_size = installed_size.saturating_add(size);
        }

        let base = name
            .rsplit('/')
            .next()
            .unwrap_or(&name)
            .to_ascii_lowercase();

        if entry_type.is_file() && base.ends_with(".desktop") && size <= MAX_DESKTOP_BYTES as u64 {
            if let Ok(bytes) = read_entry(&mut entry, MAX_DESKTOP_BYTES) {
                let text = String::from_utf8_lossy(&bytes);
                if let Some(mut parsed) = parse_desktop(&text, &stem) {
                    parsed.exec = parsed.exec.trim().to_string();
                    let depth = name.split('/').count();
                    let score = if depth <= 2 { 100 } else { 50 };
                    desktops.push((score, name.clone(), parsed));
                }
            }
            continue;
        }

        if entry_type.is_file() {
            if let Some(rank) = icon_rank(&base, &name) {
                if size <= MAX_ICON_BYTES as u64
                    && best_icon
                        .as_ref()
                        .map(|candidate| rank > candidate.rank)
                        .unwrap_or(true)
                {
                    if let Ok(bytes) = read_entry(&mut entry, MAX_ICON_BYTES) {
                        let (bytes, svg) = normalized_icon(bytes);
                        if !bytes.is_empty() {
                            best_icon = Some(IconCandidate { rank, bytes, svg });
                        }
                    }
                }
                continue;
            }
        }

        if entry_type.is_file() {
            let mode = header.mode().unwrap_or(0);
            if mode & 0o111 != 0 && is_launcher_candidate(&base, &name) {
                execs.push(ExecCandidate {
                    path: name.clone(),
                    base,
                });
            }
        }
    }

    desktops.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.len().cmp(&b.1.len())));
    let picked = desktops.into_iter().next();
    let desktop = picked.as_ref().map(|(_, _, entry)| entry.clone());
    let desktop_file = picked.as_ref().map(|(_, file, _)| file.clone());

    let id = desktop_file
        .as_deref()
        .and_then(|file| Path::new(file).file_stem())
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty())
        .map(|value| sanitize_id(&value))
        .or_else(|| {
            roots
                .iter()
                .next()
                .map(|root| sanitize_id(root))
                .filter(|value| value != "application")
        })
        .unwrap_or_else(|| sanitize_id(&stem));

    let name = desktop
        .as_ref()
        .map(|entry| entry.name.clone())
        .filter(|value| !value.is_empty())
        .or_else(|| roots.iter().next().map(|root| display_name(root)))
        .unwrap_or_else(|| display_name(&stem));

    let version = desktop
        .as_ref()
        .and_then(|entry| entry.version.clone())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| version_from_name(&stem));

    let root_hint = roots.iter().next().map(String::as_str).unwrap_or("");
    let arch = arch_from_name(&format!("{stem} {root_hint}"));
    let synopsis = desktop
        .as_ref()
        .and_then(|entry| entry.comment.clone())
        .unwrap_or_default();
    let categories = desktop
        .as_ref()
        .and_then(|entry| entry.categories.clone())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Utility;".to_string());

    let entry_exec = pick_exec(&execs, &id, &name);
    let entry_exec = entry_exec.ok_or(TarError::NoExecutable)?;

    let (icon, icon_is_svg) = match best_icon {
        Some(candidate) => {
            let mime = if candidate.svg {
                "image/svg+xml"
            } else {
                "image/png"
            };
            let encoded = base64::engine::general_purpose::STANDARD.encode(&candidate.bytes);
            (Some(format!("data:{mime};base64,{encoded}")), candidate.svg)
        }
        None => (None, false),
    };

    let archive_root = if roots.len() == 1 {
        roots.into_iter().next()
    } else {
        None
    };

    let mut info = PackageInfo::skeleton(PackageKind::Tar, path);
    info.id = id;
    info.name = name;
    info.version = version;
    info.architecture = arch;
    info.section = categories;
    info.synopsis = synopsis.clone();
    info.description = synopsis;
    info.icon = icon;
    info.icon_is_svg = icon_is_svg;
    info.desktop = desktop;
    info.desktop_file = desktop_file;
    info.archive_root = archive_root;
    info.entry_exec = Some(entry_exec);
    info.provides_launcher = true;
    info.installed_size = installed_size;
    info.requires_root = false;
    info.warnings = vec!["warning.tarballUnsigned".to_string()];
    Ok(info)
}

/// Extract an archive into `destination`.
///
/// `tar::Entry::unpack_in` rejects absolute paths and `..` components and does
/// not follow symlinks while extracting.
pub fn extract(path: &Path, destination: &Path) -> Result<(), TarError> {
    std::fs::create_dir_all(destination)?;
    let reader = open_reader(path)?;
    let mut archive = tar::Archive::new(reader);
    for entry in archive
        .entries()
        .map_err(|error| TarError::Corrupt(error.to_string()))?
    {
        let mut entry = entry.map_err(|error| TarError::Corrupt(error.to_string()))?;
        let entry_path = entry
            .path()
            .map_err(|error| TarError::Corrupt(error.to_string()))?
            .into_owned();
        if entry_path.is_absolute()
            || entry_path
                .components()
                .any(|component| matches!(component, Component::ParentDir))
        {
            return Err(TarError::Corrupt(format!(
                "unsafe path in archive: {}",
                entry_path.display()
            )));
        }
        if !entry
            .unpack_in(destination)
            .map_err(|error| TarError::Corrupt(error.to_string()))?
        {
            return Err(TarError::Corrupt(format!(
                "refusing to write outside the install directory: {}",
                entry_path.display()
            )));
        }
    }
    Ok(())
}

fn open_reader(path: &Path) -> Result<Box<dyn Read>, TarError> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let file = File::open(path)?;
    if name.ends_with(".tar.xz") || name.ends_with(".txz") {
        Ok(Box::new(liblzma::read::XzDecoder::new(BufReader::new(
            file,
        ))))
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Ok(Box::new(flate2::read::GzDecoder::new(BufReader::new(file))))
    } else if name.ends_with(".tar.zst") || name.ends_with(".tzst") {
        Ok(Box::new(
            zstd::stream::read::Decoder::new(BufReader::new(file))
                .map_err(|error| TarError::Corrupt(error.to_string()))?,
        ))
    } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        Ok(Box::new(bzip2::read::BzDecoder::new(BufReader::new(file))))
    } else if name.ends_with(".tar") {
        Ok(Box::new(BufReader::new(file)))
    } else {
        Err(TarError::NotArchive)
    }
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string()
}

fn read_entry(entry: &mut tar::Entry<'_, Box<dyn Read>>, limit: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    entry.take(limit as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn normalized_icon(bytes: Vec<u8>) -> (Vec<u8>, bool) {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let svg = text.contains("<svg") || (text.starts_with("<?xml") && text.contains("<svg"));
    (bytes, svg)
}

fn icon_rank(base: &str, path: &str) -> Option<u32> {
    if base.ends_with(".ico") {
        return None;
    }
    let in_icons = path.to_ascii_lowercase().contains("/icons/")
        || path.to_ascii_lowercase().contains("icons/")
        || base == ".diricon"
        || base.starts_with("icon");
    if !in_icons {
        return None;
    }
    if base.ends_with(".svg") {
        if base == "symbolic.svg" {
            return None;
        }
        return Some(500);
    }
    if !base.ends_with(".png") {
        return None;
    }
    let digits: String = base.chars().filter(|ch| ch.is_ascii_digit()).collect();
    let size = digits.parse::<u32>().unwrap_or(64);
    Some(1000 + size.min(1024))
}

fn is_launcher_candidate(base: &str, path: &str) -> bool {
    if base.ends_with(".so")
        || base.ends_with(".sig")
        || base.ends_with(".desktop")
        || base.ends_with(".sh")
        || base.contains("helper")
    {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    if lower.contains("/lib/")
        || lower.contains("/fonts/")
        || lower.contains("/icons/")
        || lower.contains("/gmp-clearkey/")
        || lower.contains("/app/")
    {
        return false;
    }
    !matches!(
        base,
        "crashhelper" | "glxtest" | "vaapitest" | "updater" | "set_launcher_icon"
    )
}

fn pick_exec(execs: &[ExecCandidate], id: &str, name: &str) -> Option<String> {
    let id = id.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    execs
        .iter()
        .max_by_key(|candidate| {
            let base = candidate.base.to_ascii_lowercase();
            let mut score = 0i32;
            if base == id {
                score += 200;
            }
            if base == name {
                score += 150;
            }
            if base.contains(&id) || base.contains(&name) {
                score += 40;
            }
            if candidate.path.split('/').count() <= 2 {
                score += 30;
            }
            if candidate.path.to_ascii_lowercase().contains("/bin/") {
                score += 15;
            }
            if base == "zotero-bin" {
                score -= 60;
            }
            if base.ends_with("-bin") {
                score -= 20;
            }
            score
        })
        .map(|candidate| candidate.path.clone())
}

fn version_from_name(stem: &str) -> String {
    for token in stem.split(|ch: char| !(ch.is_ascii_digit() || ch == '.')) {
        let token = token.trim_matches('.');
        if token.matches('.').count() >= 1 && token.chars().any(|ch| ch.is_ascii_digit()) {
            return token.to_string();
        }
    }
    String::new()
}

fn arch_from_name(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.contains("x86_64") || lower.contains("amd64") || lower.contains("x64") {
        "x86_64".to_string()
    } else if lower.contains("aarch64") || lower.contains("arm64") {
        "aarch64".to_string()
    } else if lower.contains("i386") || lower.contains("i686") {
        "i386".to_string()
    } else if lower.contains("armv7") || lower.contains("armhf") {
        "armv7l".to_string()
    } else {
        "unknown".to_string()
    }
}

fn display_name(value: &str) -> String {
    let value = value.trim();
    let value = value
        .trim_end_matches(".tar.xz")
        .trim_end_matches(".tar.gz")
        .trim_end_matches(".tar.zst")
        .trim_end_matches(".tar.bz2")
        .trim_end_matches(".txz")
        .trim_end_matches(".tgz")
        .trim_end_matches(".tzst")
        .trim_end_matches(".tbz2")
        .trim_end_matches(".tar");
    let mut name = value.to_string();
    for suffix in [
        "_linux-x86_64",
        "_linux-x86",
        "_linux-amd64",
        "_linux-aarch64",
        "_linux-arm64",
        "_x86_64",
        "-x86_64",
        "-amd64",
        "-aarch64",
        "-arm64",
    ] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.to_string();
            break;
        }
    }
    if let Some((first, rest)) = name.split_once('-') {
        if rest.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
            name = first.to_string();
        }
    }
    name.replace(['_', '-'], " ").trim().to_string()
}

fn sanitize_id(stem: &str) -> String {
    let id: String = stem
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
    let id = id.trim_matches(['-', '.', '_']).to_string();
    if id.is_empty() || id == "." || id == ".." {
        "application".to_string()
    } else {
        id
    }
}

struct ExecCandidate {
    path: String,
    base: String,
}

struct IconCandidate {
    rank: u32,
    bytes: Vec<u8>,
    svg: bool,
}
