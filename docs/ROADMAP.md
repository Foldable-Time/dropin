# Roadmap

This is a direction document, not a promise of dates. Priorities may change based on feedback and testing.

## Status

| Release | Status | Highlights |
| :--- | :---: | :--- |
| **0.2.x** | ✅ Released | self-update, updates, batch removal, cleanup, single launcher, tar archives |
| **0.1.x** | ✅ Released | installer, installed-software manager, AppImage support |
| **0.3** | 🚧 Planned | icons, accessibility, archive updates, old Snap revisions |
| **0.4** | 💡 Exploring | signed builds, more package sources, RTL support |

## ✅ Shipped in 0.2

- Update management for APT, Flatpak, and Snap
- Application details, sorting, and chunked list rendering
- Batch selection and removal
- Cleanup center: APT autoremove, APT package cache, unused Flatpak runtimes
- Running-application detection before removal
- Single **Dropin** launcher for installer and manager
- Self-update for `.deb` and `.rpm` installations
- Application tar archive installs (`.tar.xz`, `.tar.gz`, `.tar.zst`, `.tar.bz2`, `.tar`)
- Helper capability and ownership checks
- Split update, cleanup, and archive logic into dedicated modules

## 🚧 v0.3

| Area | Work |
| :--- | :--- |
| Performance | lazy icon loading and a persistent disk cache |
| Cleanup | old Snap revisions and old kernel cleanup |
| Archives | update checks for archive applications |
| Accessibility | more keyboard navigation, focus states, and screen-reader labels |
| Portability | manage AppImages that were not installed by Dropin |

## 💡 v0.4

| Area | Work |
| :--- | :--- |
| Releases | manual release automation and signed artifacts |
| Updates | update support for AppImages |
| i18n | more languages and RTL support |
| Metadata | richer package source and repository information |

## 🔭 Long term

- A richer app detail page with AppStream metadata and screenshots
- Optional background update checks
- Distribution packaging for more repositories (PPA, Copr, AUR, OBS)
- A documented plugin or integration surface for desktop environments
