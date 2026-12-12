# Dropin v0.2.1

This patch merges the two app-menu entries into one.

## Downloads

- `dropin_0.2.1_amd64.deb` — Debian / Ubuntu / Cutefish
- `dropin-0.2.1-1.x86_64.rpm` — Fedora / openSUSE
- `Dropin-0.2.1-x86_64.AppImage` — portable build
- `checksums.txt` — SHA-256 checksums

## What's changed

- There is now only one launcher, named **Dropin**.
- Opening **Dropin** without a package shows the installed-software manager.
- Opening a `.deb`, `.rpm`, `.AppImage`, or `.pkg.tar.*` still shows the install preview.
- The window title and tabs no longer say **Dropin Apps**.
- Upgrading removes the old `dropin-manager.desktop` entry automatically.

## Upgrading

```sh
# Debian / Ubuntu / Cutefish
sudo apt install ./dropin_0.2.1_amd64.deb

# Fedora
sudo dnf install ./dropin-0.2.1-1.x86_64.rpm
```

After upgrading, the old **Dropin Apps** menu entry disappears. If your desktop menu still shows it until the next login, log out and back in once.
