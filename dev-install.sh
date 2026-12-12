#!/usr/bin/env bash
#
# 开发环境安装脚本：
#   * 把 dropin-helper 装到 /usr/local/lib/dropin（pkexec 要求程序由 root 拥有）
#   * 注册 .desktop、图标，并让 dropin 出现在 PATH 里
#
# 用法：
#   ./dev-install.sh            # 安装/更新
#   ./dev-install.sh --default  # 同时把 .deb 的默认打开方式设为 Dropin
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HELPER="$ROOT/target/debug/dropin-helper"
APP="$ROOT/target/debug/dropin"
DESKTOP="$ROOT/data/dropin.desktop"
MIME="$ROOT/data/dropin.xml"
POLICY="$ROOT/data/io.github.dropin.policy"
ICON="$ROOT/app/src-tauri/icons/icon.png"

if [[ ! -x "$HELPER" || ! -x "$APP" ]]; then
	echo "先构建：cargo build -p dropin -p dropin-helper" >&2
	exit 1
fi

as_root() {
	if [[ "$(id -u)" -eq 0 ]]; then
		"$@"
	else
		pkexec --disable-internal-agent "$@"
	fi
}

as_root /bin/bash -c '
set -e
install -Dm755 "$1" /usr/local/lib/dropin/dropin-helper
install -Dm644 "$2" /usr/share/applications/dropin.desktop
rm -f /usr/share/applications/dropin-manager.desktop
install -Dm644 "$3" /usr/share/mime/packages/dropin.xml
sed -e "s|/usr/lib/dropin/dropin-helper|/usr/local/lib/dropin/dropin-helper|" \
	-e "s|io.github.dropin.install|io.github.dropin.install.dev|" \
	"$4" >/tmp/dropin-dev.policy
install -Dm644 /tmp/dropin-dev.policy /usr/share/polkit-1/actions/io.github.dropin.dev.policy
rm -f /tmp/dropin-dev.policy
install -Dm644 "$5" /usr/share/icons/hicolor/512x512/apps/io.github.dropin.dropin.png
ln -sfn "$6" /usr/local/bin/dropin
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
update-mime-database /usr/share/mime >/dev/null 2>&1 || true
gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
' _ "$HELPER" "$DESKTOP" "$MIME" "$POLICY" "$ICON" "$APP"

echo "已安装 dropin-helper 与桌面入口。"

if [[ "${1:-}" == "--default" ]]; then
	for mime in \
		application/vnd.debian.binary-package \
		application/x-rpm \
		application/vnd.appimage \
		application/x-iso9660-appimage \
		application/x-appimage \
		application/x-arch-package \
		application/x-compressed-tar \
		application/x-xz-compressed-tar \
		application/x-bzip2-compressed-tar \
		application/x-zstd-compressed-tar \
		application/x-tar; do
		xdg-mime default dropin.desktop "$mime"
	done
	echo "已把 Linux 软件包默认交给 Dropin 打开。"
fi
