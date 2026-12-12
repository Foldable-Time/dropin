# Dropin v0.2.0

Dropin now manages updates, batches, cleanup, and its own releases.

## Downloads

- `dropin_0.2.0_amd64.deb` — Debian / Ubuntu / Cutefish
- `dropin-0.2.0-1.x86_64.rpm` — Fedora / openSUSE
- `Dropin-0.2.0-x86_64.AppImage` — portable build
- `checksums.txt` — SHA-256 checksums

## What's new

- **Self-update check** — Dropin compares its version with the latest GitHub release and offers to download and install the matching package.
- **Updates tab** — review and install updates from APT, Flatpak (system and user), and Snap.
- **Batch uninstall** — select multiple apps, preview the combined dependency impact, and remove them one by one.
- **Cleanup tab** — remove unused APT dependencies, clear the APT package cache, and remove unused Flatpak runtimes.
- **Running-app warning** — Dropin warns when an app appears to be running before removal.
- **AppImage trash** — Dropin moves AppImage files to the desktop trash when possible.
- **Details, sorting, chunked lists, and custom dropdowns** for a faster manager.
- **Helper capability and ownership checks** before privileged actions.

## Upgrading

```sh
# Debian / Ubuntu / Cutefish
sudo apt install ./dropin_0.2.0_amd64.deb

# Fedora
sudo dnf install ./dropin-0.2.0-1.x86_64.rpm
```

Existing settings are kept. After upgrading, restart Dropin.

## Notes

- The self-update installer supports `.deb` and `.rpm` installations. AppImage users are taken to the release page.
- Installing the `.deb` or `.rpm` adds both **Dropin** and **Dropin Apps** to the app menu.
- The AppImage contains only Dropin itself. System-level install/uninstall still requires the `dropin-helper` and polkit policy from the `.deb` or `.rpm`.
- Snap uninstall is implemented, but the build machine does not have snapd installed, so it has not been tested end-to-end.
