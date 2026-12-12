# Contributing to Dropin

Thanks for taking the time to improve Dropin. This guide covers development setup, project conventions, and what to include in a pull request.

## Quick start

| Step | Command |
| :--- | :--- |
| Install build dependencies | `sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev liblzma-dev` |
| Build | `cargo build -p dropin -p dropin-helper` |
| Install for development | `./dev-install.sh --default` |
| Run the manager | `./target/debug/dropin --manage` |
| Format and test | `cargo fmt --all --check && cargo check --workspace && cargo test --workspace` |

The development installer puts `dropin-helper` in `/usr/local/lib/dropin`, installs the desktop entry and polkit policy, and links `dropin` into `/usr/local/bin`.

## Before opening a pull request

Run the local checks:

```sh
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
```

If you touched the frontend, run the app and exercise the affected screen:

```sh
./target/debug/dropin --manage
# or use a DROPIN_MANAGE_* flag from docs/TECHNICAL.md
```

## Project conventions

| Area | Convention |
| :--- | :--- |
| User-facing text | keep strings in `app/ui/i18n.js` for every supported language |
| Non-root backend logic | put it in `crates/dropin-manage` |
| Root-only operations | put them in `crates/dropin-helper`; the Tauri app only orchestrates |
| Module size | prefer small modules over adding code to `main.rs` or `app.js` |
| Commands | use `Command` with explicit arguments; never pass user input through a shell |
| UI | keep every screen usable in both light and dark themes |
| Translations | use `t()` / `tn()`; avoid hardcoded English in JavaScript |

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
