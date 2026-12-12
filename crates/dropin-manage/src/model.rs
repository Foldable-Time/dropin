//! 已安装软件的统一展示模型。

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Apt,
    Flatpak,
    Snap,
    AppImage,
    Tarball,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Apt => "apt",
            Source::Flatpak => "flatpak",
            Source::Snap => "snap",
            Source::AppImage => "appimage",
            Source::Tarball => "tarball",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Source::Apt => "APT",
            Source::Flatpak => "Flatpak",
            Source::Snap => "Snap",
            Source::AppImage => "AppImage",
            Source::Tarball => "Archive",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledApp {
    /// 前端使用的稳定 ID，例如 `apt:chromium`、`flatpak:org.gnome.Builder`。
    pub id: String,
    pub source: Source,
    /// APT 二进制包名（可能带 `:amd64`）、Flatpak app ID、Snap 名称或 AppImage ID。
    pub package: String,
    pub name: String,
    pub version: String,
    pub summary: String,
    /// 已安装大小（字节）。未知时为 0。
    pub size: u64,
    /// Flatpak 等渠道自己提供的、已经格式化好的大小文本。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_display: Option<String>,
    pub icon: Option<String>,
    /// `system` / `user`；APT 和 Snap 固定为 system。
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exec: Option<String>,
    /// AppImage 的实际文件路径，或 tar 包安装后的可执行文件路径。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
    /// tar 包安装目录（用户态 `~/.local/opt/<id>`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_dir: Option<String>,
    pub has_desktop: bool,
    pub protected: bool,
    /// i18n key，例如 `protect.essential`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protected_reason: Option<String>,
    /// purge 时可以一并删除的用户目录（只包含实际存在的路径）。
    pub user_data: Vec<String>,
}

impl InstalledApp {
    pub fn new(source: Source, package: impl Into<String>) -> Self {
        let package = package.into();
        Self {
            id: format!("{}:{}", source.as_str(), package),
            source,
            package,
            name: String::new(),
            version: String::new(),
            summary: String::new(),
            size: 0,
            size_display: None,
            icon: None,
            scope: "system".to_string(),
            origin: None,
            section: None,
            desktop_id: None,
            desktop_path: None,
            exec: None,
            binary_path: None,
            install_dir: None,
            has_desktop: false,
            protected: false,
            protected_reason: None,
            user_data: Vec::new(),
        }
    }

    pub fn with_user_data(mut self, names: &[&str]) -> Self {
        self.user_data = crate::userdata::existing_candidates(names);
        self
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct RemovalPreview {
    /// 模拟卸载时会被一起移除的 APT 包名（包含目标本身）。
    pub items: Vec<String>,
    pub error: Option<String>,
    /// purge 时可以一同清理的用户目录。
    pub user_data: Vec<String>,
    /// 应用当前是否看起来正在运行。
    pub running: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UserDataResult {
    pub removed: Vec<String>,
    pub errors: Vec<String>,
}
