# Changelog

All notable changes to Dropin are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- **Updates tab** for APT, Flatpak (system and user), and Snap.
- Update one application or all available updates.
- Application details dialog with package, version, size, source, desktop file, command, and user-data information.
- Sorting by name, size, or source.
- Incremental list rendering for large package sets.
- “Copy log” in update and removal dialogs.
- Retry button after a failed removal.
- Keyboard shortcut: `Ctrl+F` / `/` focuses the search field in the manager.
- Helper `--version` and `--capabilities` commands.
- Helper ownership check before `pkexec`.
- Clear “helper is outdated” error instead of a generic helper-exit message.

### Changed

- Update discovery and update flows are split into `crates/dropin-manage/src/updates.rs` and `app/src-tauri/src/updates.rs`.
- Update UI is split into `app/ui/updates.js`.
- The manager list is rendered in chunks instead of creating every row at once.

### Fixed

- Old helper binaries are detected before removal or update.
- Updates tab refreshes after installing or removing software.

## [0.1.0] - 2026-12-12

### Added

- Install local `.deb`, `.rpm`, `.AppImage`, and `.pkg.tar.*` packages.
- Lightweight installed-software manager for APT/dpkg, Flatpak, Snap, and AppImage.
- Keep-settings and purge-everything removal modes.
- Protected system packages and dependency previews.
- Native Cutefish window decoration and theme integration.
- English, Simplified Chinese, Traditional Chinese, German, and Korean UI.
- deb, rpm, and AppImage release builds.
