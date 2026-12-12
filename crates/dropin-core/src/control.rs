//! Debian 控制文件（deb822）的最小解析。

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Control {
    fields: BTreeMap<String, String>,
}

impl Control {
    pub fn parse(text: &str) -> Self {
        let mut fields: BTreeMap<String, String> = BTreeMap::new();
        let mut current: Option<String> = None;

        for line in text.lines() {
            if line.trim().is_empty() {
                // 只处理 control 的第一个段落。
                if !fields.is_empty() {
                    break;
                }
                continue;
            }

            if line.starts_with(' ') || line.starts_with('\t') {
                if let Some(key) = &current {
                    let value = fields.entry(key.clone()).or_default();
                    value.push('\n');
                    value.push_str(line.strip_prefix(' ').unwrap_or(line));
                }
                continue;
            }

            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim().to_string();
                let value = value.trim_start().to_string();
                fields.insert(key.clone(), value);
                current = Some(key);
            }
        }

        Self { fields }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(|s| s.as_str())
    }

    pub fn get_owned(&self, key: &str) -> String {
        self.fields.get(key).cloned().unwrap_or_default()
    }
}

/// 把控制里的 `Description` 拆成摘要和长描述。
pub fn split_description(raw: &str) -> (String, String) {
    let mut lines = raw.lines();
    let synopsis = lines.next().unwrap_or("").trim().to_string();
    let mut body = Vec::new();
    for line in lines {
        let line = line.strip_prefix(' ').unwrap_or(line);
        if line.trim() == "." {
            body.push(String::new());
        } else {
            body.push(line.to_string());
        }
    }
    while body.first().is_some_and(|l| l.is_empty()) {
        body.remove(0);
    }
    while body.last().is_some_and(|l| l.is_empty()) {
        body.pop();
    }
    (synopsis, body.join("\n"))
}

/// 把 `Depends` / `Pre-Depends` 拆成单个依赖项，保留版本约束等原始文本。
pub fn split_relations(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_control() {
        let text = "Package: foo\nVersion: 1.2-3\nArchitecture: amd64\nDescription: a tool\n for doing things\n .\n second paragraph\n";
        let c = Control::parse(text);
        assert_eq!(c.get("Package"), Some("foo"));
        assert_eq!(c.get("Version"), Some("1.2-3"));
        let (synopsis, body) = split_description(c.get("Description").unwrap());
        assert_eq!(synopsis, "a tool");
        assert!(body.contains("for doing things"));
        assert!(body.contains("second paragraph"));
    }

    #[test]
    fn splits_depends() {
        assert_eq!(
            split_relations("libc6 (>= 2.34), libfoo | libbar, "),
            vec!["libc6 (>= 2.34)", "libfoo | libbar"]
        );
    }
}
