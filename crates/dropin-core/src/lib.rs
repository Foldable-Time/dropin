//! Dropin 的核心库：不依赖 UI、不需要 root。
//!
//! 它负责识别本地软件包的格式，并提取界面需要的元数据：
//!   * deb：ar + tar，纯 Rust 解析
//!   * AppImage：ELF + SquashFS，纯 Rust 解析
//!   * rpm / Arch：借助系统自带的工具（rpm、pacman）读取元数据

pub mod appimage;
pub mod ar;
pub mod arch;
pub mod control;
pub mod deb;
pub mod desktop;
pub mod model;
pub mod plan;
pub mod rpm;
pub mod tarball;
pub mod version;

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub use model::{DesktopEntry, PackageInfo, PackageKind};
pub use plan::{parse_simulate, SimAction, SimItem, SimPlan};
pub use tarball::extract as extract_tarball;
pub use version::compare_versions;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Deb(#[from] deb::DebError),
    #[error(transparent)]
    AppImage(#[from] appimage::AppImageError),
    #[error(transparent)]
    Tar(#[from] tarball::TarError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("unsupported file format: {0}")]
    Unsupported(String),
    #[error("missing tool: {0}")]
    MissingTool(String),
    #[error("parse error: {0}")]
    Corrupt(String),
}

/// 根据文件头（优先）和扩展名识别格式。
pub fn detect(path: &Path) -> Result<PackageKind, Error> {
    let mut file = File::open(path)?;
    let mut head = [0u8; 32];
    let read = file.read(&mut head)?;
    let head = &head[..read];
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if head.starts_with(b"!<arch>\n") {
        return Ok(PackageKind::Deb);
    }
    if head.starts_with(&[0xed, 0xab, 0xee, 0xdb]) {
        return Ok(PackageKind::Rpm);
    }
    if head.starts_with(b"\x7fELF")
        && read >= 11
        && (&head[8..11] == b"AI\x01" || &head[8..11] == b"AI\x02")
    {
        return Ok(PackageKind::AppImage);
    }

    if name.ends_with(".deb") {
        return Ok(PackageKind::Deb);
    }
    if name.ends_with(".rpm") {
        return Ok(PackageKind::Rpm);
    }
    if name.ends_with(".appimage") {
        return Ok(PackageKind::AppImage);
    }
    if name.ends_with(".pkg.tar.zst")
        || name.ends_with(".pkg.tar.xz")
        || name.ends_with(".pkg.tar.gz")
    {
        return Ok(PackageKind::Arch);
    }

    if tarball::is_tarball_name(&name) {
        return Ok(PackageKind::Tar);
    }

    Err(Error::Unsupported(
        "unrecognized package format (supported: .deb / .rpm / .AppImage / .pkg.tar.* / .tar.*)"
            .into(),
    ))
}

pub fn inspect<P: AsRef<Path>>(path: P) -> Result<PackageInfo, Error> {
    let path = path.as_ref();
    let kind = detect(path)?;
    let meta = std::fs::metadata(path)?;

    let mut info = match kind {
        PackageKind::Deb => deb::inspect(path)?,
        PackageKind::AppImage => appimage::inspect(path)?,
        PackageKind::Rpm => rpm::inspect(path)?,
        PackageKind::Arch => arch::inspect(path)?,
        PackageKind::Tar => tarball::inspect(path)?,
    };

    info.kind = kind;
    info.path = path.to_string_lossy().into_owned();
    info.file_size = meta.len();
    Ok(info)
}

/// 在 PATH 中查找工具。
pub(crate) fn find_tool(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}
