<p align="center">
  <img src="assets/icon.png" width="112" alt="Dropin icon">
</p>

<h1 align="center">Dropin</h1>

<p align="center">
  一个面向 Cutefish / Linux 的本地软件包安装器，同时带一个轻量的“已安装软件”管理器。
</p>

<p align="center">
  <a href="https://github.com/jiehua1995/dropin/releases">
    <img alt="Release" src="https://img.shields.io/github/v/release/jiehua1995/dropin?style=flat-square&color=3584e4">
  </a>
  <a href="https://github.com/jiehua1995/dropin/blob/main/LICENSE">
    <img alt="License" src="https://img.shields.io/github/license/jiehua1995/dropin?style=flat-square">
  </a>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Linux-2ea44f?style=flat-square">
  <img alt="Desktop" src="https://img.shields.io/badge/desktop-Cutefish-4f9cf7?style=flat-square">
  <img alt="Packages" src="https://img.shields.io/badge/packages-deb%20%7C%20rpm%20%7C%20AppImage-2ea44f?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white">
  <img alt="Tauri" src="https://img.shields.io/badge/Tauri-24C8DB?style=flat-square&logo=tauri&logoColor=white">
  <img alt="Stars" src="https://img.shields.io/github/stars/jiehua1995/dropin?style=flat-square">
</p>

## 安装

### 使用预构建的 `.deb`

从 Releases 下载并安装：

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.1.0/dropin_0.1.0_amd64.deb
sudo apt install --reinstall ./dropin_0.1.0_amd64.deb
```

如果本地已有构建好的 `dist/dropin_0.1.0_amd64.deb`，直接安装它也可以。

> 同版本号安装时 apt 不会重装，所以这里加了 `--reinstall`。

### 从源码安装

```sh
git clone https://github.com/jiehua1995/dropin.git
cd dropin

sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev

cargo build -p dropin -p dropin-helper
./dev-install.sh --default
```

`dev-install.sh` 会安装 `dropin-helper`、桌面入口、MIME 关联和 polkit policy，并把 Dropin 设为软件包的默认打开方式。

源码构建、打包和调试的完整说明见 [docs/TECHNICAL.md](docs/TECHNICAL.md)。

### 其他发布格式

RPM（Fedora / openSUSE）：

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.1.0/dropin-0.1.0-1.x86_64.rpm
sudo dnf install ./dropin-0.1.0-1.x86_64.rpm
# openSUSE:
# sudo zypper install ./dropin-0.1.0-1.x86_64.rpm
```

AppImage（便携版）：

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.1.0/Dropin-0.1.0-x86_64.AppImage
chmod +x ./Dropin-0.1.0-x86_64.AppImage
./Dropin-0.1.0-x86_64.AppImage
```

> AppImage 只包含 Dropin 本体；系统级安装 / 卸载仍然需要 deb 或 rpm 安装的 `dropin-helper` 和 polkit policy。用户级 AppImage / Flatpak 管理不需要 root。

Flatpak 版本暂不发布：Dropin 需要调用宿主机的 `apt` / `dpkg` / `pkexec`，Flatpak 沙箱默认无法访问这些接口。原因和后续方案见 [docs/TECHNICAL.md](docs/TECHNICAL.md#flatpak)。

## 使用

### 安装软件包

- 双击 `.deb` / `.rpm` / `.AppImage` / `.pkg.tar.*` 文件
- 或打开 Dropin，点击“选择软件包”
- 也可以直接把文件拖进窗口

预览页会显示版本、依赖和配置冲突选项，确认后点击“安装”。

### 管理已安装软件

从应用菜单打开 **软件管理**，或运行：

```sh
dropin --manage
```

默认只列出有桌面入口的应用。勾选 **显示全部软件包** 后，可以管理库、命令行工具和内核包。

支持来源：

- APT / dpkg（包括本地 `.deb` 安装的包）
- Flatpak（系统级和用户级）
- Snap
- Dropin 安装的 AppImage

### 卸载软件

点击应用右侧的 **卸载**，选择一种方式：

- **保留设置**：删除应用，保留配置文件、Flatpak/Snap 数据和 AppImage 用户目录
- **彻底清除**：同时删除系统配置和可选的用户数据；APT 还可以勾选自动移除不再需要的依赖

系统必需包、当前桌面核心组件和 Dropin 自身会标记为“受保护”，不能从界面卸载。

## 更多文档

- 技术细节、构建、打包、调试和已知限制：[docs/TECHNICAL.md](docs/TECHNICAL.md)
- 第三方资源：[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
