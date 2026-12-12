<p align="center">
  <img src="assets/icon.png" width="112" alt="Dropin-Symbol">
</p>

<h1 align="center">Dropin</h1>

<p align="center">
  Ein moderner Linux-Paketinstaller und eine schlanke Verwaltung für installierte Software.
</p>

<p align="center">
  <a href="https://github.com/jiehua1995/dropin/releases">
    <img alt="Release" src="https://img.shields.io/github/v/release/jiehua1995/dropin?style=flat-square&color=3584e4">
  </a>
  <a href="https://github.com/jiehua1995/dropin/blob/main/LICENSE">
    <img alt="License" src="https://img.shields.io/github/license/jiehua1995/dropin?style=flat-square">
  </a>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Linux-2ea44f?style=flat-square">
  <img alt="Desktop" src="https://img.shields.io/badge/desktop-Cutefish-4f9cf7?style=flat-square">
  <img alt="Packages" src="https://img.shields.io/badge/packages-deb%20%7C%20rpm%20%7C%20AppImage-2ea44f?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white">
  <img alt="Tauri" src="https://img.shields.io/badge/Tauri-24C8DB?style=flat-square&logo=tauri&logoColor=white">
  <img alt="Stars" src="https://img.shields.io/github/stars/jiehua1995/dropin?style=flat-square">
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <b>Deutsch</b> ·
  <a href="README.ko.md">한국어</a>
</p>

## ✨ Warum Dropin?

Dropin ist ein kleiner Paketmanager mit nativem Desktop-Gefühl — besonders für Cutefish. Er installiert lokale Pakete, hält Software aktuell und deinstalliert Software aus den Quellen, die du bereits nutzt, ganz ohne Store.

- 📦 **Lokale Pakete installieren** — `.deb`, `.rpm`, `.AppImage`, `.pkg.tar.*`, `.tar.*`
- 🔄 **Software aktuell halten** — Aktualisierungen von APT, Flatpak und Snap prüfen und installieren
- 🧹 **Überall deinstallieren** — APT/dpkg, Flatpak, Snap, AppImage
- 🧺 **Stapel-Deinstallation** — mehrere Apps auswählen und gemeinsam entfernen
- 🧽 **Systembereinigung** — ungenutzte Abhängigkeiten, Paket-Cache und Flatpak-Runtimes entfernen
- ⬆️ **Selbstaktualisierung** — erkennt neue Dropin-Releases und installiert sie
- 🛡️ **Standardmäßig sicher** — geschützte Systempakete und Abhängigkeitsvorschau
- 🧼 **Einstellungen behalten oder vollständig entfernen** — du entscheidest über Konfiguration und Benutzerdaten
- 🔎 **Suchen und filtern** — standardmäßig Apps, optional alle Pakete
- 🖥️ **Nativer Cutefish-Look** — folgt Hell-/Dunkelmodus und Akzentfarbe
- 🌍 **Mehrsprachige Oberfläche** — Englisch, vereinfachtes/traditionelles Chinesisch, Deutsch, Koreanisch

<p align="center">
  <img src="assets/screenshot-manager.png" alt="Dropin-Verwaltung installierter Software" width="720">
</p>

## 🚀 Installation

### Debian / Ubuntu / Cutefish (`.deb`)

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin_0.2.2_amd64.deb
sudo apt install ./dropin_0.2.2_amd64.deb
```

### Fedora / openSUSE (`.rpm`)

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/dropin-0.2.2-1.x86_64.rpm
sudo dnf install ./dropin-0.2.2-1.x86_64.rpm
# openSUSE: sudo zypper install ./dropin-0.2.2-1.x86_64.rpm
```

### AppImage (portabel)

```sh
wget https://github.com/jiehua1995/dropin/releases/download/v0.2.2/Dropin-0.2.2-x86_64.AppImage
chmod +x ./Dropin-0.2.2-x86_64.AppImage
./Dropin-0.2.2-x86_64.AppImage
```

> Das AppImage enthält nur Dropin selbst. Systemweite Installation/Deinstallation benötigt weiterhin den `dropin-helper` und die polkit-Policy aus dem `.deb` oder `.rpm`. Benutzerbezogene AppImage-/Flatpak-Verwaltung funktioniert ohne root.

### Aus dem Quellcode

```sh
git clone https://github.com/jiehua1995/dropin.git
cd dropin

sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev

cargo build -p dropin -p dropin-helper
./dev-install.sh --default
```

## 🧑‍💻 Verwendung

### Paket installieren

- Doppelklicke eine `.deb`-, `.rpm`-, `.AppImage`-, `.pkg.tar.*`- oder `.tar.*`-Datei
- Oder öffne Dropin und wähle eine Datei
- Oder ziehe die Datei in das Fenster

Prüfe Abhängigkeiten und Konfigurationsoptionen und klicke dann auf **Installieren**.

### tar-Archiv installieren

Dropin installiert auch Anwendungsarchive wie `Zotero-10.0.10_linux-x86_64.tar.xz`. Es liest den enthaltenen Desktop-Eintrag und das Icon, entpackt nach `~/.local/opt` und erstellt einen Starter – ohne Root-Rechte.

<p align="center">
  <img src="assets/screenshot-archive.png" alt="tar-Archiv mit Dropin installieren" width="720">
</p>

### Installierte Software verwalten

Öffne **Dropin** im Anwendungsmenü oder führe aus:

```sh
dropin
```

Standardmäßig listet Dropin mit Desktop-Einträgen. Aktiviere **Alle Pakete anzeigen**, um Bibliotheken, CLI-Tools und Kernel zu verwalten.

Unterstützte Quellen:

- 🟠 APT / dpkg
- 🔵 Flatpak (systemweit und benutzerbezogen)
- 🟣 Snap
- 🟢 Von Dropin installierte AppImages
- 🟤 Von Dropin installierte Archive

### Software aktualisieren

Öffne den Tab **Aktualisierungen**, um verfügbare APT-, Flatpak- und Snap-Updates zu sehen. Aktualisiere einzelne Apps oder nutze **Alle aktualisieren**.

### Deinstallieren

Klicke rechts neben einer App auf **Deinstallieren**:

- **Einstellungen behalten** — App entfernen, Konfiguration und Benutzerdaten behalten
- **Vollständig entfernen** — zusätzlich Systemkonfiguration und optionale Benutzerdaten löschen

<p align="center">
  <img src="assets/screenshot-uninstall.png" alt="Dropin-Deinstallationsdialog" width="620">
</p>

Systemkritische Pakete, zentrale Desktop-Komponenten und Dropin selbst sind als **Geschützt** markiert und können nicht über die Oberfläche entfernt werden. Dropin warnt, wenn eine App zu laufen scheint, und verschiebt AppImage-Dateien nach Möglichkeit in den Papierkorb.

### Stapel-Deinstallation

Aktiviere die Kontrollkästchen links neben mehreren Apps und wähle **Ausgewählte deinstallieren**. Dropin zeigt die kombinierten Abhängigkeitsauswirkungen und entfernt die Apps nacheinander mit Fortschritt und gemeinsamem Protokoll.

### System bereinigen

Öffne den Tab **Aufräumen**:

- ungenutzte APT-Abhängigkeiten und ihre Größe
- Größe des APT-Paket-Caches
- ungenutzte Flatpak-Runtimes

Jede Aktion hat eine eigene Schaltfläche und ein eigenes Protokoll.

<p align="center">
  <img src="assets/screenshot-cleanup.png" alt="Dropin-Systembereinigung" width="720">
</p>

### Dropin aktualisieren

Beim Öffnen der Verwaltung prüft Dropin, ob auf GitHub eine neuere Version verfügbar ist. Falls ja, zeigt ein Banner die Version und **Dropin aktualisieren** an. Die `.deb`- und `.rpm`-Builds laden das passende Paket von GitHub, prüfen die SHA-256-Prüfsumme, installieren es über polkit und bitten um einen Neustart. AppImage-Nutzer werden zur Release-Seite geführt.

<p align="center">
  <img src="assets/screenshot-self-update.png" alt="Dropin-Update verfügbar" width="720">
</p>

## 🌍 Sprachen

Die App folgt der Systemsprache:

- English
- 简体中文 (vereinfachtes Chinesisch)
- 繁體中文 (traditionelles Chinesisch)
- Deutsch
- 한국어 (Koreanisch)

Mit `DROPIN_LANG=zh-CN|zh-TW|de|ko|en` lässt sich die Sprache überschreiben.

## 📖 Dokumentation

- Technische Details, Build, Packaging, Debugging und Einschränkungen: [docs/TECHNICAL.md](docs/TECHNICAL.md)
- Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- Release Notes: [docs/RELEASE_NOTES_v0.2.2.md](docs/RELEASE_NOTES_v0.2.2.md)
- Mitwirken: [CONTRIBUTING.md](CONTRIBUTING.md)
- Sicherheitsrichtlinie: [SECURITY.md](SECURITY.md)
- Hinweise zu Drittanbieter-Ressourcen: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## 🤝 Mitwirken

Issues und Pull Requests sind willkommen. Entwicklungs- und Packaging-Hinweise stehen in [docs/TECHNICAL.md](docs/TECHNICAL.md).

## 📄 Lizenz

MIT
