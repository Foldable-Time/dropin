# Dropin v0.1.0

Dropin 的第一个版本：本地软件包安装器 + 轻量“已安装软件”管理器。

## 下载

- `dropin_0.1.0_amd64.deb` — Debian / Ubuntu / Cutefish
- `dropin-0.1.0-1.x86_64.rpm` — Fedora / openSUSE
- `Dropin-0.1.0-x86_64.AppImage` — 便携版
- `SHA256SUMS` — 校验和

## 说明

- 安装 `.deb` / `.rpm` 后会同时提供“Dropin”和“软件管理”两个菜单入口。
- AppImage 只包含 Dropin 本体；系统级安装 / 卸载仍需要 deb 或 rpm 安装的 `dropin-helper` 和 polkit policy。用户级 AppImage / Flatpak 管理不需要 root。
- Flatpak 版本暂未发布：Dropin 需要调用宿主机的 `apt` / `dpkg` / `pkexec`，Flatpak 沙箱默认无法访问这些接口。后续需要单独做 host-spawn 改造。
- RPM 包已构建，但本机是 Debian，未在 Fedora 真机验证。
- Snap 卸载代码已完成，但本机未安装 snapd，未做真机验证。
