# Dropin Technical Documentation

This document is for development and maintenance. It covers the internal structure, install/uninstall flows, security boundaries, and packaging. For end-user instructions, see the [README](../README.md).

## Quick reference

| Task | Command | More |
| :--- | :--- | :--- |
| Build the app and helper | `cargo build -p dropin -p dropin-helper` | [Building](#8-building-and-debugging) |
| Install for development | `./dev-install.sh --default` | [Building](#8-building-and-debugging) |
| List installed apps | `cargo run -p dropin-cli -- list` | [Building](#8-building-and-debugging) |
| Inspect a package | `cargo run -p dropin-cli -- inspect foo.deb` | [Building](#8-building-and-debugging) |
| Build release assets | `./packaging/build-all.sh` | [Packaging](#9-packaging) |
| Run checks | `cargo fmt --all --check && cargo check --workspace && cargo test --workspace` | [Tests](#8-building-and-debugging) |

## 1. Project Layout

```text
crates/dropin-core      format detection + metadata extraction (pure Rust, no UI, no root, including tar archives)
crates/dropin-manage    installed-software/update discovery, removal preview, icons, user-data cleanup
crates/dropin-helper    the only process that runs as root
crates/dropin-cli       dropinctl, a command-line debugging tool
app/src-tauri           Tauri shell: commands, privilege escalation, events, theme, AppImage/launcher
app/src-tauri/src/updates.rs  update orchestration and event forwarding
app/src-tauri/src/cleanup.rs  cleanup orchestration and event forwarding
app/src-tauri/src/self_update.rs  Dropin release check, download, checksum, install
app/ui                  frontend (plain HTML/CSS/JS, no Node required)
app/ui/updates.js       update screen and update progress dialog
app/ui/cleanup.js       cleanup screen and cleanup progress dialog
app/ui/self-update.js   Dropin update banner and update dialog
data/                   desktop entries, MIME, polkit policy
packaging/              deb / rpm / AppImage packaging scripts
docs/                   technical documentation and release notes
assets/                 README icon and screenshots
```

Responsibilities:

- `dropin-core` only reads files and parses package formats. It does not call package managers and does not need root.
- `dropin-manage` reads installed state, simulates removals, and cleans user directories. Anything that needs root is delegated to the helper.
- `dropin-helper` is the only root binary. It is launched by `pkexec` and sends NDJSON events to the UI over a Unix socket.
- `app/src-tauri` orchestrates flows, creates sockets, forwards events, and detects theme/window decorations.
- `app/ui` is a plain frontend with no Node build step.

## 2. Supported Formats and Channels

### Install

| Format | Metadata | Installer |
|---|---|---|
| deb | `ar` + `tar` (pure Rust) | `apt-get install ./x.deb` |
| AppImage | ELF + SquashFS (`backhand`, package code is not executed) | copy to `~/.local/bin` + generate launcher |
| rpm | `rpm -qp` / `rpm --checksig` | `dnf` / `zypper` / `rpm` |
| Arch | `pacman -Qip` | `pacman -U` |
| tar | tar entries (pure Rust: xz/gzip/zstd/bzip2) | extract to `~/.local/opt/<id>` + launcher |

- Debian/Ubuntu first run `apt-get -s` to preview dependencies, then install.
- rpm prefers `dnf`, then `zypper`, then `rpm -Uvh`.
- AppImage installs entirely in user space and does not call the helper.

### Manage / uninstall

| Source | Discovery | Root required |
|---|---|---|
| APT / dpkg | `dpkg-query` + `.desktop` files from `/var/lib/dpkg/info/*.list` | yes |
| Flatpak system | `flatpak list --app` | yes |
| Flatpak user | `flatpak list --app` | no |
| Snap | `snap list` | yes |
| AppImage | entries in `~/.local/share/applications` with `X-Dropin-Installed=true` | no |
| Archive | entries with `X-Dropin-Installed=true` and `X-Dropin-Source=tarball` | no |

## 3. Installed Software Manager

### 3.1 Launcher

Dropin ships a single desktop entry, `dropin.desktop`:

- `Exec=dropin %f`
- with no file argument, the app opens the installed-software manager
- with a package argument, the app opens the install preview
- opening Dropin again focuses the existing window and switches to the manager
- `postinst` removes the old `dropin-manager.desktop` entry from earlier versions

### 3.2 List scope

By default, Dropin lists:

- APT packages with a visible `.desktop` entry
- all Flatpak and Snap applications
- AppImages installed by Dropin

Enabling **Show all packages** also lists APT packages and Snap bases without desktop entries, including libraries, fonts, and kernels.

Frontend features:

- source filters: All / APT / Flatpak / Snap / AppImage
- search by app name, package name, description, desktop ID, origin, or section
- name sorting by default

### 3.3 APT application mapping

1. `dpkg-query -W` reads installed binary packages with version, size, priority, and Essential fields.
2. Dropin scans `/var/lib/dpkg/info/*.list` to find `.desktop` files installed by each package.
3. Only `Type=Application`, non-`NoDisplay`, non-`Hidden`, and `OnlyShowIn`-matching entries are kept.
4. When a package ships multiple `.desktop` files, the best match is chosen using name, package name, and summary.
5. Packages without a visible desktop entry only appear in the all-packages view.

### 3.4 Icons

- Icon names are resolved to data URLs so the frontend can place them directly in `<img>`.
- The index scans `/usr/share/icons`, `~/.local/share/icons`, Flatpak/Snap export directories, and `/usr/share/pixmaps`.
- PNG, SVG, JPEG, and WebP are supported; XPM is skipped and falls back to a letter.
- Icon themes use many symlinks. The index follows file symlinks but does not recurse into symlinked directories.
- The index is cached per process and can be invalidated on refresh.

### 3.5 Protected packages

The following packages show a lock badge and cannot be removed from the UI:

- `Essential: yes`
- `Priority: required` or `important`
- Cutefish core components: `cutefish-core`, `cutefish-compositor`, `cutefish-desktop`, `cutefish-toolkit`, `cutefish-framework`
- Dropin itself: `dropin`, `dropin-helper`
- Snap system packages: `snapd`, `bare`, `core*`

### 3.6 Removal flow

1. The frontend opens the uninstall dialog and calls `preview_removal`.
2. APT runs `apt-get remove -s` or `apt-get purge -s` and parses `Remv` / `Purg` lines.
3. If additional packages would be removed, the dialog lists them.
4. The preview also checks whether the app appears to be running (`flatpak ps`, `pgrep`) and warns in the dialog.
5. The user chooses **Keep settings** or **Purge everything**.
6. Root-required sources are handled via `pkexec` and the helper; user-level sources run directly.
7. The helper sends `started`, `progress`, `log`, `done`, and `error` events over the socket.
8. After a successful removal, user-level cleanup runs as needed and the frontend refreshes the list.

Removal semantics:

| Source | Keep settings | Purge everything |
|---|---|---|
| APT | `apt-get remove`, keep `/etc` conffiles | `apt-get purge`, optionally `apt autoremove` |
| Flatpak | uninstall app, keep `~/.var/app/<id>` | also delete the current user's data directory |
| Snap | `snap remove` | `snap remove --purge`, also clean `~/snap/<name>` |
| AppImage | remove launcher / icon / executable | also remove known `~/.config`, `~/.cache`, etc. |

### 3.7 User data cleanup

- Only paths under fixed base directories in `$HOME` are considered: `.config`, `.local`, `.cache`, `.var`, `snap`.
- Only `$HOME/<base>/<name>` is removed; base directories such as `~/.config` are never removed.
- Symlinks are not followed; only the link itself is removed.
- Before removal, paths must be absolute, under `$HOME`, and must not contain `..`.
- APT user directories are inferred from package name, desktop ID, and Exec filename. Custom paths may remain.
- AppImage binaries, launchers, and icons are moved to the desktop trash with `gio trash` when possible; if trashing fails (for example, across filesystem boundaries), they are removed directly.

### 3.8 Updates

Update discovery is implemented in `crates/dropin-manage/src/updates.rs`:

- **APT**: `apt-get upgrade -s` is parsed with the same simulation parser as installation. Only `Upgrade` actions are kept; `from` and `to` become the current and new versions.
- **Flatpak**: `flatpak remote-ls --updates --app` is queried separately for the system and user installations. The installed version comes from `flatpak list --app`; the download size comes from the remote listing.
- **Snap**: `snap refresh --list` is parsed and matched against `snap list` for the current version.

Update execution is grouped by source and scope:

- APT updates run through the helper: `apt-get install --only-upgrade -y <pkg>` for one package, or `apt-get upgrade -y` for all.
- System Flatpak updates run through the helper: `flatpak update --system --noninteractive --assumeyes [appid]`.
- User Flatpak updates run in the user process: `flatpak update --user --noninteractive --assumeyes [appid]`.
- Snap updates run through the helper: `snap refresh [name]`.

The frontend listens to `update://event`: `started`, `group`, `indeterminate`, `progress`, `log`, `done`, and `error`. After a successful update, Dropin refreshes the update list and marks the installed-software list as stale.

### 3.9 Details, sorting, and large lists

- Clicking a manager row opens a details dialog with source, package, version, size, scope, section, summary, desktop file, command, binary path, and user-data paths.
- The manager supports sorting by name, size, or source.
- The installed-software list renders in chunks of 80 rows and appends more as the user scrolls, instead of creating thousands of DOM nodes at once.
- `Ctrl+F` or `/` focuses the manager search field; `Escape` closes open dialogs.

### 3.10 Batch removal

- Each app row has a checkbox; protected apps cannot be selected.
- **Uninstall selected** opens a batch dialog and runs `preview_removal` for each selected app, combining the package sets and user-data paths.
- Removals are executed one app at a time through the existing single-app removal flow. This keeps each step independently auditable and avoids a partially implemented multi-target helper protocol.
- Progress and logs are combined in the batch dialog; the selection is cleared and the list is refreshed after the run.

### 3.11 Cleanup

The Cleanup tab uses `crates/dropin-manage/src/cleanup.rs` for a preview and the helper for execution:

- **APT autoremove**: `apt-get autoremove -s` is parsed for the package list; sizes come from `dpkg-query`.
- **APT cache**: the package cache size is the sum of files in `/var/cache/apt/archives`.
- **Flatpak unused runtimes**: the exact decision is delegated to `flatpak uninstall --unused`; the UI does not pretend to know better than Flatpak.

Execution goes through `--action cleanup` in the helper:

| Source | Target | Command |
|---|---|---|
| apt | `autoremove` | `apt-get autoremove --purge -y` |
| apt | `cache` | `apt-get clean` |
| flatpak | `unused` | `flatpak uninstall --unused --system --noninteractive --assumeyes` |

For Flatpak, the app process also runs `flatpak uninstall --unused --user --noninteractive --assumeyes`.

### 3.12 Dropin self-update

- On startup, the manager asks GitHub for the latest release (`releases/latest` via `curl`) and compares `tag_name` with the compiled `CARGO_PKG_VERSION` using `dropin_core::compare_versions`.
- The update target is chosen from the running installation: `dpkg-query` for `.deb`, `rpm -q` for `.rpm`, or `$APPIMAGE` for AppImage.
- `.deb` and `.rpm` installations are installable from the UI; AppImage users are sent to the release page.
- The download goes to `$XDG_CACHE_HOME/dropin/updates` (or `~/.cache/dropin/updates`).
- If the release contains `checksums.txt`, the SHA-256 checksum is verified before installation.
- Installation runs `pkexec --disable-internal-agent apt-get install -y --allow-downgrades <deb>` or the RPM equivalent, streams output to the dialog, and offers a restart when finished.
- The `DROPIN_FAKE_CURRENT` and `DROPIN_FAKE_LATEST` debug-build variables make it possible to preview the banner without publishing a release.

### 3.13 Tar archives

Dropin accepts `.tar.xz`, `.tar.gz`, `.tar.zst`, `.tar.bz2`, `.tar`, `.txz`, `.tgz`, `.tzst`, and `.tbz2`.

Inspection:

- `tar::Archive` streams entries through the matching decoder (`liblzma`, `flate2`, `zstd`, `bzip2`).
- The first suitable `.desktop` entry supplies the name, comment, categories, and icon name.
- A PNG or SVG icon under `icons/` is embedded into the preview.
- The launcher executable is chosen from executable entries, preferring the desktop-file stem (`zotero`), then the application name.
- A version is taken from `X-AppImage-Version`/`X-Dropin-Version` when present, otherwise from the filename (`Zotero-10.0.10_linux-x86_64.tar.xz` → `10.0.10`).

Installation:

- The archive is extracted into `~/.local/opt/<id>` with `tar::Entry::unpack_in`, which rejects absolute paths and `..` traversal.
- A generated desktop entry is written to `~/.local/share/applications` with:
  - absolute `Exec`
  - copied icon
  - `X-Dropin-Installed=true`
  - `X-Dropin-Source=tarball`
  - `X-Dropin-InstallDir=~/.local/opt/<id>`
  - `X-Dropin-Version`
- `dropin-manage` discovers these entries as `Source::Tarball` and exposes the install directory for removal.
- Removal moves the install directory, launcher, icon, and desktop shortcuts to the trash when possible, then falls back to permanent deletion.

## 4. Security

- **polkit**: `pkexec` matches a custom action via `org.freedesktop.policykit.exec.path`, so the authentication dialog shows Dropin's description and icon.
- **Socket**: the helper only accepts a socket under the caller's `XDG_RUNTIME_DIR`, owned by the caller.
- **Argument validation**: the helper validates APT package names, Flatpak app IDs, and Snap names against a character whitelist and verifies the target is installed.
- **Helper ownership**: before calling `pkexec`, Dropin requires the system helper to be owned by root and not group/other-writable. A `DROPIN_HELPER` override is available for development.
- **Helper version handshake**: the helper exposes `--version` and `--capabilities`; removal and update flows verify that the installed helper supports the required action and show a clear “helper is outdated” error instead of a generic exit failure.
- **Signatures**:
  - rpm: `rpm --checksig` is called; missing public keys or failed checks produce a warning.
  - deb: `debsig-verify` is called when available; failures produce a warning (local Debian packages usually are not signed).
  - AppImage: the UI explicitly warns that the system package manager does not verify it.
- **conffile**: the install preview can choose "keep existing configuration" or "use the package's new configuration", mapped to `--force-confold` / `--force-confnew`.

## 5. Window Decorations and Theme

### 5.1 Window decorations

- **Cutefish**: custom title bar with red/yellow/green traffic lights and always-visible icons.
- **GNOME / KDE Plasma**: use the system's native decorations; title bar and buttons are fully controlled by the desktop theme.
- Button side and order are read from GTK / GNOME / KDE settings.
- `DROPIN_FORCE_NATIVE=1` forces native decorations on Cutefish for testing.

### 5.2 Theme

Colors fall back in this order:

1. `xdg-desktop-portal` `org.freedesktop.appearance` (color-scheme / accent-color)
2. `gsettings org.gnome.desktop.interface`
3. KDE `~/.config/kdeglobals`

## 6. Launchers

- **AppImage**: installation generates menu entry and desktop shortcut assets (icon + `.desktop`).
- **All formats**: the preview and result pages offer "Create launcher / Create desktop icon" with custom name, command, categories, terminal behavior, and desktop shortcut options.
- **Launcher detection**: if the package has no `.desktop`, the preview suggests creating one. If a system-level or user-level launcher already exists, Dropin does not duplicate it by default; the user must opt in to override it in the user directory.
- User-level files are written to `~/.local/share/applications`, `~/.local/share/icons/hicolor`, and the desktop directory, then caches are refreshed.
- After installation, Dropin stays on the result page. "Done" exits Dropin; "View log" only expands the log.

## 7. Internationalization

The UI follows the system language. It prefers the **systemd session environment** (`systemctl --user show-environment`), then falls back to `LC_ALL` / `LC_MESSAGES` / `LANG`, defaulting to English:

- English (default)
- Simplified Chinese (`zh_CN`)
- Traditional Chinese (`zh_TW` / `zh_HK`)
- German (`de_*`)
- Korean (`ko_*`)

For debugging, override with `DROPIN_LANG=zh-CN|zh-TW|de|ko|en`. Backend messages from core / manage / helper use the same key set and are translated by the frontend; apt/dnf output stays in its original language.

> The polkit agent caches the locale from login. If the authentication dialog still uses the old language after a system language change, log out and back in, or restart `cutefish-polkit-agent` (or the corresponding KDE/GNOME agent).

## 8. Building and Debugging

Install build dependencies:

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev
```

Build and install a development version:

```sh
cargo build -p dropin -p dropin-helper
./dev-install.sh --default     # install helper / desktop / MIME / polkit, set as default
```

Direct debugging:

```sh
./target/debug/dropin foo.deb
./target/debug/dropin --manage
./target/debug/dropin TestApp-x86_64.AppImage
./target/debug/dropin Zotero-10.0.10_linux-x86_64.tar.xz
DROPIN_AUTO_INSTALL=1 ./target/debug/dropin TestApp-1.2.3_linux-x86_64.tar.xz
cargo run -p dropin-cli -- inspect foo.deb
cargo run -p dropin-cli -- inspect Zotero-10.0.10_linux-x86_64.tar.xz
cargo run -p dropin-cli -- simulate foo.deb
cargo run -p dropin-cli -- list          # apps only
cargo run -p dropin-cli -- list --all    # all packages
cargo run -p dropin-cli -- updates       # available updates
cargo run -p dropin-cli -- preview apt:chromium --purge
```

Tests:

```sh
cargo test -p dropin-core -p dropin-manage
```

## 9. Packaging

Build deb, rpm, and AppImage in one go:

```sh
./packaging/build-all.sh
```

Or build each format separately:

```sh
cargo build --release -p dropin -p dropin-helper --features custom-protocol
./packaging/build-deb.sh        # Debian/Ubuntu
./packaging/build-rpm.sh        # requires rpmbuild
./packaging/build-appimage.sh   # downloads appimagetool when needed
```

- `build-rpm.sh` works on Debian/Ubuntu after installing the `rpm` package; it does not require a Fedora host.
- `build-appimage.sh` packages only Dropin itself; system-level operations still require the helper from deb/rpm.
- `build-all.sh` writes `dist/checksums.txt` and `dist/SHA256SUMS`.

Build outputs:

```text
dist/dropin_0.2.2_amd64.deb
dist/dropin-0.2.2-1.x86_64.rpm
dist/Dropin-0.2.2-x86_64.AppImage
dist/checksums.txt
dist/SHA256SUMS
```

deb installation:

```sh
sudo apt install ./dist/dropin_0.2.2_amd64.deb
```

> Increase the version for real releases.

Package contents:

- `/usr/bin/dropin`
- `/usr/lib/dropin/dropin-helper`
- `/usr/share/applications/dropin.desktop`
- `/usr/share/mime/packages/dropin.xml`
- `/usr/share/polkit-1/actions/io.github.dropin.policy`
- `/etc/xdg/mimeapps.list` (deb only)

## 10. Development Flags

- `DROPIN_DEMO=success|error|launcher`: show the result, error, or launcher dialog directly.
- `DROPIN_AUTO_INSTALL=1`: install automatically after preview.
- `DROPIN_AUTO_LAUNCHER=1`: create a launcher automatically after preview.
- `DROPIN_MANAGE_DEMO=<id>`: open the software manager and the uninstall dialog for the given app.
- `DROPIN_MANAGE_DEMO_PURGE=1`: show "Purge everything" mode with the previous flag.
- `DROPIN_MANAGE_DEMO_REMOVE=1`: run the removal automatically (AppImage only, for end-to-end tests).
- `DROPIN_MANAGE_UPDATES=1`: open the Updates tab after startup.
- `DROPIN_MANAGE_CLEANUP=1`: open the Cleanup tab after startup.
- `DROPIN_MANAGE_BATCH=<id,id>`: preselect apps and open the batch uninstall dialog.
- `DROPIN_MANAGE_DETAILS=<id>`: open the details dialog for the given app.
- `DROPIN_MANAGE_ALL=1`: show all packages by default in the manager.
- `DROPIN_FORCE_NATIVE=1`: force native window decorations.
- `DROPIN_FAKE_CURRENT=<version>` / `DROPIN_FAKE_LATEST=<version>`: debug builds only; override the version comparison to preview the self-update banner.
- `DROPIN_SELF_UPDATE_DRY_RUN=1`: debug builds only; download and verify the update but skip the privileged install.
- `DROPIN_MANAGE_SELF_UPDATE_DEMO=1`: open the self-update dialog automatically after the startup check.
- `DROPIN_HELPER=/path/to/dropin-helper`: override the helper path.
- UI logs are written to stderr with the `[ui]` prefix.

## 11. Known Limitations / Next Steps

- The RPM / Arch install backends are implemented but have not been tested on real Fedora / Arch systems.
- Snap install, update, and uninstall code is implemented but has not been tested on a machine with snapd installed.
- APT/Flatpak update discovery is implemented; a Fedora/Flatpak-only real-world update test is still pending.
- conffile handling is currently a global policy choice, not a per-file conflict dialog.
- No update history yet. Batch removal is executed sequentially, so it is not a single atomic APT transaction.
- An AppImage custom launcher may point to the original source file if the package is not installed.
- "Purge everything" for APT only removes detected common user directories; custom paths may remain.
- The self-update installer covers `.deb` and `.rpm`. AppImage replacement and Flatpak builds are not implemented.
- Tar archive installs are user-level and do not integrate with the system package database. There is no automatic update check for archive applications.
- The GitHub check requires network access and is best-effort; offline startup silently skips the banner.
- The portable AppImage includes only Dropin itself. System-level operations need the helper and polkit policy installed by the deb/rpm package.

## 12. Third-Party Resources

- Icons come from **Font Awesome Free 6.7.2** (CC BY 4.0). Only inline SVG paths are used; no external fonts or scripts are loaded. See `THIRD_PARTY_NOTICES.md` in the repository root.
