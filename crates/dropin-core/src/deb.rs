//! 本地 .deb 的解析与预览数据提取。
//!
//! 提取过程完全在用户态完成，不接触 apt/dpkg，也不需要 root：
//! `ar` -> `control.tar.*`（control、维护脚本）+ `data.tar.*`（图标、desktop 文件）。

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Duration, Instant};

use base64::Engine as _;
use tar::Archive;

use crate::ar::{self, ArEntry};
use crate::control::{split_description, split_relations, Control};
use crate::desktop::parse_desktop;
use crate::model::{DesktopEntry, PackageInfo, PackageKind};

const MAX_CONTROL_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ICON_BYTES: u64 = 1024 * 1024;
const MAX_DESKTOP_BYTES: u64 = 256 * 1024;
const MAX_METAINFO_BYTES: u64 = 1024 * 1024;
const SCAN_BUDGET: Duration = Duration::from_millis(2000);
const MAX_SCAN_ENTRIES: usize = 200_000;

#[derive(Debug, thiserror::Error)]
pub enum DebError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a valid Debian package")]
    NotADeb,
    #[error("unsupported compression: {0}")]
    UnsupportedCompression(String),
    #[error("corrupt package metadata: {0}")]
    Corrupt(String),
}

pub fn inspect<P: AsRef<Path>>(path: P) -> Result<PackageInfo, DebError> {
    let path = path.as_ref();
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(DebError::NotADeb);
    }

    let mut file = File::open(path)?;
    let entries = ar::read_entries(&mut file)?;

    if !entries.iter().any(|e| e.name == "debian-binary") {
        return Err(DebError::NotADeb);
    }
    let control_entry = entries
        .iter()
        .find(|e| e.name.starts_with("control.tar"))
        .ok_or(DebError::NotADeb)?;

    let (control, scripts) = read_control_tar(path, control_entry)?;

    let package = control.get_owned("Package");
    let version = control.get_owned("Version");
    if package.is_empty() || version.is_empty() {
        return Err(DebError::Corrupt("missing Package or Version field".into()));
    }

    let (synopsis, description) = split_description(&control.get_owned("Description"));

    let mut depends = split_relations(control.get("Pre-Depends").unwrap_or(""));
    depends.extend(split_relations(control.get("Depends").unwrap_or("")));

    let installed_size = control
        .get("Installed-Size")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|kib| kib * 1024)
        .unwrap_or(0);

    let scan = match entries.iter().find(|e| e.name.starts_with("data.tar")) {
        Some(data_entry) => scan_data(path, data_entry, &package)?,
        None => DataScan::default(),
    };

    let (icon, icon_is_svg) = match scan.icon {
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

    let desktop = scan.desktop.map(|(_, desktop)| desktop);
    let desktop_file = scan.desktop_file;
    let provides_launcher = desktop.is_some();
    let name = desktop
        .as_ref()
        .map(|entry| entry.name.clone())
        .unwrap_or_else(|| package.clone());
    let synopsis = scan.summary.unwrap_or(synopsis);

    let mut info = PackageInfo {
        kind: PackageKind::Deb,
        path: path.to_string_lossy().into_owned(),
        id: package,
        name,
        version,
        architecture: empty_default(control.get_owned("Architecture"), "unknown"),
        maintainer: control.get_owned("Maintainer"),
        section: control.get_owned("Section"),
        homepage: non_empty(control.get_owned("Homepage")),
        synopsis,
        description,
        depends,
        installed_size,
        file_size: meta.len(),
        icon,
        icon_is_svg,
        desktop,
        desktop_file,
        archive_root: None,
        entry_exec: None,
        scripts,
        provides_launcher,
        requires_root: true,
        warnings: Vec::new(),
    };

    if let Some(tool) = crate::find_tool("debsig-verify") {
        if let Ok(output) = std::process::Command::new(tool).arg(path).output() {
            if !output.status.success() {
                info.warnings.push("warning.debSignature".to_string());
            }
        }
    }

    Ok(info)
}

fn empty_default(value: String, default: &str) -> String {
    if value.is_empty() {
        default.to_string()
    } else {
        value
    }
}

fn non_empty(value: String) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn read_control_tar(path: &Path, entry: &ArEntry) -> Result<(Control, Vec<String>), DebError> {
    let reader = decompressor(&entry.name, entry_reader(path, entry)?)?;
    let mut archive = Archive::new(reader);

    let mut control_text = None;
    let mut scripts = Vec::new();

    for item in archive.entries()? {
        let mut item = item?;
        let Ok(item_path) = item.path() else { continue };
        let name = normalize_path(&item_path.to_string_lossy());

        match name.as_str() {
            "control" => {
                if item.size() > MAX_CONTROL_BYTES {
                    return Err(DebError::Corrupt("control file is too large".into()));
                }
                let mut text = String::new();
                item.read_to_string(&mut text)?;
                control_text = Some(text);
            }
            "postinst" | "preinst" | "prerm" | "postrm" | "triggers" | "conffiles" | "config"
            | "templates" => scripts.push(name),
            _ => {}
        }
    }

    let text = control_text
        .ok_or_else(|| DebError::Corrupt("control.tar does not contain control".into()))?;
    Ok((Control::parse(&text), scripts))
}

#[derive(Default)]
struct DataScan {
    icon: Option<IconCandidate>,
    desktop: Option<(i32, DesktopEntry)>,
    desktop_file: Option<String>,
    summary: Option<String>,
}

struct IconCandidate {
    rank: u32,
    svg: bool,
    bytes: Vec<u8>,
}

impl IconCandidate {
    fn score(&self) -> (u32, bool) {
        (self.rank, !self.svg)
    }
}

fn scan_data(path: &Path, entry: &ArEntry, package: &str) -> Result<DataScan, DebError> {
    let reader = decompressor(&entry.name, entry_reader(path, entry)?)?;
    let mut archive = Archive::new(reader);
    let deadline = Instant::now() + SCAN_BUDGET;

    let mut scan = DataScan::default();
    let mut seen = 0usize;

    for item in archive.entries()? {
        let Ok(mut item) = item else { continue };
        seen += 1;
        if seen > MAX_SCAN_ENTRIES || Instant::now() > deadline {
            break;
        }

        let Ok(item_path) = item.path() else { continue };
        let name = normalize_path(&item_path.to_string_lossy());
        if name.is_empty() || item.header().entry_type().is_dir() {
            continue;
        }

        // 图标：hicolor 主题和 pixmaps。
        if let Some(rank) = icon_rank(&name) {
            if item.size() <= MAX_ICON_BYTES {
                let svg = name.ends_with(".svg");
                let candidate = IconCandidate {
                    rank,
                    svg,
                    bytes: Vec::new(),
                };
                let better = scan
                    .icon
                    .as_ref()
                    .map(|current| candidate.score() > current.score())
                    .unwrap_or(true);
                if better {
                    let mut bytes = Vec::new();
                    item.read_to_end(&mut bytes)?;
                    scan.icon = Some(IconCandidate { rank, svg, bytes });
                }
            }
            continue;
        }

        if name.starts_with("usr/share/applications/") && name.ends_with(".desktop") {
            if item.size() <= MAX_DESKTOP_BYTES {
                let mut text = String::new();
                item.read_to_string(&mut text)?;
                if let Some(desktop) = parse_desktop(&text, package) {
                    let score = desktop_score(&name, package);
                    let better = scan
                        .desktop
                        .as_ref()
                        .map(|(current, _)| score > *current)
                        .unwrap_or(true);
                    if better {
                        scan.desktop = Some((score, desktop));
                        scan.desktop_file =
                            Some(name.rsplit('/').next().unwrap_or(&name).to_string());
                    }
                }
            }
            continue;
        }

        // AppStream 元数据里的摘要，比 control 更“像商店”。
        if (name.starts_with("usr/share/metainfo/") || name.starts_with("usr/share/appdata/"))
            && (name.ends_with(".metainfo.xml") || name.ends_with(".appdata.xml"))
            && item.size() <= MAX_METAINFO_BYTES
            && scan.summary.is_none()
        {
            let mut text = String::new();
            item.read_to_string(&mut text)?;
            scan.summary = extract_tag(&text, "summary");
        }
    }

    Ok(DataScan {
        icon: scan.icon,
        desktop: scan.desktop,
        desktop_file: scan.desktop_file,
        summary: scan.summary,
    })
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
        return Some(48);
    }

    None
}

fn desktop_score(path: &str, package: &str) -> i32 {
    let file = path.rsplit('/').next().unwrap_or("");
    if file == format!("{package}.desktop") {
        100
    } else if file.starts_with(package) {
        80
    } else if file.contains(package) {
        60
    } else {
        10
    }
}

fn extract_tag(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    let value = unescape_xml(text[start..end].trim());
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn unescape_xml(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn normalize_path(path: &str) -> String {
    path.trim_start_matches("./").replace('\\', "/")
}

fn entry_reader(path: &Path, entry: &ArEntry) -> Result<Box<dyn Read>, DebError> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(entry.offset))?;
    Ok(Box::new(file.take(entry.size)))
}

fn decompressor(name: &str, reader: Box<dyn Read>) -> Result<Box<dyn Read>, DebError> {
    if name.ends_with(".tar.gz") {
        Ok(Box::new(flate2::read::GzDecoder::new(reader)))
    } else if name.ends_with(".tar.xz") {
        Ok(Box::new(liblzma::read::XzDecoder::new(reader)))
    } else if name.ends_with(".tar.zst") {
        let decoder = zstd::stream::read::Decoder::new(reader)
            .map_err(|e| DebError::Corrupt(format!("zstd: {e}")))?;
        Ok(Box::new(decoder))
    } else if name.ends_with(".tar") {
        Ok(reader)
    } else {
        Err(DebError::UnsupportedCompression(name.to_string()))
    }
}
