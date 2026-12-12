//! Debian 版本比较，等价于 `dpkg --compare-versions`。

use std::cmp::Ordering;

pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (epoch_a, rest_a) = split_epoch(a);
    let (epoch_b, rest_b) = split_epoch(b);

    match epoch_a.cmp(&epoch_b) {
        Ordering::Equal => {}
        other => return other,
    }

    let (up_a, rev_a) = split_revision(rest_a);
    let (up_b, rev_b) = split_revision(rest_b);

    match verrevcmp(up_a.as_bytes(), up_b.as_bytes()) {
        Ordering::Equal => {}
        other => return other,
    }

    verrevcmp(rev_a.as_bytes(), rev_b.as_bytes())
}

fn split_epoch(version: &str) -> (u64, &str) {
    if let Some((epoch, rest)) = version.split_once(':') {
        if !epoch.is_empty() && epoch.bytes().all(|c| c.is_ascii_digit()) {
            return (epoch.parse().unwrap_or(0), rest);
        }
    }
    (0, version)
}

fn split_revision(version: &str) -> (&str, &str) {
    match version.rfind('-') {
        Some(i) => (&version[..i], &version[i + 1..]),
        None => (version, "0"),
    }
}

/// 字符权重：`~` 比空串还小，字母比标点小。
fn order(c: u8) -> i32 {
    match c {
        0 => 0,
        b'~' => -1,
        b'0'..=b'9' => 0,
        b'A'..=b'Z' | b'a'..=b'z' => c as i32,
        _ => c as i32 + 256,
    }
}

fn verrevcmp(a: &[u8], b: &[u8]) -> Ordering {
    let (mut i, mut j) = (0usize, 0usize);

    while i < a.len() || j < b.len() {
        // 比较非数字段。
        while (i < a.len() && !a[i].is_ascii_digit()) || (j < b.len() && !b[j].is_ascii_digit()) {
            let ac = if i < a.len() { order(a[i]) } else { 0 };
            let bc = if j < b.len() { order(b[j]) } else { 0 };
            if ac != bc {
                return ac.cmp(&bc);
            }
            i += 1;
            j += 1;
        }

        // 跳过前导零。
        while i < a.len() && a[i] == b'0' {
            i += 1;
        }
        while j < b.len() && b[j] == b'0' {
            j += 1;
        }

        // 数字段按长度比较，位数相同再逐位比较。
        let mut first_diff = 0i32;
        while i < a.len() && a[i].is_ascii_digit() && j < b.len() && b[j].is_ascii_digit() {
            if first_diff == 0 {
                first_diff = a[i] as i32 - b[j] as i32;
            }
            i += 1;
            j += 1;
        }
        if i < a.len() && a[i].is_ascii_digit() {
            return Ordering::Greater;
        }
        if j < b.len() && b[j].is_ascii_digit() {
            return Ordering::Less;
        }
        if first_diff != 0 {
            return first_diff.cmp(&0);
        }
    }

    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    fn check(a: &str, b: &str, expected: Ordering) {
        assert_eq!(compare_versions(a, b), expected, "{a} vs {b}");
        assert_eq!(compare_versions(b, a), expected.reverse(), "{b} vs {a}");
    }

    #[test]
    fn epoch() {
        check("1:1.0", "2.0", Greater);
        check("0:2.0", "2.0", Equal);
    }

    #[test]
    fn tilde() {
        check("1.0~rc1", "1.0", Less);
        check("1.0~~", "1.0~", Less);
        check("1.0~rc1", "1.0~rc2", Less);
    }

    #[test]
    fn revisions() {
        check("1.0", "1.0-1", Less);
        check("1.0-1", "1.0-1", Equal);
        check("1.0-1ubuntu1", "1.0-1", Greater);
    }

    #[test]
    fn numeric_and_alpha() {
        check("1.0", "1.0a", Less);
        check("1.0a", "1.0b", Less);
        check("1.10", "1.9", Greater);
        check("1.0+dfsg1", "1.0", Greater);
    }
}
