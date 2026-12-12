#!/usr/bin/env bash
#
# 把 release 构建打成可安装的 .deb。
#   ./packaging/build-deb.sh
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-0.1.0}"
ARCH="$(dpkg --print-architecture)"
DIST="$ROOT/dist"
BIN="$ROOT/target/release/dropin"
HELPER="$ROOT/target/release/dropin-helper"

if [[ ! -x "$BIN" || ! -x "$HELPER" ]]; then
	echo "先构建 release：cargo build --release -p dropin -p dropin-helper --features custom-protocol" >&2
	exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

install -Dm755 "$BIN" "$STAGE/usr/bin/dropin"
install -Dm755 "$HELPER" "$STAGE/usr/lib/dropin/dropin-helper"
install -Dm644 "$ROOT/data/dropin.desktop" "$STAGE/usr/share/applications/dropin.desktop"
install -Dm644 "$ROOT/data/dropin-manager.desktop" "$STAGE/usr/share/applications/dropin-manager.desktop"
install -Dm644 "$ROOT/data/dropin.xml" "$STAGE/usr/share/mime/packages/dropin.xml"
install -Dm644 "$ROOT/data/io.github.dropin.policy" \
	"$STAGE/usr/share/polkit-1/actions/io.github.dropin.policy"
install -Dm644 "$ROOT/THIRD_PARTY_NOTICES.md" "$STAGE/usr/share/doc/dropin/copyright"
install -Dm644 "$ROOT/README.md" "$STAGE/usr/share/doc/dropin/README.md"
install -Dm644 "$ROOT/docs/TECHNICAL.md" "$STAGE/usr/share/doc/dropin/TECHNICAL.md"
install -Dm644 "$ROOT/docs/RELEASE_NOTES_v0.1.0.md" "$STAGE/usr/share/doc/dropin/RELEASE_NOTES.md"
install -Dm644 "$ROOT/app/src-tauri/icons/icon.png" \
	"$STAGE/usr/share/icons/hicolor/512x512/apps/io.github.dropin.dropin.png"

# 系统级默认打开方式；用户自己的 ~/.config/mimeapps.list 仍然优先。
install -Dm644 "$ROOT/packaging/mimeapps.list" "$STAGE/etc/xdg/mimeapps.list"

install -Dm755 "$ROOT/packaging/postinst" "$STAGE/DEBIAN/postinst"
install -Dm755 "$ROOT/packaging/postrm" "$STAGE/DEBIAN/postrm"

# 用 dpkg-shlibdeps 计算真实运行依赖。
WORK="$STAGE/.shlibdeps"
mkdir -p "$WORK/debian"
cat >"$WORK/debian/control" <<'EOF'
Source: dropin
Section: admin
Priority: optional
Maintainer: Dropin contributors <dropin@localhost>
Build-Depends: debhelper-compat (= 13)
Package: dropin
Architecture: any
Depends: ${shlibs:Depends}, ${misc:Depends}
Description: placeholder
EOF
DEPS="$(
	cd "$WORK"
	dpkg-shlibdeps -O \
		-e "$STAGE/usr/bin/dropin" \
		-e "$STAGE/usr/lib/dropin/dropin-helper" 2>/dev/null |
		sed -n 's/^shlibs:Depends=//p'
)"
rm -rf "$WORK"

if [[ -z "$DEPS" ]]; then
	echo "无法计算依赖（dpkg-shlibdeps）" >&2
	exit 1
fi

SIZE="$(du -sk "$STAGE/usr" | cut -f1)"
chmod 0755 "$STAGE"

cat >"$STAGE/DEBIAN/control" <<EOF
Package: dropin
Version: $VERSION
Architecture: $ARCH
Installed-Size: $SIZE
Maintainer: Dropin contributors <dropin@localhost>
Depends: $DEPS
Suggests: cutefish-polkit-agent | polkit-kde-agent-1 | polkit-gnome | mate-polkit | lxpolkit
Section: admin
Priority: optional
Homepage: https://example.invalid/dropin
Description: universal installer and software manager for Linux
 Dropin installs local .deb, .rpm, AppImage and Arch packages. Debian and RPM
 packages are resolved through the system package manager; AppImages are
 installed per-user with an automatically generated launcher. It also lists
 installed software from APT, Flatpak, Snap and AppImage and can uninstall it,
 optionally purging configuration and user data.
EOF

mkdir -p "$DIST"
OUT="$DIST/dropin_${VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT" >/dev/null
echo "built: $OUT"
echo "depends: $DEPS"
