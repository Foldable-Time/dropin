//! 桌面主题与窗口装饰的探测。
//!
//! 优先级：xdg-desktop-portal（GNOME/KDE/Cutefish 通用）→ gsettings → KDE 配置文件。
//! 同时读取窗口按钮的左右位置和顺序，让自绘标题栏尽量像原生的一样。

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ThemeInfo {
    pub dark: bool,
    pub accent: String,
    pub accent_name: String,
    /// "left" 或 "right"
    pub controls_side: String,
    /// 例如 ["close", "minimize", "maximize"]
    pub controls_order: Vec<String>,
    /// GNOME / KDE 使用系统原生标题栏；Cutefish 等使用自绘标题栏。
    pub native_chrome: bool,
    /// 自绘标题栏是否使用红黄绿三色按钮（Cutefish 风格）。
    pub traffic_lights: bool,
}

pub struct ThemeState(pub Mutex<ThemeInfo>);

pub fn read() -> ThemeInfo {
    let dark = read_portal_color_scheme()
        .or_else(|| {
            gsettings_get("org.gnome.desktop.interface", "color-scheme")
                .map(|value| value == "prefer-dark")
        })
        .or_else(|| {
            gsettings_get("org.gnome.desktop.interface", "gtk-theme")
                .map(|value| value.to_ascii_lowercase().contains("dark"))
        })
        .or_else(kde_dark)
        .unwrap_or(true);

    let (accent, accent_name) = read_portal_accent()
        .or_else(|| {
            gsettings_get("org.gnome.desktop.interface", "accent-color")
                .map(|name| (accent_hex(&name).to_string(), name))
        })
        .or_else(kde_accent)
        .unwrap_or_else(|| ("#3584e4".to_string(), "blue".to_string()));

    let (controls_side, controls_order) = window_controls();

    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let force_native = std::env::var("DROPIN_FORCE_NATIVE").is_ok();
    let native_chrome = force_native
        || desktop.contains("gnome")
        || desktop.contains("kde")
        || desktop.contains("plasma");
    let traffic_lights = !native_chrome && desktop.contains("cutefish");

    ThemeInfo {
        dark,
        accent,
        accent_name,
        controls_side,
        controls_order,
        native_chrome,
        traffic_lights,
    }
}

pub fn start_watch(app: AppHandle) {
    let handle = app.clone();
    thread::spawn(move || {
        monitor(
            &handle,
            &["gsettings", "monitor", "org.gnome.desktop.interface"],
            &["color-scheme", "accent-color", "gtk-theme"],
        )
    });

    let handle = app.clone();
    thread::spawn(move || {
        monitor(
            &handle,
            &["gsettings", "monitor", "org.gnome.desktop.wm.preferences"],
            &["button-layout"],
        )
    });

    let handle = app.clone();
    thread::spawn(move || {
        let Ok(mut child) = Command::new("gdbus")
            .args([
                "monitor",
                "--session",
                "--dest",
                "org.freedesktop.portal.Desktop",
                "--object-path",
                "/org/freedesktop/portal/desktop",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            return;
        };
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.contains("color-scheme") || line.contains("accent-color") {
                emit_if_changed(&handle);
            }
        }
    });
}

fn monitor(app: &AppHandle, argv: &[&str], keys: &[&str]) {
    let Ok(mut child) = Command::new(argv[0])
        .args(&argv[1..])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let Some(stdout) = child.stdout.take() else {
        return;
    };
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if keys.iter().any(|key| line.starts_with(key)) {
            emit_if_changed(app);
        }
    }
}

fn emit_if_changed(app: &AppHandle) {
    let next = read();
    let state = app.state::<ThemeState>();
    let changed = {
        let Ok(mut current) = state.0.lock() else {
            return;
        };
        if *current == next {
            false
        } else {
            *current = next.clone();
            true
        }
    };
    if changed {
        let _ = app.emit("theme://changed", next);
    }
}

// ---------------------------------------------------------------------------
// portal
// ---------------------------------------------------------------------------

fn read_portal_color_scheme() -> Option<bool> {
    let text = portal_read("org.freedesktop.appearance", "color-scheme")?;
    let tail = text.split("uint32 ").nth(1)?;
    let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
    match digits.parse::<u32>().ok()? {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn read_portal_accent() -> Option<(String, String)> {
    let text = portal_read("org.freedesktop.appearance", "accent-color")?;
    let numbers: Vec<f64> = text
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<f64>().ok())
        .collect();
    if numbers.len() < 3 {
        return None;
    }
    let channel = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (r, g, b) = (
        channel(numbers[0]),
        channel(numbers[1]),
        channel(numbers[2]),
    );
    Some((format!("#{r:02x}{g:02x}{b:02x}"), "custom".to_string()))
}

fn portal_read(namespace: &str, key: &str) -> Option<String> {
    let output = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            namespace,
            key,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

// ---------------------------------------------------------------------------
// gsettings / KDE
// ---------------------------------------------------------------------------

fn gsettings_get(schema: &str, key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout)
        .trim()
        .trim_matches('\'')
        .to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn accent_hex(name: &str) -> &'static str {
    match name {
        "teal" => "#2190a4",
        "green" => "#3a944a",
        "yellow" => "#c64600",
        "orange" => "#ed5b00",
        "red" => "#e01b24",
        "pink" => "#c061cb",
        "purple" => "#9141ac",
        "slate" => "#6f8396",
        _ => "#3584e4",
    }
}

fn kde_dark() -> Option<bool> {
    let path = home().join(".config/kdeglobals");
    if let Some(scheme) = ini_get(&path, "General", "ColorScheme") {
        return Some(scheme.to_ascii_lowercase().contains("dark"));
    }
    let background = ini_get(&path, "Colors:Window", "BackgroundNormal")?;
    let (r, g, b) = parse_rgb(&background)?;
    Some((r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 < 128)
}

fn kde_accent() -> Option<(String, String)> {
    let path = home().join(".config/kdeglobals");
    let value = ini_get(&path, "Colors:Selection", "BackgroundNormal")?;
    let (r, g, b) = parse_rgb(&value)?;
    Some((format!("#{r:02x}{g:02x}{b:02x}"), "custom".to_string()))
}

fn parse_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let mut parts = value.split(',').map(|part| part.trim().parse::<u8>());
    Some((
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ))
}

// ---------------------------------------------------------------------------
// 窗口按钮布局
// ---------------------------------------------------------------------------

fn window_controls() -> (String, Vec<String>) {
    if let Some(layout) = ini_get(
        &home().join(".config/gtk-3.0/settings.ini"),
        "Settings",
        "gtk-decoration-layout",
    ) {
        let parsed = parse_layout(&layout);
        if !parsed.1.is_empty() {
            return parsed;
        }
    }

    if let Some(layout) = gsettings_get("org.gnome.desktop.wm.preferences", "button-layout") {
        let parsed = parse_layout(&layout);
        if !parsed.1.is_empty() {
            return parsed;
        }
    }

    if let Some(parsed) = kde_buttons() {
        return parsed;
    }

    (
        "right".to_string(),
        vec![
            "minimize".to_string(),
            "maximize".to_string(),
            "close".to_string(),
        ],
    )
}

fn parse_layout(layout: &str) -> (String, Vec<String>) {
    let (left, right) = match layout.split_once(':') {
        Some((left, right)) => (left, right),
        None => ("", layout),
    };

    let map = |side: &str| -> Vec<String> {
        side.split(',')
            .filter_map(|token| match token.trim() {
                "close" => Some("close".to_string()),
                "minimize" => Some("minimize".to_string()),
                "maximize" => Some("maximize".to_string()),
                _ => None,
            })
            .collect()
    };

    let left = map(left);
    let right = map(right);

    if !left.is_empty() {
        ("left".to_string(), left)
    } else if !right.is_empty() {
        ("right".to_string(), right)
    } else {
        ("right".to_string(), Vec::new())
    }
}

fn kde_buttons() -> Option<(String, Vec<String>)> {
    let path = home().join(".config/kwinrc");
    let map = |value: &str| -> Vec<String> {
        value
            .chars()
            .filter_map(|ch| match ch {
                'X' => Some("close".to_string()),
                'I' => Some("minimize".to_string()),
                'A' => Some("maximize".to_string()),
                _ => None,
            })
            .collect()
    };

    if let Some(left) = ini_get(&path, "org.kde.kdecoration2", "ButtonsOnLeft") {
        let buttons = map(&left);
        if !buttons.is_empty() {
            return Some(("left".to_string(), buttons));
        }
    }
    if let Some(right) = ini_get(&path, "org.kde.kdecoration2", "ButtonsOnRight") {
        let buttons = map(&right);
        if !buttons.is_empty() {
            return Some(("right".to_string(), buttons));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 小工具
// ---------------------------------------------------------------------------

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn ini_get(path: &Path, section: &str, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let mut current = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current = line[1..line.len() - 1].to_string();
            continue;
        }
        if current != section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}
