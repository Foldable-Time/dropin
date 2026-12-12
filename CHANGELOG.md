# Changelog

All notable changes to Dropin are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/).

## 📦 Releases

| Version | Date | Highlights |
| :--- | :--- | :--- |
| [0.2.2](https://github.com/jiehua1995/dropin/releases/tag/v0.2.2) | 2026-12-12 | tar archives, **Archive** manager source, Zotero support |
| [0.2.1](https://github.com/jiehua1995/dropin/releases/tag/v0.2.1) | 2026-12-12 | one **Dropin** launcher for installer and manager |
| [0.2.0](https://github.com/jiehua1995/dropin/releases/tag/v0.2.0) | 2026-12-12 | self-update, updates tab, batch uninstall, cleanup |
| [0.1.0](https://github.com/jiehua1995/dropin/releases/tag/v0.1.0) | 2026-12-12 | first public release |

## [Unreleased]

## [0.2.2] - 2026-12-12

### ✨ Added

- Install application tar archives: `.tar.xz`, `.tar.gz`, `.tar.zst`, `.tar.bz2`, and `.tar`.
- Archive installs extract to `~/.local/opt/<id>`, create a menu launcher, and require no root.
- Installed archives appear in the manager as **Archive** and can be uninstalled from Dropin.
- Archive previews show the application name, version, architecture, icon, and executable from the tarball.
- MIME associations for compressed tar archives, so Dropin can be chosen as their handler.

## [0.2.1] - 2026-12-12

### 🔧 Changed

- Dropin now ships a single **Dropin** launcher. Opening it without a package shows the manager; opening a package still starts the installer flow.
- The window title and all in-app labels now use **Dropin** instead of **Dropin Apps**.
- The old `dropin-manager.desktop` entry is removed automatically on upgrade.

## [0.2.0] - 2026-12-12

### ✨ Added

- **Self-update check**: Dropin detects newer GitHub releases and can download and install the matching `.deb` or `.rpm` package.
- **Updates tab** for APT, Flatpak (system and user), and Snap.
- Update one application or all available updates.
- **Batch uninstall**: select multiple apps, preview combined dependency impact, and remove them sequentially.
- **Cleanup tab**: unused APT dependencies, APT package cache, and unused Flatpak runtimes.
- Application details dialog with package, version, size, source, desktop file, command, and user-data information.
- Sorting by name, size, or source.
- Incremental list rendering for large package sets.
- Custom-styled select controls and a cleaner dropdown appearance.
- “Copy log” in update, batch, cleanup, and removal dialogs.
- Retry button after a failed removal.
- Running-application warning before removal.
- AppImage files are moved to the desktop trash when possible, with a permanent-delete fallback.
- Keyboard shortcut: `Ctrl+F` / `/` focuses the search field in the manager.
- Helper `--version` and `--capabilities` commands.
- Helper ownership check before `pkexec`.
- Clear “helper is outdated” error instead of a generic helper-exit message.

### 🔧 Changed

- Update discovery and update flows are split into `crates/dropin-manage/src/updates.rs` and `app/src-tauri/src/updates.rs`.
- Update UI is split into `app/ui/updates.js`.
- Cleanup logic is split into `crates/dropin-manage/src/cleanup.rs`, `app/src-tauri/src/cleanup.rs`, and `app/ui/cleanup.js`.
- Helper capabilities now include `cleanup`.
- The manager list is rendered in chunks instead of creating every row at once.

### 🐛 Fixed

- Old helper binaries are detected before removal or update.
- Updates tab refreshes after installing or removing software.

## [0.1.0] - 2026-12-12

### ✨ Added

- Install local `.deb`, `.rpm`, `.AppImage`, and `.pkg.tar.*` packages.
- Lightweight installed-software manager for APT/dpkg, Flatpak, Snap, and AppImage.
- Keep-settings and purge-everything removal modes.
- Protected system packages and dependency previews.
- Native Cutefish window decoration and theme integration.
- English, Simplified Chinese, Traditional Chinese, German, and Korean UI.
- deb, rpm, and AppImage release builds.
