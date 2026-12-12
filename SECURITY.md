# Security Policy

Dropin runs a privileged helper through `pkexec`, so security reports are taken seriously.

## Supported versions

| Version | Security fixes |
| :--- | :---: |
| `0.2.x` (latest) | ✅ |
| `main` branch | ✅ |
| `0.1.x` and older | ❌ |

## Reporting a vulnerability

Please do **not** open a public issue for a security problem.

Use GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Include a description, reproduction steps, affected version, and any relevant logs.

If private reporting is unavailable, contact the maintainer through the GitHub profile linked in the repository and ask for a private channel.

## Scope

| Area | Examples |
| :--- | :--- |
| Privilege boundary | helper argument injection, pkexec bypass |
| Local IPC | socket ownership, path validation, event spoofing |
| polkit | policy matching and action scope |
| Filesystem | unsafe deletion, symlink following, path traversal |
| Input handling | command injection through package names, desktop entries, or archive metadata |
| Releases | artifact or checksum integrity |

## Good practices for users

- Install Dropin from the official GitHub Releases or build it from source.
- Verify `checksums.txt` before installing a downloaded package.
- Keep `dropin-helper` up to date with the rest of Dropin.
- Be careful when removing protected or system-essential packages; Dropin blocks the ones it knows about, but every system is different.
- Only install archives, AppImages, or local packages from sources you trust.
