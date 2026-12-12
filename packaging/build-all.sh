#!/usr/bin/env bash
#
# 构建 v0.2.0 的 release 资产：deb / rpm / AppImage。
# Flatpak 暂不构建，原因见 docs/TECHNICAL.md 的 Flatpak 说明。
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-$(awk -F'"' '/^version = /{print $2; exit}' "$ROOT/Cargo.toml")}"
cd "$ROOT"

cargo build --release -p dropin -p dropin-helper --features custom-protocol
./packaging/build-deb.sh
./packaging/build-rpm.sh
./packaging/build-appimage.sh

DEB="$(find dist -maxdepth 1 -name "dropin_${VERSION}_*.deb" -print -quit)"
RPM="$(find dist -maxdepth 1 -name "dropin-${VERSION}-*.rpm" -print -quit)"
APPIMAGE="$(find dist -maxdepth 1 -name "Dropin-${VERSION}-*.AppImage" -print -quit)"

if [[ -z "$DEB" || -z "$RPM" || -z "$APPIMAGE" ]]; then
	echo "构建产物不完整：deb=$DEB rpm=$RPM appimage=$APPIMAGE" >&2
	exit 1
fi

(
	cd dist
	sha256sum "$(basename "$DEB")" "$(basename "$RPM")" "$(basename "$APPIMAGE")" >checksums.txt
	cp checksums.txt SHA256SUMS
)

echo "release assets:"
ls -lh "$DEB" "$RPM" "$APPIMAGE" dist/checksums.txt dist/SHA256SUMS
echo "Flatpak 未构建：Dropin 需要宿主机的 apt/dpkg/pkexec，Flatpak 沙箱默认无法访问。" >&2
