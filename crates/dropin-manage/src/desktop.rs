//! 比 `dropin-core` 更完整的 .desktop 解析：可见性、本地化名称、Exec。
//!
//! 安装器只需要读取包内条目；管理器还要处理系统里已经安装的条目，
//! 因此需要 NoDisplay / OnlyShowIn / Type 等字段。

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct DesktopInfo {
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub icon: Option<String>,
    pub exec: String,
    pub categories: String,
    pub terminal: bool,
    pub no_display: bool,
    pub hidden: bool,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    pub entry_type: String,
    pub version: Option<String>,
    pub dropin_installed: bool,
    pub dropin_launcher: bool,
    pub dropin_source: Option<String>,
    pub install_dir: Option<String>,
}

impl DesktopInfo {
    /// 是否应该出现在普通用户的“应用”列表里。
    pub fn visible(&self) -> bool {
        if self.no_display || self.hidden {
            return false;
        }
        if !self.entry_type.is_empty() && self.entry_type != "Application" {
            return false;
        }
        if self.exec.trim().is_empty() {
            return false;
        }

        let current = current_desktops();
        if !self.only_show_in.is_empty()
            && !self
                .only_show_in
                .iter()
                .any(|name| current.iter().any(|value| value.eq_ignore_ascii_case(name)))
        {
            return false;
        }
        if self
            .not_show_in
            .iter()
            .any(|name| current.iter().any(|value| value.eq_ignore_ascii_case(name)))
        {
            return false;
        }
        true
    }

    /// 提取 Exec 的第一个可执行文件（去掉字段码和引号）。
    pub fn exec_program(&self) -> Option<String> {
        exec_program(&self.exec)
    }

    /// 给一个包挑选最合适的桌面条目时使用。
    pub fn score(&self, package: &str, binary: &str, summary: &str) -> i32 {
        let mut score = 0;
        let name = self.name.to_lowercase();
        let summary = summary.to_lowercase();
        let package = package.to_lowercase();
        let binary = binary.to_lowercase();
        let stem = self.name.to_lowercase().replace(' ', "-").replace('_', "-");

        if !name.is_empty() && !summary.is_empty() && summary.starts_with(&name) {
            score += 100;
        } else if !name.is_empty() && !summary.is_empty() && summary.contains(&name) {
            score += 70;
        }
        if name == package || name == binary || stem == package || stem == binary {
            score += 90;
        }
        if !self.generic_name.is_empty()
            && (self.generic_name.eq_ignore_ascii_case(&package)
                || self.generic_name.eq_ignore_ascii_case(&binary))
        {
            score += 50;
        }
        if !name.is_empty() && (package.contains(&name) || binary.contains(&name)) {
            score += 20;
        }
        if self.terminal {
            score -= 5;
        }
        if !self.only_show_in.is_empty() {
            score += 5;
        }
        score
    }
}

pub fn parse_file(path: &Path) -> Option<DesktopInfo> {
    let text = std::fs::read_to_string(path).ok()?;
    if text.len() > 2 * 1024 * 1024 {
        return None;
    }
    let info = parse_text(&text)?;
    if info.name.is_empty() || info.exec.is_empty() {
        return None;
    }
    Some(info)
}

pub fn parse_text(text: &str) -> Option<DesktopInfo> {
    let mut fields: HashMap<String, String> = HashMap::new();
    let mut in_entry = false;

    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        fields
            .entry(key.trim().to_string())
            .or_insert_with(|| value.trim().to_string());
    }

    if fields.is_empty() {
        return None;
    }

    let locale = locale_suffix();
    let pick = |key: &str| -> String {
        if let Some(locale) = locale {
            if let Some(value) = fields.get(&format!("{key}[{locale}]")) {
                if !value.is_empty() {
                    return value.clone();
                }
            }
        }
        if let Some(value) = fields.get(key) {
            if !value.is_empty() {
                return value.clone();
            }
        }
        String::new()
    };

    let only_show_in = split_list(fields.get("OnlyShowIn"));
    let not_show_in = split_list(fields.get("NotShowIn"));

    Some(DesktopInfo {
        name: pick("Name"),
        generic_name: pick("GenericName"),
        comment: pick("Comment"),
        icon: fields
            .get("Icon")
            .cloned()
            .filter(|value| !value.is_empty()),
        exec: fields.get("Exec").cloned().unwrap_or_default(),
        categories: fields.get("Categories").cloned().unwrap_or_default(),
        terminal: field_true(&fields, "Terminal"),
        no_display: field_true(&fields, "NoDisplay"),
        hidden: field_true(&fields, "Hidden"),
        only_show_in,
        not_show_in,
        entry_type: fields.get("Type").cloned().unwrap_or_default(),
        version: fields
            .get("X-AppImage-Version")
            .or_else(|| fields.get("X-Dropin-Version"))
            .cloned()
            .filter(|value| !value.is_empty()),
        dropin_installed: field_true(&fields, "X-Dropin-Installed"),
        dropin_launcher: field_true(&fields, "X-Dropin-Launcher"),
        dropin_source: fields
            .get("X-Dropin-Source")
            .cloned()
            .filter(|value| !value.is_empty()),
        install_dir: fields
            .get("X-Dropin-InstallDir")
            .cloned()
            .filter(|value| !value.is_empty()),
    })
}

fn field_true(fields: &HashMap<String, String>, key: &str) -> bool {
    fields
        .get(key)
        .map(|value| value.eq_ignore_ascii_case("true") || value == "1")
        .unwrap_or(false)
}

fn split_list(value: Option<&String>) -> Vec<String> {
    value
        .map(|value| {
            value
                .split(';')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| value.to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn current_desktops() -> Vec<String> {
    let raw = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    raw.split([':', ';'])
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .collect()
}

fn locale_suffix() -> Option<&'static str> {
    let raw = std::env::var("DROPIN_LANG")
        .ok()
        .or_else(|| std::env::var("LANGUAGE").ok())
        .or_else(|| std::env::var("LC_ALL").ok())
        .or_else(|| std::env::var("LC_MESSAGES").ok())
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let first = raw.split(':').next().unwrap_or("");
    if first.starts_with("zh") {
        if first.contains("tw")
            || first.contains("hk")
            || first.contains("mo")
            || first.contains("hant")
        {
            Some("zh_TW")
        } else {
            Some("zh_CN")
        }
    } else if first.starts_with("de") {
        Some("de")
    } else if first.starts_with("ko") {
        Some("ko")
    } else {
        None
    }
}

/// 解析 Exec 的第一个程序。支持引号，跳过 `env` 的变量赋值。
pub fn exec_program(exec: &str) -> Option<String> {
    let cleaned = strip_field_codes(exec);
    let mut tokens = split_words(&cleaned).into_iter();
    let mut program = tokens.next()?;
    if program == "env" {
        while let Some(token) = tokens.next() {
            if token.contains('=') {
                continue;
            }
            program = token;
            break;
        }
    }
    if program.is_empty() {
        None
    } else {
        Some(program)
    }
}

fn strip_field_codes(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            chars.next();
        } else {
            out.push(ch);
        }
    }
    out
}

fn split_words(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut started = false;

    for ch in value.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
                started = true;
            }
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    started = true;
                }
                ' ' | '\t' | '\n' => {
                    if started || !current.is_empty() {
                        out.push(std::mem::take(&mut current));
                        started = false;
                    }
                }
                _ => {
                    current.push(ch);
                    started = true;
                }
            },
        }
    }
    if started || !current.is_empty() {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_visible_entry() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nExec=cutefish-filemanager %u\nIcon=system-file-manager\n";
        let info = parse_text(text).unwrap();
        assert_eq!(info.name, "Files");
        assert!(info.visible());
        assert_eq!(info.exec_program().as_deref(), Some("cutefish-filemanager"));
    }

    #[test]
    fn hides_nodisplay() {
        let text = "[Desktop Entry]\nType=Application\nName=Hidden\nExec=foo\nNoDisplay=true\n";
        assert!(!parse_text(text).unwrap().visible());
    }

    #[test]
    fn ignores_other_sections() {
        let text = "[Desktop Entry]\nType=Application\nName=A\nExec=a\n[Desktop Action New]\nName=B\nExec=b\n";
        let info = parse_text(text).unwrap();
        assert_eq!(info.name, "A");
    }
}
