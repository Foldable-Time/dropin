# Security Policy

Dropin runs a privileged helper through `pkexec`, so security reports are taken seriously.

## Supported versions

Security fixes are applied to the latest release and the `main` branch.

## Reporting a vulnerability

Please do **not** open a public issue for a security problem.

Use GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Include a description, reproduction steps, affected version, and any relevant logs.

If private reporting is unavailable, contact the maintainer through the GitHub profile linked in the repository and ask for a private channel.

## Scope

Relevant areas include:

- privilege escalation or helper argument injection
- socket ownership or path validation
- polkit policy matching
- unsafe file deletion or symlink following
- command injection through package names, desktop entries, or AppImage metadata
- release artifact or checksum integrity

## Good practices for users

- Install Dropin from the official GitHub Releases or build it from source.
- Verify `checksums.txt` before installing a downloaded package.
- Keep `dropin-helper` up to date with the rest of Dropin.
- Be careful when removing protected or system-essential packages; Dropin blocks the ones it knows about, but every system is different.
