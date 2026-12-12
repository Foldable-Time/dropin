<p align="center">
  <img src="assets/icon.png" width="112" alt="Dropin icon">
</p>

<h1 align="center">Dropin</h1>

<p align="center">
  A modern Linux package installer and lightweight installed-software manager.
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
  <b>English</b> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.ko.md">한국어</a>
</p>

## ✨ Why Dropin?

Dropin is a small, native-feeling package manager for Linux desktops — especially Cutefish. It installs local packages, keeps software updated, and uninstalls from the channels you already use, without a store.

- 📦 **Install local packages** — `.deb`, `.rpm`, `.AppImage`, `.pkg.tar.*`, `.tar.*`
- 🔄 **Keep software fresh** — review and install updates from APT, Flatpak, and Snap
- 🧹 **Uninstall from anywhere** — APT/dpkg, Flatpak, Snap, AppImage
- 🧺 **Batch uninstall** — select multiple apps and remove them together
- 🧽 **System cleanup** — clear unused dependencies, package cache, and Flatpak runtimes
- ⬆️ **Self-update** — notices new Dropin releases and installs them
- 🛡️ **Safe by default** — protected system packages and dependency previews
- 🧼 **Keep settings or purge** — choose what happens to config and user data
- 🔎 **Search and filter** — app view by default, optional all-packages view
- 🖥️ **Native Cutefish look** — follows your dark/light theme and accent color
- 🌍 **Multilingual UI** — English, Simplified/Traditional Chinese, German, Korean

<p align="center">
  <img src="assets/screenshot-manager.png" alt="Dropin installed software manager" width="720">
</p>

## 🚀 Install

### Debian / Ubuntu / Cutefish (`.deb`)

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin_0.2.2_amd64.deb
sudo apt install ./dropin_0.2.2_amd64.deb
```

### Fedora / openSUSE (`.rpm`)

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin-0.2.2-1.x86_64.rpm
sudo dnf install ./dropin-0.2.2-1.x86_64.rpm
# openSUSE: sudo zypper install ./dropin-0.2.2-1.x86_64.rpm
```

### AppImage (portable)

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/Dropin-0.2.2-x86_64.AppImage
chmod +x ./Dropin-0.2.2-x86_64.AppImage
./Dropin-0.2.2-x86_64.AppImage
```

> The AppImage contains only Dropin itself. System-level install/uninstall still needs the `dropin-helper` and polkit policy from the `.deb` or `.rpm`. User-level AppImage/Flatpak management works without root.

### From source

```sh
git clone https://github.com/jiehua1995/dropin.git
cd dropin

sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev

cargo build -p dropin -p dropin-helper
./dev-install.sh --default
```

## 🧑‍💻 Usage

### Install a package

- Double-click a `.deb`, `.rpm`, `.AppImage`, `.pkg.tar.*`, or `.tar.*`
- Or open Dropin and choose a file
- Or drag the file into the window

Review dependencies and config options, then hit **Install**.

### Install a tar archive

Dropin also installs application tar archives such as `Zotero-10.0.10_linux-x86_64.tar.xz`. It reads the bundled desktop entry and icon, extracts to `~/.local/opt`, and creates a launcher — no root required.

<p align="center">
  <img src="assets/screenshot-archive.png" alt="Installing a tar archive with Dropin" width="720">
</p>

### Manage installed software

Open **Dropin** from the app menu, or run:

```sh
dropin
```

By default, Dropin lists apps with desktop entries. Enable **Show all packages** to manage libraries, CLI tools, and kernels.

Supported sources:

- 🟠 APT / dpkg
- 🔵 Flatpak (system and user)
- 🟣 Snap
- 🟢 AppImage installed by Dropin
- 🟤 Archive installed by Dropin

### Update software

Open the **Updates** tab to see available APT, Flatpak, and Snap updates. Update a single app, or use **Update all** to process every available update.

### Uninstall

Click **Uninstall** on the right side of an app:

- **Keep settings** — remove the app, keep config files and user data
- **Purge everything** — also remove system config and optional user data

<p align="center">
  <img src="assets/screenshot-uninstall.png" alt="Dropin uninstall dialog" width="620">
</p>

System-essential packages, core desktop components, and Dropin itself are marked as **Protected** and cannot be removed from the UI. Dropin warns if an app appears to be running, and moves AppImage files to the desktop trash when possible.

### Batch uninstall

Tick the checkboxes on the left of several apps, then use **Uninstall selected**. Dropin previews the combined dependency impact and processes the removals one by one, showing progress and a combined log.

### Clean up

Open the **Cleanup** tab to see:

- unused APT dependencies and their size
- the APT package cache size
- unused Flatpak runtimes

Each action has its own button and logs, so you can decide what to clean.

<p align="center">
  <img src="assets/screenshot-cleanup.png" alt="Dropin system cleanup" width="720">
</p>

### Dropin updates

Dropin checks for a newer release when the manager starts. If one is available, a banner shows the version and offers **Update Dropin**. The `.deb` and `.rpm` builds download the matching package from GitHub, verify its SHA-256 checksum, install it through polkit, and ask you to restart. AppImage users are taken to the release page.

<p align="center">
  <img src="assets/screenshot-self-update.png" alt="Dropin update available" width="720">
</p>

## 🌍 Languages

The app follows your system language:

- English
- 简体中文 (Simplified Chinese)
- 繁體中文 (Traditional Chinese)
- Deutsch (German)
- 한국어 (Korean)

You can override it with `DROPIN_LANG=zh-CN|zh-TW|de|ko|en`.

## 📖 Documentation

- Technical details, build, packaging, debugging, and limitations: [docs/TECHNICAL.md](docs/TECHNICAL.md)
- Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- Release notes: [docs/RELEASE_NOTES_v0.2.2.md](docs/RELEASE_NOTES_v0.2.2.md)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
- Security policy: [SECURITY.md](SECURITY.md)
- Third-party notices: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## 🤝 Contributing

Issues and pull requests are welcome. For development setup and packaging, see [docs/TECHNICAL.md](docs/TECHNICAL.md).

## 📄 License

MIT
