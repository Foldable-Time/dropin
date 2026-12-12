//! .desktop 文件的解析，deb / rpm / AppImage 共用。

use crate::model::DesktopEntry;

/// 解析 `[Desktop Entry]` 段。`fallback` 用于没有 Name 的包。
pub fn parse_desktop(text: &str, fallback: &str) -> Option<DesktopEntry> {
    let mut in_entry = false;
    let mut name = None;
    let mut exec = None;
    let mut icon = None;
    let mut comment = None;
    let mut categories = None;
    let mut version = None;
    let mut no_display = false;

    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" => name = Some(value.to_string()),
            "Exec" => exec = Some(value.to_string()),
            "Icon" => icon = Some(value.to_string()),
            "Comment" => comment = Some(value.to_string()),
            "Categories" => categories = Some(value.to_string()),
            "X-AppImage-Version" => version = Some(value.to_string()),
            "NoDisplay" => no_display = value.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if no_display {
        return None;
    }

    let exec = exec.unwrap_or_default();
    if exec.is_empty() {
        return None;
    }

    Some(DesktopEntry {
        name: name.unwrap_or_else(|| fallback.to_string()),
        exec,
        icon,
        comment,
        categories,
        version,
    })
}
