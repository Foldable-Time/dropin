# Dropin v0.2.2

Dropin can now install application tar archives such as Zotero's
`Zotero-10.0.10_linux-x86_64.tar.xz`.

## Downloads

| Platform | Package |
| :--- | :--- |
| Debian / Ubuntu / Cutefish | [dropin_0.2.2_amd64.deb](https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin_0.2.2_amd64.deb) |
| Fedora / openSUSE | [dropin-0.2.2-1.x86_64.rpm](https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin-0.2.2-1.x86_64.rpm) |
| Portable | [Dropin-0.2.2-x86_64.AppImage](https://github.com/jiehua1995/dropin/releases/download/v0.2.2/Dropin-0.2.2-x86_64.AppImage) |
| Verify downloads | [checksums.txt](https://github.com/jiehua1995/dropin/releases/download/v0.2.2/checksums.txt) |

## What's new

- Support for `.tar.xz`, `.tar.gz`, `.tar.zst`, `.tar.bz2`, `.txz`, `.tgz`,
  `.tzst`, and `.tbz2` application archives.
- Archive previews read the bundled `.desktop` file, icon, name, version,
  architecture, and launcher executable.
- Archives install entirely in user space under `~/.local/opt/<id>` and create
  a launcher in `~/.local/share/applications`.
- No root or polkit prompt is needed for archive installs.
- Installed archives appear in the manager as **Archive**, with details and
  uninstall support. Removal moves the install directory to the desktop trash
  when possible.
- Dropin can be selected as the handler for compressed tar archives.

## Tested with

- `Zotero-10.0.10_linux-x86_64.tar.xz` — preview, install, launcher, icon, and
  executable verified.

## Upgrading

```sh
# Debian / Ubuntu / Cutefish
sudo apt install ./dropin_0.2.2_amd64.deb

# Fedora
sudo dnf install ./dropin-0.2.2-1.x86_64.rpm
```

Archives installed with 0.2.1 or older are not affected. After upgrading,
restart Dropin.
