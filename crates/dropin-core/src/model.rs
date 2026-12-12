//! 所有包格式共享的展示模型。

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageKind {
    Deb,
    Rpm,
    AppImage,
    Arch,
    Tar,
}

impl PackageKind {
    pub fn label(self) -> &'static str {
        match self {
            PackageKind::Deb => "Debian",
            PackageKind::Rpm => "RPM",
            PackageKind::AppImage => "AppImage",
            PackageKind::Arch => "Arch",
            PackageKind::Tar => "Archive",
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct DesktopEntry {
    pub name: String,
    pub exec: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categories: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageInfo {
    pub kind: PackageKind,
    pub path: String,
    /// 包名 / AppImage 的应用 ID。
    pub id: String,
    /// 展示名（优先来自 .desktop）。
    pub name: String,
    pub version: String,
    pub architecture: String,
    pub maintainer: String,
    pub section: String,
    pub homepage: Option<String>,
    pub synopsis: String,
    pub description: String,
    pub depends: Vec<String>,
    pub installed_size: u64,
    pub file_size: u64,
    /// data URL，前端可直接放进 <img>。
    pub icon: Option<String>,
    pub icon_is_svg: bool,
    pub desktop: Option<DesktopEntry>,
    /// 包内 `.desktop` 的文件名（例如 `foo.desktop`），用于避免重复创建启动器。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_file: Option<String>,
    /// tar 包内单一顶层目录，例如 `Zotero_linux-x86_64`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_root: Option<String>,
    /// tar 包内可执行文件的相对路径，例如 `Zotero_linux-x86_64/zotero`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_exec: Option<String>,
    pub scripts: Vec<String>,
    /// 软件包本身是否自带（或安装时会自动创建）桌面启动器。
    pub provides_launcher: bool,
    /// 是否需要 root / polkit。
    pub requires_root: bool,
    pub warnings: Vec<String>,
}

impl PackageInfo {
    pub fn skeleton(kind: PackageKind, path: &Path) -> Self {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "package".to_string());
        Self {
            kind,
            path: path.to_string_lossy().into_owned(),
            id: stem.clone(),
            name: stem,
            version: String::new(),
            architecture: "unknown".to_string(),
            maintainer: String::new(),
            section: String::new(),
            homepage: None,
            synopsis: String::new(),
            description: String::new(),
            depends: Vec::new(),
            installed_size: 0,
            file_size: 0,
            icon: None,
            icon_is_svg: false,
            desktop: None,
            desktop_file: None,
            archive_root: None,
            entry_exec: None,
            scripts: Vec::new(),
            provides_launcher: false,
            requires_root: true,
            warnings: Vec::new(),
        }
    }
}
