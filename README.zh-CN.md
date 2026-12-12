<p align="center">
  <img src="assets/icon.png" width="112" alt="Dropin 图标">
</p>

<h1 align="center">Dropin</h1>

<p align="center">
  一个现代的 Linux 本地软件包安装器，同时带一个轻量的已安装软件管理器。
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

<p align="center">
  <a href="README.md">English</a> ·
  <b>简体中文</b> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.ko.md">한국어</a>
</p>

## ✨ 为什么选择 Dropin？

Dropin 是一个小巧、贴近原生桌面体验的 Linux 软件包管理器，尤其适合 Cutefish。它不需要软件商店，就能安装本地软件包、保持软件更新，并卸载你已经在用的各种渠道的软件。

- 📦 **安装本地软件包** — `.deb`、`.rpm`、`.AppImage`、`.pkg.tar.*`、`.tar.*`
- 🔄 **保持软件最新** — 查看并安装 APT、Flatpak、Snap 的更新
- 🧹 **统一卸载** — APT/dpkg、Flatpak、Snap、AppImage
- 🧺 **批量卸载** — 勾选多个应用，一次处理
- 🧽 **系统清理** — 清理不再需要的依赖、软件包缓存和 Flatpak 运行时
- ⬆️ **自动检查更新** — 发现新版本并直接安装
- 🛡️ **默认安全** — 保护系统必需包，卸载前预览依赖变化
- 🧼 **保留设置或彻底清除** — 配置和用户数据由你决定
- 🔎 **搜索与筛选** — 默认显示应用，也可以查看全部软件包
- 🖥️ **Cutefish 原生观感** — 跟随系统深浅色和强调色
- 🌍 **多语言界面** — 英语、简体/繁体中文、德语、韩语

<p align="center">
  <img src="assets/screenshot-manager.png" alt="Dropin 已安装软件管理器" width="720">
</p>

## 🚀 安装

### Debian / Ubuntu / Cutefish（`.deb`）

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin_0.2.2_amd64.deb
sudo apt install ./dropin_0.2.2_amd64.deb
```

### Fedora / openSUSE（`.rpm`）

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin-0.2.2-1.x86_64.rpm
sudo dnf install ./dropin-0.2.2-1.x86_64.rpm
# openSUSE: sudo zypper install ./dropin-0.2.2-1.x86_64.rpm
```

### AppImage（便携版）

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/Dropin-0.2.2-x86_64.AppImage
chmod +x ./Dropin-0.2.2-x86_64.AppImage
./Dropin-0.2.2-x86_64.AppImage
```

> AppImage 只包含 Dropin 本体。系统级安装/卸载仍然需要 `.deb` 或 `.rpm` 提供的 `dropin-helper` 和 polkit policy。用户级 AppImage/Flatpak 管理不需要 root。

### 从源码安装

```sh
git clone https://github.com/jiehua1995/dropin.git
cd dropin

sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev

cargo build -p dropin -p dropin-helper
./dev-install.sh --default
```

## 🧑‍💻 使用

### 安装软件包

- 双击 `.deb`、`.rpm`、`.AppImage`、`.pkg.tar.*` 或 `.tar.*`
- 或打开 Dropin，选择一个文件
- 也可以直接把文件拖进窗口

确认依赖和配置选项后，点击 **安装**。

### 安装 tar 压缩包

Dropin 也可以安装应用压缩包，例如 `Zotero-10.0.10_linux-x86_64.tar.xz`。它会读取包内的桌面入口和图标，解压到 `~/.local/opt` 并创建启动器，不需要 root 权限。

<p align="center">
  <img src="assets/screenshot-archive.png" alt="使用 Dropin 安装 tar 压缩包" width="720">
</p>

### 管理已安装软件

从应用菜单打开 **Dropin**，或运行：

```sh
dropin
```

默认只列出有桌面入口的应用。勾选 **显示全部软件包** 后，可以管理库、命令行工具和内核包。

支持来源：

- 🟠 APT / dpkg
- 🔵 Flatpak（系统级和用户级）
- 🟣 Snap
- 🟢 Dropin 安装的 AppImage
- 🟤 Dropin 安装的压缩包

### 升级软件

打开 **更新** 页签，查看 APT、Flatpak、Snap 的可用更新。可以单独升级某个应用，也可以点 **全部升级** 一次处理所有更新。

### 卸载软件

点击应用右侧的 **卸载**：

- **保留设置** — 删除应用，保留配置文件和用户数据
- **彻底清除** — 同时删除系统配置和可选的用户数据

<p align="center">
  <img src="assets/screenshot-uninstall.png" alt="Dropin 卸载对话框" width="620">
</p>

系统必需包、当前桌面核心组件和 Dropin 自身会标记为 **受保护**，不能从界面卸载。应用看起来正在运行时会提示先关闭，AppImage 文件在可能的情况下会移入桌面回收站。

### 批量卸载

勾选应用左侧的复选框，然后点击 **卸载所选**。Dropin 会合并预览依赖影响，并逐个执行卸载，显示总进度和合并日志。

### 系统清理

打开 **清理** 页签，可以查看：

- 不再需要的 APT 依赖及其大小
- APT 软件包缓存大小
- 未使用的 Flatpak 运行时

每一项都有单独的按钮和日志，由你决定清理什么。

<p align="center">
  <img src="assets/screenshot-cleanup.png" alt="Dropin 系统清理" width="720">
</p>

### Dropin 自身更新

打开管理界面时，Dropin 会检查 GitHub 上是否有新版本。如果有，会显示更新横幅，点击 **更新 Dropin** 即可。`.deb` 和 `.rpm` 安装会从 GitHub 下载对应安装包、校验 SHA-256、通过 polkit 安装，然后提示重启。AppImage 用户会跳转到发布页面。

<p align="center">
  <img src="assets/screenshot-self-update.png" alt="Dropin 发现新版本" width="720">
</p>

## 🌍 语言

界面语言跟随系统：

- English
- 简体中文
- 繁體中文
- Deutsch（德语）
- 한국어（韩语）

也可以用 `DROPIN_LANG=zh-CN|zh-TW|de|ko|en` 覆盖。

## 📖 文档

- 技术细节、构建、打包、调试和已知限制：[docs/TECHNICAL.md](docs/TECHNICAL.md)
- 路线图：[docs/ROADMAP.md](docs/ROADMAP.md)
- 更新日志：[CHANGELOG.md](CHANGELOG.md)
- Release notes：[docs/RELEASE_NOTES_v0.2.2.md](docs/RELEASE_NOTES_v0.2.2.md)
- 参与贡献：[CONTRIBUTING.md](CONTRIBUTING.md)
- 安全策略：[SECURITY.md](SECURITY.md)
- 第三方资源：[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## 🤝 参与贡献

欢迎提交 Issue 和 Pull Request。开发环境和打包说明见 [docs/TECHNICAL.md](docs/TECHNICAL.md)。

## 📄 许可证

MIT
