# Dropin v0.1.0

The first release of Dropin: a local Linux package installer with a lightweight installed-software manager.

## Downloads

- `dropin_0.1.0_amd64.deb` — Debian / Ubuntu / Cutefish
- `dropin-0.1.0-1.x86_64.rpm` — Fedora / openSUSE
- `Dropin-0.1.0-x86_64.AppImage` — portable build
- `checksums.txt` — SHA-256 checksums

## Notes

- Installing the `.deb` or `.rpm` adds both **Dropin** and **Dropin Apps** to the app menu.
- The AppImage contains only Dropin itself. System-level install/uninstall still requires the `dropin-helper` and polkit policy from the `.deb` or `.rpm`. User-level AppImage/Flatpak management works without root.
- The RPM package is built, but this release was prepared on Debian and has not been tested on a Fedora machine.
- Snap uninstall is implemented, but the build machine does not have snapd installed, so it has not been tested end-to-end.
