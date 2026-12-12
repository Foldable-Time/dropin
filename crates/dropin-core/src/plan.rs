//! 解析 `apt-get install -s` 的模拟输出，得到"将要发生什么"。

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::Serialize;

use crate::version::compare_versions;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SimAction {
    Install,
    Upgrade,
    Downgrade,
    Remove,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimItem {
    pub name: String,
    pub action: SimAction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SimPlan {
    pub items: Vec<SimItem>,
    pub error: Option<String>,
}

impl SimPlan {
    pub fn count(&self, action: SimAction) -> usize {
        self.items.iter().filter(|i| i.action == action).count()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

pub fn parse_simulate(output: &str) -> SimPlan {
    let mut items: BTreeMap<String, SimItem> = BTreeMap::new();
    let mut error = None;

    for line in output.lines() {
        let line = line.trim();

        if let Some(rest) = line.strip_prefix("E: ") {
            error = Some(rest.to_string());
            continue;
        }

        if let Some(rest) = line.strip_prefix("Inst ") {
            let (name, from, to) = parse_inst(rest);
            if name.is_empty() {
                continue;
            }
            let action = match (&from, &to) {
                (Some(old), Some(new)) => match compare_versions(new, old) {
                    Ordering::Greater => SimAction::Upgrade,
                    Ordering::Less => SimAction::Downgrade,
                    Ordering::Equal => continue,
                },
                (None, _) => SimAction::Install,
                (Some(_), None) => SimAction::Install,
            };
            items.entry(name.clone()).or_insert(SimItem {
                name,
                action,
                from,
                to,
            });
            continue;
        }

        if let Some(rest) = line
            .strip_prefix("Remv ")
            .or_else(|| line.strip_prefix("Purg "))
        {
            let name = rest.split_whitespace().next().unwrap_or("").to_string();
            if !name.is_empty() {
                items.entry(name.clone()).or_insert(SimItem {
                    name,
                    action: SimAction::Remove,
                    from: None,
                    to: None,
                });
            }
        }
    }

    SimPlan {
        items: items.into_values().collect(),
        error,
    }
}

/// 解析 `<name> [<old>] (<new> ...)`，对 apt 各版本的输出尽量宽容。
fn parse_inst(rest: &str) -> (String, Option<String>, Option<String>) {
    let mut tokens = rest.split_whitespace();
    let name = tokens.next().unwrap_or("").to_string();

    let mut from = None;
    let mut to = None;
    let mut expect_version = false;

    for token in tokens {
        if expect_version {
            to = Some(token.trim_end_matches(')').to_string());
            break;
        }
        if token.starts_with('[') && token.ends_with(']') && from.is_none() {
            from = Some(token[1..token.len() - 1].to_string());
        } else if token == "(" {
            expect_version = true;
        } else if let Some(value) = token.strip_prefix('(') {
            if !value.is_empty() {
                to = Some(value.trim_end_matches(')').to_string());
                break;
            }
        }
    }

    (name, from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_local_deb_plan() {
        let output = "\
Reading package lists...
Building dependency tree...
The following additional packages will be installed:
  libfoo1
The following NEW packages will be installed:
  foo libfoo1
Inst libfoo1 (1.2-1 Debian:12/stable [amd64])
Inst foo (1.0.0 /home/user/foo_1.0.0_amd64.deb [amd64])
Conf libfoo1 (1.2-1 Debian:12/stable [amd64])
Conf foo (1.0.0 /home/user/foo_1.0.0_amd64.deb [amd64])
";
        let plan = parse_simulate(output);
        assert_eq!(plan.error, None);
        assert_eq!(plan.count(SimAction::Install), 2);
        assert!(plan.items.iter().any(|i| i.name == "foo"));
    }

    #[test]
    fn detects_upgrade_and_downgrade() {
        let output = "\
Inst foo [2.0] (1.9 /tmp/foo.deb [amd64])
Inst bar [1.0] (1.1 Debian:12 [amd64])
Remv baz [3.0]
";
        let plan = parse_simulate(output);
        assert_eq!(plan.count(SimAction::Downgrade), 1);
        assert_eq!(plan.count(SimAction::Upgrade), 1);
        assert_eq!(plan.count(SimAction::Remove), 1);
    }

    #[test]
    fn surfaces_apt_error() {
        let plan =
            parse_simulate("E: Unable to correct problems, you have held broken packages.\n");
        assert!(plan.error.is_some());
    }

    #[test]
    fn parses_purge_plan() {
        let output = "\
The following packages will be REMOVED:
  foo*
0 upgraded, 0 newly installed, 1 to remove and 0 not upgraded.
Purg foo [1.0-1]
";
        let plan = parse_simulate(output);
        assert_eq!(plan.count(SimAction::Remove), 1);
        assert_eq!(plan.items[0].name, "foo");
    }
}
