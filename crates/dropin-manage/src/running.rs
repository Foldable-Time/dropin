//! Best-effort detection of whether an installed app is currently running.

use std::path::Path;
use std::process::Command;

use crate::desktop;
use crate::model::{InstalledApp, Source};

pub fn is_running(app: &InstalledApp) -> bool {
    match app.source {
        Source::Flatpak => flatpak_running(app),
        Source::Apt | Source::Snap | Source::AppImage | Source::Tarball => process_running(app),
    }
}

fn flatpak_running(app: &InstalledApp) -> bool {
    let output = Command::new("flatpak")
        .args(["ps", "--columns=application"])
        .env("LC_ALL", "C")
        .output();
    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.trim() == app.package)
}

fn process_running(app: &InstalledApp) -> bool {
    let Some(exec) = app.exec.as_deref() else {
        return false;
    };
    let Some(program) = desktop::exec_program(exec) else {
        return false;
    };
    let program = program.trim();
    if program.is_empty() {
        return false;
    }
    let name = Path::new(program)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(program);

    // `pgrep -x` matches the process name; `pgrep -f` covers AppImages and
    // launchers whose argv[0] is a full path.
    for args in [["-x", name], ["-f", program]] {
        let output = Command::new("pgrep").args(args).env("LC_ALL", "C").output();
        if output
            .map(|output| output.status.success())
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}
