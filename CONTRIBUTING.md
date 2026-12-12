# Contributing to Dropin

Thanks for taking the time to improve Dropin. This guide covers the development setup, project conventions, and what to include in a pull request.

## Development setup

Install the build dependencies:

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev
```

Build and install a development version:

```sh
cargo build -p dropin -p dropin-helper
./dev-install.sh --default
```

The development installer puts `dropin-helper` in `/usr/local/lib/dropin`, installs the desktop entries and polkit policy, and links `dropin` into `/usr/local/bin`.

## Before opening a pull request

Run the local checks:

```sh
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
```

If you touched the frontend, also run the app and exercise the affected screen:

```sh
./target/debug/dropin --manage
./target/debug/dropin --manage # or use DROPIN_MANAGE_* flags from docs/TECHNICAL.md
```

## Project conventions

- Keep user-facing strings in `app/ui/i18n.js` for every supported language.
- New backend logic that does not require root belongs in `crates/dropin-manage`.
- Root-only operations belong in `crates/dropin-helper`; the Tauri app should only orchestrate.
- Prefer small modules over adding more code to `app/src-tauri/src/main.rs` or `app/ui/app.js`.
- Use `Command` with explicit arguments; never pass user input through a shell.
- Keep the UI usable in both light and dark themes.
- For new UI text, avoid hardcoded English in JavaScript; use the `t()` / `tn()` helpers.

## Pull requests

A good pull request includes:

- A short summary of the user-visible change.
- The reason for the change.
- Manual testing notes (which screens and flows you checked).
- A note about any packaging or permission changes.
- Screenshots for visible UI changes, when possible.

Please avoid unrelated refactors in the same pull request. Small, focused changes are easier to review.

## Reporting bugs

Use the GitHub issue templates. For security issues, follow [SECURITY.md](SECURITY.md) instead of opening a public issue.
