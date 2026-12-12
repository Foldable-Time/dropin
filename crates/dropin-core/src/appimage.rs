//! AppImage（type 2）的解析。
//!
//! AppImage = ELF runtime + 追加的 SquashFS。这里不执行 AppImage，
//! 而是用纯 Rust 的 backhand 直接读镜像里的 .desktop / 图标，避免运行不可信代码。

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use backhand::{FilesystemReader, InnerNode, SquashfsFileReader};
use base64::Engine as _;

use crate::desktop::parse_desktop;
use crate::model::{DesktopEntry, PackageInfo, PackageKind};

const MAX_DESKTOP_BYTES: usize = 256 * 1024;
const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum AppImageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a valid AppImage")]
    NotAppImage,
    #[error("failed to parse AppImage: {0}")]
    Corrupt(String),
}

pub fn inspect(path: &Path) -> Result<PackageInfo, AppImageError> {
    let offset = find_squashfs_offset(path)?;
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let fs = FilesystemReader::from_reader_with_offset(reader, offset)
        .map_err(|error| AppImageError::Corrupt(error.to_string()))?;

    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "application".to_string());

    let mut desktops: Vec<(i32, String, DesktopEntry)> = Vec::new();
    let mut dir_icon: Option<PathBuf> = None;
    let mut dir_icon_bytes: Option<Vec<u8>> = None;
    let mut icons: Vec<IconCandidate> = Vec::new();

    for node in fs.files() {
        let name = normalize(&node.fullpath.to_string_lossy());
        match &node.inner {
            InnerNode::Symlink(link) => {
                if name == ".DirIcon" {
                    dir_icon = Some(link.link.clone());
                }
            }
            InnerNode::File(file) => {
                if name == ".DirIcon" && file.file_len() <= MAX_ICON_BYTES {
                    if let Ok(bytes) = read_node(&fs, file, MAX_ICON_BYTES) {
                        dir_icon_bytes = Some(bytes);
                    }
                } else if !name.contains('/') && name.ends_with(".desktop") {
                    if let Ok(bytes) = read_node(&fs, file, MAX_DESKTOP_BYTES) {
                        let text = String::from_utf8_lossy(&bytes);
                        if let Some(entry) = parse_desktop(&text, &stem) {
                            let score = if name.trim_end_matches(".desktop") == stem {
                                100
                            } else {
                                50
                            };
                            desktops.push((score, name.clone(), entry));
                        }
                    }
                } else if let Some(rank) = icon_rank(&name) {
                    icons.push(IconCandidate {
                        rank,
                        svg: name.ends_with(".svg"),
                        path: node.fullpath.clone(),
                        file: file.clone(),
                    });
                }
            }
            _ => {}
        }
    }

    // .DirIcon 有时是符号链接，指向镜像内的图标文件。
    if dir_icon_bytes.is_none() {
        if let Some(target) = dir_icon.as_ref() {
            let wanted = normalize(&target.to_string_lossy());
            for node in fs.files() {
                if normalize(&node.fullpath.to_string_lossy()) == wanted {
                    if let InnerNode::File(file) = &node.inner {
                        if file.file_len() <= MAX_ICON_BYTES {
                            dir_icon_bytes = read_node(&fs, file, MAX_ICON_BYTES).ok();
                        }
                    }
                    break;
                }
            }
        }
    }

    desktops.sort_by_key(|(score, _, _)| *score);
    let picked = desktops.pop();
    let desktop = picked.as_ref().map(|(_, _, entry)| entry.clone());
    let desktop_file = picked.map(|(_, file, _)| file);

    let icon_candidate = icons.iter().max_by_key(|candidate| {
        let wanted = desktop
            .as_ref()
            .and_then(|entry| entry.icon.as_deref())
            .map(|icon| {
                let base = candidate
                    .path
                    .file_stem()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                base == icon
            })
            .unwrap_or(false);
        (wanted, candidate.rank, !candidate.svg)
    });

    let icon_bytes = dir_icon_bytes.or_else(|| {
        icon_candidate.and_then(|candidate| read_node(&fs, &candidate.file, MAX_ICON_BYTES).ok())
    });

    let (icon, icon_is_svg) = match icon_bytes {
        Some(bytes) => {
            let svg = looks_svg(&bytes);
            let mime = if svg { "image/svg+xml" } else { "image/png" };
            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            (Some(format!("data:{mime};base64,{encoded}")), svg)
        }
        None => (None, false),
    };

    let id = desktop_file
        .as_deref()
        .map(|file| file.trim_end_matches(".desktop"))
        .map(sanitize_id)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| sanitize_id(&stem));
    let name = desktop
        .as_ref()
        .map(|entry| entry.name.clone())
        .unwrap_or_else(|| stem.clone());
    let version = desktop
        .as_ref()
        .and_then(|entry| entry.version.clone())
        .unwrap_or_default();
    let synopsis = desktop
        .as_ref()
        .and_then(|entry| entry.comment.clone())
        .unwrap_or_default();
    let categories = desktop
        .as_ref()
        .and_then(|entry| entry.categories.clone())
        .unwrap_or_else(|| "Utility;".to_string());

    let mut info = PackageInfo::skeleton(PackageKind::AppImage, path);
    info.id = id;
    info.name = name;
    info.version = version;
    info.architecture = elf_arch(path);
    info.section = categories;
    info.synopsis = synopsis.clone();
    info.description = synopsis;
    info.icon = icon;
    info.icon_is_svg = icon_is_svg;
    info.desktop = desktop;
    info.desktop_file = desktop_file;
    info.provides_launcher = true;
    info.installed_size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    info.requires_root = false;
    info.warnings = vec!["warning.appimageUnsigned".to_string()];
    Ok(info)
}

struct IconCandidate {
    rank: u32,
    svg: bool,
    path: PathBuf,
    file: SquashfsFileReader,
}

fn normalize(path: &str) -> String {
    path.trim_start_matches('/').to_string()
}

fn read_node(
    fs: &FilesystemReader<'_>,
    file: &SquashfsFileReader,
    limit: usize,
) -> std::io::Result<Vec<u8>> {
    let reader = fs.file(file).reader();
    let mut bytes = Vec::new();
    reader.take(limit as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn looks_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    text.contains("<svg") || (text.starts_with("<?xml") && text.contains("<svg"))
}

fn icon_rank(path: &str) -> Option<u32> {
    if let Some(rest) = path.strip_prefix("usr/share/icons/hicolor/") {
        let mut parts = rest.split('/');
        let size = parts.next()?;
        let category = parts.next()?;
        let file = parts.next()?;
        if category != "apps" && category != "applications" {
            return None;
        }
        if !(file.ends_with(".png") || file.ends_with(".svg")) {
            return None;
        }
        return Some(if size == "scalable" {
            100_000
        } else {
            size.split('x').next()?.parse::<u32>().ok()?
        });
    }
    if path.starts_with("usr/share/pixmaps/") && (path.ends_with(".png") || path.ends_with(".svg"))
    {
        return Some(64);
    }
    if !path.contains('/') && (path.ends_with(".png") || path.ends_with(".svg")) {
        return Some(256);
    }
    None
}

fn find_squashfs_offset(path: &Path) -> Result<u64, AppImageError> {
    let mut file = File::open(path)?;
    let mut chunk = vec![0u8; 4 * 1024 * 1024];
    let mut carry: Vec<u8> = Vec::new();
    let mut consumed = 0u64;

    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }

        let mut data = Vec::with_capacity(carry.len() + read);
        data.extend_from_slice(&carry);
        data.extend_from_slice(&chunk[..read]);

        let base = consumed - carry.len() as u64;
        let mut from = 0usize;
        while let Some(found) = memchr::memmem::find(&data[from..], b"hsqs") {
            let position = from + found;
            if position + 96 <= data.len() {
                let mut block = [0u8; 96];
                block.copy_from_slice(&data[position..position + 96]);
                if valid_superblock(&block) {
                    return Ok(base + position as u64);
                }
            }
            from = position + 1;
        }

        let keep = data.len().min(95);
        carry = data[data.len() - keep..].to_vec();
        consumed += read as u64;
    }

    Err(AppImageError::Corrupt(
        "no SquashFS data found (not a type 2 AppImage?)".into(),
    ))
}

fn valid_superblock(buffer: &[u8; 96]) -> bool {
    let block_size = u32::from_le_bytes([buffer[12], buffer[13], buffer[14], buffer[15]]);
    let major = u16::from_le_bytes([buffer[28], buffer[29]]);
    let minor = u16::from_le_bytes([buffer[30], buffer[31]]);
    block_size.is_power_of_two()
        && (4096..=1_048_576).contains(&block_size)
        && major == 4
        && minor == 0
}

fn elf_arch(path: &Path) -> String {
    let Ok(mut file) = File::open(path) else {
        return "unknown".to_string();
    };
    let mut header = [0u8; 20];
    if file.read_exact(&mut header).is_err() || &header[0..4] != b"\x7fELF" {
        return "unknown".to_string();
    }
    let machine = u16::from_le_bytes([header[18], header[19]]);
    match machine {
        0x03 => "i386",
        0x28 => "armv7l",
        0x3e => "x86_64",
        0xb7 => "aarch64",
        0xf3 => "riscv64",
        _ => "unknown",
    }
    .to_string()
}

/// 生成一个适合做文件名 / launcher ID 的标识。
fn sanitize_id(stem: &str) -> String {
    let mut base = stem;
    for suffix in ["-x86_64", "-aarch64", "-i386", "-armhf", "-arm64", "-x64"] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            base = stripped;
            break;
        }
    }
    let id: String = base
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
    let id = id.trim_matches('-').to_string();
    if id.is_empty() {
        "application".to_string()
    } else {
        id
    }
}
