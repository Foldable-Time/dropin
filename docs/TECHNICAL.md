# Dropin 技术文档

本文档面向开发和维护，记录 Dropin 的内部结构、安装 / 卸载流程、安全边界和打包方式。普通使用说明见仓库根目录的 [README](../README.md)。

## 1. 项目结构

```
crates/dropin-core      格式识别 + 元数据提取（纯 Rust，无 UI、无 root）
crates/dropin-manage    已安装软件枚举、卸载模拟、图标与用户数据清理
crates/dropin-helper    唯一以 root 运行的进程
crates/dropin-cli       dropinctl，命令行调试工具
app/src-tauri           Tauri 壳：命令、提权、事件、主题、AppImage / launcher
app/ui                  前端（原生 HTML/CSS/JS，无需 Node）
data/                   desktop、MIME、polkit policy
packaging/              deb / rpm / AppImage 打包脚本
docs/                   开发文档和 release notes
assets/                 README 图标等发布素材
```

职责边界：

- `dropin-core` 只读文件、解析包格式，不调用包管理器，不需要 root。
- `dropin-manage` 只读取已安装状态、模拟卸载、清理用户目录；需要 root 的操作全部交给 helper。
- `dropin-helper` 是唯一以 root 身份运行的二进制，通过 `pkexec` 启动，用 Unix socket 向界面发送 NDJSON 事件。
- `app/src-tauri` 负责编排流程、创建 socket、转发事件、探测主题和窗口装饰。
- `app/ui` 是纯前端，不使用 Node 构建。

## 2. 支持的格式与渠道

### 安装

| 格式 | 元数据 | 安装方式 |
|---|---|---|
| deb | `ar` + `tar`（纯 Rust） | `apt-get install ./x.deb` |
| AppImage | ELF + SquashFS（`backhand`，不执行包内代码） | 复制到 `~/.local/bin` + 生成 launcher |
| rpm | `rpm -qp` / `rpm --checksig` | `dnf` / `zypper` / `rpm` |
| Arch | `pacman -Qip` | `pacman -U` |

- Debian / Ubuntu 先用 `apt-get -s` 模拟依赖，再执行安装。
- rpm 优先 `dnf`，其次 `zypper`，最后 `rpm -Uvh`。
- AppImage 完全在用户态安装，不调用 helper。

### 管理 / 卸载

| 来源 | 枚举方式 | 根权限 |
|---|---|---|
| APT / dpkg | `dpkg-query` + `/var/lib/dpkg/info/*.list` 中的 `.desktop` | 是 |
| Flatpak system | `flatpak list --app` | 是 |
| Flatpak user | `flatpak list --app` | 否 |
| Snap | `snap list` | 是 |
| AppImage | `~/.local/share/applications` 中 `X-Dropin-Installed=true` 的条目 | 否 |

## 3. 已安装软件管理器

### 3.1 列表范围

默认只列出有可见 `.desktop` 入口的 APT 应用、所有 Flatpak / Snap 应用，以及 Dropin 安装的 AppImage。

打开“显示全部软件包”后，会额外列出没有桌面入口的 APT 包和 Snap base，包括库、字体、内核等。

前端支持：

- 来源筛选：All / APT / Flatpak / Snap / AppImage
- 搜索：应用名、包名、描述、desktop ID、来源、section
- 默认按名称排序

### 3.2 APT 应用映射

1. `dpkg-query -W` 读取所有已安装二进制包的版本、大小、优先级、Essential 等字段。
2. 扫描 `/var/lib/dpkg/info/*.list`，找出每个包安装的 `.desktop` 文件。
3. 只保留 `Type=Application`、非 `NoDisplay` / `Hidden`、且 `OnlyShowIn` 匹配当前桌面的条目。
4. 同一个包有多个 `.desktop` 时，用名称 / 包名 / 摘要匹配度选一个主入口。
5. 没有可见桌面入口的包只在“显示全部软件包”中出现。

### 3.3 图标解析

- 图标名称会被解析为 data URL，前端 `<img>` 直接显示。
- 索引会扫描 `/usr/share/icons`、`~/.local/share/icons`、Flatpak / Snap 导出目录和 `/usr/share/pixmaps`。
- 支持 PNG / SVG / JPEG / WebP；XPM 跳过并使用字母占位。
- 图标主题里大量使用符号链接，索引允许链接到文件，但不递归链接目录。
- 索引按进程缓存，刷新列表时可使缓存失效。

### 3.4 受保护项

以下包会显示锁标志，卸载按钮禁用：

- `Essential: yes`
- `Priority: required` 或 `important`
- Cutefish 核心组件：`cutefish-core`、`cutefish-compositor`、`cutefish-desktop`、`cutefish-toolkit`、`cutefish-framework`
- Dropin 自身：`dropin`、`dropin-manager`、`dropin-helper`
- Snap 的 `snapd`、`bare`、`core*`

### 3.5 卸载流程

1. 前端打开卸载弹窗，调用 `preview_removal`。
2. APT 运行 `apt-get remove -s` 或 `apt-get purge -s`，解析 `Remv` / `Purg` 行。
3. 如果会连带移除其他包，弹窗里列出这些包。
4. 用户选择“保留设置”或“彻底清除”。
5. 需要 root 的渠道通过 `pkexec` 启动 helper；用户态渠道直接执行。
6. helper 通过 socket 发送 `started` / `progress` / `log` / `done` / `error` 事件。
7. 卸载成功后，用户态进程按需清理用户数据，前端刷新列表。

卸载语义：

| 来源 | 保留设置 | 彻底清除 |
|---|---|---|
| APT | `apt-get remove`，保留 `/etc` conffile | `apt-get purge`，可选 `apt autoremove` |
| Flatpak | 卸载应用，保留 `~/.var/app/<id>` | 额外删除当前用户的数据目录 |
| Snap | `snap remove` | `snap remove --purge`，并清理 `~/snap/<name>` |
| AppImage | 删除 launcher / 图标 / 可执行文件 | 额外删除 `~/.config`、`~/.cache` 等已知目录 |

### 3.6 用户数据清理

- 只考虑 `$HOME` 下固定基础目录中的路径：`.config`、`.local`、`.cache`、`.var`、`snap`。
- 只删除 `$HOME/<base>/<name>` 这一层，不会删除 `~/.config` 等基础目录本身。
- 不跟随符号链接；遇到符号链接只删除链接本身。
- 删除前校验路径必须是绝对路径、位于 `$HOME` 下、且不包含 `..`。
- APT 包的用户目录通过包名、desktop ID、Exec 文件名等候选推导；自定义路径仍可能残留。

## 4. 安全

- **polkit**：`pkexec` 通过 `org.freedesktop.policykit.exec.path` 注解匹配自定义 action，认证框显示 Dropin 的说明和图标。
- **socket**：helper 只接受位于调用者 `XDG_RUNTIME_DIR` 下、所有者为调用者的 socket。
- **参数校验**：helper 对 APT 包名、Flatpak app ID、Snap 名称做字符白名单校验，并确认目标确实已安装。
- **签名**：
  - rpm：调用 `rpm --checksig`，失败或缺公钥时给出警告。
  - deb：如果系统装了 `debsig-verify` 则调用，失败时警告（Debian 本地包本身通常不带签名）。
  - AppImage：明确提示“不经过系统包管理器校验”。
- **conffile**：安装预览页可以选择“保留现有配置 / 使用软件包的新配置”，对应 `--force-confold` / `--force-confnew`。

## 5. 窗口装饰与主题

### 5.1 窗口装饰

- **Cutefish**：自绘标题栏，红黄绿三色按钮，图标常显。
- **GNOME / KDE（Plasma）**：窗口创建时直接使用系统原生装饰，标题栏和按钮完全交给桌面主题。
- 按钮的左右位置和顺序读取 GTK / GNOME / KDE 的设置。
- 可用 `DROPIN_FORCE_NATIVE=1` 在 Cutefish 上验证原生装饰模式。

### 5.2 主题

颜色来源按优先级回退：

1. `xdg-desktop-portal` 的 `org.freedesktop.appearance`（color-scheme / accent-color）
2. `gsettings org.gnome.desktop.interface`
3. KDE 的 `~/.config/kdeglobals`

## 6. 启动器

- **AppImage**：安装时自动生成应用菜单入口和桌面快捷方式的素材（图标 + `.desktop`）。
- **所有格式**：预览页和完成页都有“创建启动器 / 创建桌面图标”，可自定义名称、命令、分类、是否终端运行、是否在桌面创建快捷方式。
- **启动器检测**：如果没有自带 `.desktop`，预览页会提示可以手动创建；如果已存在系统级或用户级启动器，默认不重复创建，勾选“覆盖/自定义”后才会在用户目录生成同名覆盖项。
- 用户级写入 `~/.local/share/applications`、`~/.local/share/icons/hicolor` 和桌面目录，并刷新缓存。
- 安装完成后停留在结果页：点“完成”退出 Dropin，点“查看日志”只展开日志，不会退回主界面。

## 7. 多语言

界面语言跟随系统，优先读取 **systemd 会话环境**（`systemctl --user show-environment`），再回退到 `LC_ALL` / `LC_MESSAGES` / `LANG`，默认英语：

- English（默认）
- 简体中文（`zh_CN`）
- 繁體中文（`zh_TW` / `zh_HK`）
- Deutsch（`de_*`）
- 한국어（`ko_*`）

调试时可用 `DROPIN_LANG=zh-CN|zh-TW|de|ko|en` 覆盖。后端（core / manage / helper）的提示与警告也通过同一套 key 由前端翻译；apt/dnf 自身的输出保持原文。

> polkit 认证代理会缓存登录时的 locale。如果切换系统语言后认证框仍显示旧语言，请重新登录，或重启 `cutefish-polkit-agent`（KDE/GNOME 对应各自的 agent）。

## 8. 构建与调试

安装构建依赖：

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev librsvg2-dev liblzma-dev
```

构建并安装开发版本：

```sh
cargo build -p dropin -p dropin-helper
./dev-install.sh --default     # 安装 helper / desktop / MIME / polkit，并设为默认
```

直接调试：

```sh
./target/debug/dropin foo.deb
./target/debug/dropin --manage
./target/debug/dropin TestApp-x86_64.AppImage
cargo run -p dropin-cli -- inspect foo.deb
cargo run -p dropin-cli -- simulate foo.deb
cargo run -p dropin-cli -- list          # 只列应用
cargo run -p dropin-cli -- list --all    # 列全部软件包
cargo run -p dropin-cli -- preview apt:chromium --purge
```

测试：

```sh
cargo test -p dropin-core -p dropin-manage
```

## 9. 打包

一次构建 deb / rpm / AppImage：

```sh
./packaging/build-all.sh
```

也可以分别构建：

```sh
cargo build --release -p dropin -p dropin-helper --features custom-protocol
./packaging/build-deb.sh        # Debian/Ubuntu
./packaging/build-rpm.sh        # 需要 rpmbuild
./packaging/build-appimage.sh   # 自动下载 appimagetool
```

- `build-rpm.sh` 在 Debian/Ubuntu 上安装 `rpm` 包即可使用 `rpmbuild`，不要求宿主是 Fedora。
- `build-appimage.sh` 只打包 Dropin 本体；系统级操作仍需要 deb/rpm 安装的 helper。
- `build-all.sh` 会在 `dist/` 生成 `SHA256SUMS`。
- Flatpak 暂不构建，原因见“已知限制”里的 Flatpak 小节。

构建产物：

```text
dist/dropin_0.1.0_amd64.deb
dist/dropin-0.1.0-1.x86_64.rpm
dist/Dropin-0.1.0-x86_64.AppImage
dist/SHA256SUMS
```

deb 安装：

```sh
sudo apt install --reinstall ./dist/dropin_0.1.0_amd64.deb
```

> 同版本号安装时 apt 不会重装，调试时记得加 `--reinstall`，正式发布请递增版本号。

包内包含：

- `/usr/bin/dropin`
- `/usr/lib/dropin/dropin-helper`
- `/usr/share/applications/dropin.desktop`
- `/usr/share/applications/dropin-manager.desktop`
- `/usr/share/mime/packages/dropin.xml`
- `/usr/share/polkit-1/actions/io.github.dropin.policy`
- `/etc/xdg/mimeapps.list`

## 10. 开发辅助

- `DROPIN_DEMO=success|error|launcher`：直接显示完成 / 失败 / 创建启动器弹窗。
- `DROPIN_AUTO_INSTALL=1`：预览后自动安装。
- `DROPIN_AUTO_LAUNCHER=1`：预览后自动创建启动器（测试用）。
- `DROPIN_MANAGE_DEMO=<id>`：打开软件管理并自动弹出指定应用的卸载框。
- `DROPIN_MANAGE_DEMO_PURGE=1`：配合上一项，直接显示“彻底清除”模式。
- `DROPIN_MANAGE_DEMO_REMOVE=1`：配合上一项，自动执行卸载（只对 AppImage 生效，便于端到端测试）。
- `DROPIN_MANAGE_ALL=1`：软件管理默认显示全部软件包。
- `DROPIN_FORCE_NATIVE=1`：强制使用系统原生窗口装饰。
- `DROPIN_HELPER=/path/to/dropin-helper`：覆盖 helper 路径。
- 界面日志以 `[ui]` 前缀输出到 stderr。

## 11. 已知限制 / 下一步

- RPM / Arch 的安装后端代码已完成，但本机是 Debian，未做真机验证。
- Snap 卸载代码已完成，但本机未安装 snapd，未做真机验证。
- conffile 目前是“全局策略选择”，还不是逐文件冲突对话框。
- 暂无升级 / 历史记录 / 批量卸载。
- AppImage 的自定义启动器如果包未安装，会指向当前源文件路径。
- “彻底清除”对 APT 包只会删除检测到的常见用户目录；自定义路径仍可能残留。

### Flatpak

Dropin 是系统包管理器的前端：它需要调用宿主机的 `apt` / `dpkg` / `pkexec`，并读取 `/var/lib/dpkg`、`/usr/share/applications`、`/usr/share/icons` 等宿主机路径。Flatpak 沙箱默认隔离这些资源，直接打包出来的 Flatpak 只能启动界面，无法真正管理系统软件。

要做成可用的 Flatpak 版本，至少需要：

- 用 `flatpak-spawn --host` 执行宿主机命令
- 把宿主机的 `/usr`、`/var/lib/dpkg`、图标和 desktop 目录映射到 `/run/host`
- 处理 `pkexec`、polkit 和 Unix socket 的跨沙箱问题

因此 v0.1.0 先发布 deb / rpm / AppImage；Flatpak 版本留到后续单独改造。

## 12. 第三方资源

- 图标来自 **Font Awesome Free 6.7.2**（CC BY 4.0），仅内联 SVG 路径，不加载外部字体或脚本；详见仓库根目录的 `THIRD_PARTY_NOTICES.md`。
