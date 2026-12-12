#!/usr/bin/env bash
#
# 构建 RPM 包。可以在 Debian/Ubuntu 上构建，不要求宿主是 Fedora。
#   sudo apt install rpm        # Debian/Ubuntu: 提供 rpmbuild
#   sudo dnf install rpm-build  # Fedora
#
# 如果已经有 release 二进制，会直接使用；否则从
# dist/dropin_<version>_<arch>.deb 里提取。
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-$(awk -F'"' '/^version = /{print $2; exit}' "$ROOT/Cargo.toml")}"
RPMBUILD="${RPMBUILD:-rpmbuild}"
RPM_ARCH="$(uname -m)"
case "$RPM_ARCH" in
amd64) RPM_ARCH=x86_64 ;;
arm64) RPM_ARCH=aarch64 ;;
esac
DEB_ARCH="$(dpkg --print-architecture 2>/dev/null || echo "$RPM_ARCH")"

if ! command -v "$RPMBUILD" >/dev/null 2>&1; then
	echo "找不到 rpmbuild。Debian/Ubuntu: sudo apt install rpm；Fedora: sudo dnf install rpm-build" >&2
	exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK"/{BUILD,RPMS,SOURCES,SPECS,SRPMS,BUILDROOT}
PAYLOAD="$WORK/payload"

if [[ -x "$ROOT/target/release/dropin" && -x "$ROOT/target/release/dropin-helper" ]]; then
	install -Dm755 "$ROOT/target/release/dropin" "$PAYLOAD/usr/bin/dropin"
	install -Dm755 "$ROOT/target/release/dropin-helper" "$PAYLOAD/usr/lib/dropin/dropin-helper"
elif [[ -f "$ROOT/dist/dropin_${VERSION}_${DEB_ARCH}.deb" ]]; then
	dpkg-deb -x "$ROOT/dist/dropin_${VERSION}_${DEB_ARCH}.deb" "$PAYLOAD"
else
	echo "先构建 release 二进制，或准备 dist/dropin_${VERSION}_${DEB_ARCH}.deb" >&2
	exit 1
fi

# RPM 不接管 /etc/xdg/mimeapps.list，避免和发行版默认关联冲突。
rm -f "$PAYLOAD/etc/xdg/mimeapps.list"
rm -rf "$PAYLOAD/usr/share/doc/dropin"

install -Dm644 "$ROOT/data/dropin.desktop" "$PAYLOAD/usr/share/applications/dropin.desktop"
install -Dm644 "$ROOT/data/dropin-manager.desktop" "$PAYLOAD/usr/share/applications/dropin-manager.desktop"
install -Dm644 "$ROOT/data/dropin.xml" "$PAYLOAD/usr/share/mime/packages/dropin.xml"
install -Dm644 "$ROOT/data/io.github.dropin.policy" "$PAYLOAD/usr/share/polkit-1/actions/io.github.dropin.policy"
install -Dm644 "$ROOT/app/src-tauri/icons/icon.png" \
	"$PAYLOAD/usr/share/icons/hicolor/512x512/apps/io.github.dropin.dropin.png"
mkdir -p "$PAYLOAD/usr/share/doc/dropin"
cp "$ROOT/README.md" "$ROOT/LICENSE" "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT/docs/TECHNICAL.md" \
	"$PAYLOAD/usr/share/doc/dropin/"
cp "$ROOT/docs/RELEASE_NOTES_v0.2.0.md" "$PAYLOAD/usr/share/doc/dropin/RELEASE_NOTES.md"

cp -a "$PAYLOAD" "$WORK/SOURCES/payload"
cp "$ROOT/README.md" "$ROOT/LICENSE" "$ROOT/THIRD_PARTY_NOTICES.md" "$ROOT/docs/TECHNICAL.md" \
	"$WORK/SOURCES/"
cp "$ROOT/docs/RELEASE_NOTES_v0.2.0.md" "$WORK/SOURCES/RELEASE_NOTES.md"
sed "s/^Version:.*/Version:        $VERSION/" "$ROOT/packaging/dropin.spec" \
	>"$WORK/SPECS/dropin.spec"

"$RPMBUILD" --define "_topdir $WORK" -bb "$WORK/SPECS/dropin.spec"

RPM_FILE="$(find "$WORK/RPMS" -name '*.rpm' -print -quit)"
if [[ -z "$RPM_FILE" ]]; then
	echo "RPM 构建失败：没有生成文件" >&2
	exit 1
fi
mkdir -p "$ROOT/dist"
install -Dm644 "$RPM_FILE" "$ROOT/dist/$(basename "$RPM_FILE")"
echo "built: $ROOT/dist/$(basename "$RPM_FILE")"
