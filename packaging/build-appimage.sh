#!/usr/bin/env bash
#
# 构建便携式 AppImage。
#
# AppImage 只包含 Dropin 本体；系统级安装/卸载仍然需要 deb/rpm 安装的
# dropin-helper 和 polkit policy。用户级 AppImage / Flatpak 管理不需要 root。
#
#   ./packaging/build-appimage.sh
#   APPIMAGETOOL=/path/to/appimagetool ./packaging/build-appimage.sh
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-$(awk -F'"' '/^version = /{print $2; exit}' "$ROOT/Cargo.toml")}"
APP_ARCH="$(uname -m)"
DEB_ARCH="$(dpkg --print-architecture 2>/dev/null || echo "$APP_ARCH")"
case "$APP_ARCH" in
x86_64 | amd64) APP_ARCH=x86_64 ;;
aarch64 | arm64) APP_ARCH=aarch64 ;;
esac

TOOL="${APPIMAGETOOL:-}"
if [[ -z "$TOOL" ]]; then
	TOOL="$(command -v appimagetool || true)"
fi
if [[ -z "$TOOL" ]]; then
	TOOL="$ROOT/dist/.appimagetool-${APP_ARCH}.AppImage"
fi
if [[ ! -x "$TOOL" ]]; then
	mkdir -p "$ROOT/dist"
	echo "下载 appimagetool ($APP_ARCH)..." >&2
	curl -L --fail --max-time 180 \
		-o "$TOOL" \
		"https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${APP_ARCH}.AppImage"
	chmod +x "$TOOL"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APPDIR="$WORK/AppDir"
mkdir -p "$APPDIR/usr/bin"

if [[ -x "$ROOT/target/release/dropin" ]]; then
	install -Dm755 "$ROOT/target/release/dropin" "$APPDIR/usr/bin/dropin"
elif [[ -f "$ROOT/dist/dropin_${VERSION}_${DEB_ARCH}.deb" ]]; then
	dpkg-deb -x "$ROOT/dist/dropin_${VERSION}_${DEB_ARCH}.deb" "$WORK/deb"
	install -Dm755 "$WORK/deb/usr/bin/dropin" "$APPDIR/usr/bin/dropin"
else
	echo "先构建 release 二进制，或准备 dist/dropin_${VERSION}_${DEB_ARCH}.deb" >&2
	exit 1
fi

install -Dm644 "$ROOT/assets/icon.png" "$APPDIR/dropin.png"
install -Dm644 "$ROOT/assets/icon.png" \
	"$APPDIR/usr/share/icons/hicolor/512x512/apps/io.github.dropin.dropin.png"

cat >"$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/dropin" "$@"
EOF
chmod +x "$APPDIR/AppRun"

cat >"$APPDIR/dropin.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Dropin
Comment=Install and manage Linux software
Exec=dropin
Icon=dropin
Terminal=false
Categories=System;PackageManager;
Keywords=deb;rpm;appimage;flatpak;snap;uninstall;
X-AppImage-Version=$VERSION
EOF

mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/Dropin-${VERSION}-${APP_ARCH}.AppImage"
ARCH="$APP_ARCH" "$TOOL" --no-appstream "$APPDIR" "$OUT"
chmod +x "$OUT"
echo "built: $OUT"
echo "note: system package operations still require the dropin-helper from the deb/rpm package" >&2
