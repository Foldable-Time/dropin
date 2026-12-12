//! 以 root 身份运行的安装 / 卸载助手。
//!
//! 安装：deb（apt）、rpm（dnf/zypper/rpm）、Arch（pacman）。
//! 卸载：APT、系统级 Flatpak、Snap。
//! 前端通过 Unix socket 接收 NDJSON 事件，也可以发送取消请求。

use std::collections::VecDeque;
use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::io::FromRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::json;

struct Args {
    socket: String,
    action: String,
    deb: Option<String>,
    kind: String,
    reinstall: bool,
    conf_policy: String,
    source: String,
    target: String,
    scope: String,
    purge: bool,
    autoremove: bool,
}

fn main() {
    if env::args().skip(1).any(|arg| arg == "--version") {
        println!("dropin-helper {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if env::args().skip(1).any(|arg| arg == "--capabilities") {
        println!(
            "dropin-helper {}; capabilities=install,remove,update,cleanup; sources=apt,flatpak,snap",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }

    let args = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("dropin-helper: {message}");
            eprintln!(
                "用法: dropin-helper --socket <路径> [--action install --kind <deb|rpm|arch> --deb <路径>] \
                 [--action remove --source <apt|flatpak|snap> --target <名称> [--purge]] \
                 [--action update --source <apt|flatpak|snap> --target <名称|all>] \
                 [--action cleanup --source <apt|flatpak> --target <autoremove|cache|unused>]"
            );
            std::process::exit(2);
        }
    };

    if unsafe { libc::geteuid() } != 0 {
        eprintln!("dropin-helper: 必须以 root 运行");
        std::process::exit(1);
    }

    if let Err(message) = run(args) {
        eprintln!("dropin-helper: {message}");
        std::process::exit(1);
    }
}

fn parse_args() -> Result<Args, String> {
    let mut socket = None;
    let mut action = "install".to_string();
    let mut deb = None;
    let mut kind = "deb".to_string();
    let mut reinstall = false;
    let mut conf_policy = "keep".to_string();
    let mut source = String::new();
    let mut target = String::new();
    let mut scope = "system".to_string();
    let mut purge = false;
    let mut autoremove = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => socket = args.next(),
            "--action" => action = args.next().unwrap_or_else(|| "install".into()),
            "--deb" => deb = args.next(),
            "--kind" => kind = args.next().unwrap_or_else(|| "deb".into()),
            "--conf-policy" => conf_policy = args.next().unwrap_or_else(|| "keep".into()),
            "--source" => source = args.next().unwrap_or_default(),
            "--target" => target = args.next().unwrap_or_default(),
            "--scope" => scope = args.next().unwrap_or_else(|| "system".into()),
            "--reinstall" => reinstall = true,
            "--purge" => purge = true,
            "--autoremove" => autoremove = true,
            other => return Err(format!("未知参数: {other}")),
        }
    }

    if !matches!(action.as_str(), "install" | "remove" | "update" | "cleanup") {
        return Err(format!("未知操作: {action}"));
    }
    if action == "install" && deb.is_none() {
        return Err("安装操作缺少 --deb".into());
    }
    if matches!(action.as_str(), "remove" | "update" | "cleanup")
        && (source.is_empty() || target.is_empty())
    {
        return Err("该操作缺少 --source 或 --target".into());
    }

    Ok(Args {
        socket: socket.ok_or("缺少 --socket")?,
        action,
        deb,
        kind,
        reinstall,
        conf_policy,
        source,
        target,
        scope,
        purge,
        autoremove,
    })
}

fn run(args: Args) -> Result<(), String> {
    validate_socket(&args.socket)?;

    let package = if args.action == "install" {
        let package = args.deb.as_deref().ok_or("缺少 --deb")?;
        validate_package(package, &args.kind)?;
        Some(package.to_string())
    } else if args.action == "remove" {
        validate_remove_target(&args)?;
        None
    } else if args.action == "cleanup" {
        validate_cleanup_target(&args)?;
        None
    } else {
        validate_update_target(&args)?;
        None
    };

    let stream = Arc::new(Mutex::new(
        UnixStream::connect(&args.socket).map_err(|e| format!("无法连接界面 socket: {e}"))?,
    ));

    send(&stream, json!({"event": "started"}));

    let result = if args.action == "remove" {
        send(&stream, json!({"event": "phase", "phase": "remove"}));
        match args.source.as_str() {
            "apt" => run_apt(&stream, &args, AptMode::Remove),
            "flatpak" => run_flatpak(&stream, &args),
            "snap" => run_snap(&stream, &args),
            other => Err(format!("不支持卸载来源: {other}")),
        }
    } else if args.action == "update" {
        send(&stream, json!({"event": "phase", "phase": "update"}));
        match args.source.as_str() {
            "apt" => run_apt(&stream, &args, AptMode::Update),
            "flatpak" => run_flatpak_update(&stream, &args),
            "snap" => run_snap_update(&stream, &args),
            other => Err(format!("不支持升级来源: {other}")),
        }
    } else if args.action == "cleanup" {
        send(&stream, json!({"event": "phase", "phase": "cleanup"}));
        match args.source.as_str() {
            "apt" => run_cleanup_apt(&stream, &args),
            "flatpak" => run_cleanup_flatpak(&stream, &args),
            other => Err(format!("不支持清理来源: {other}")),
        }
    } else {
        send(&stream, json!({"event": "phase", "phase": "install"}));
        let package = package.as_deref().ok_or("缺少 --deb")?;
        match args.kind.as_str() {
            "deb" => run_apt(&stream, &args, AptMode::Install),
            "rpm" | "arch" => run_generic(&stream, &args, package),
            other => Err(format!("不支持的格式: {other}")),
        }
    };

    if let Err(message) = &result {
        send(
            &stream,
            json!({"event": "error", "message": message, "code": -1}),
        );
    }
    result
}

// ---------------------------------------------------------------------------
// deb：apt-get + APT::Status-Fd
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum AptMode {
    Install,
    Remove,
    Update,
}

fn run_apt(stream: &Arc<Mutex<UnixStream>>, args: &Args, mode: AptMode) -> Result<(), String> {
    let (read_fd, write_fd) = make_pipe()?;

    let conf_option = if args.conf_policy == "new" {
        "Dpkg::Options::=--force-confnew"
    } else {
        "Dpkg::Options::=--force-confold"
    };
    let package = if mode == AptMode::Install {
        args.deb.as_deref().ok_or("缺少 --deb")?
    } else {
        args.target.as_str()
    };

    let mut command = Command::new("/usr/bin/apt-get");
    match mode {
        AptMode::Install => {
            command.arg("install").arg("-y");
            if args.reinstall {
                command.arg("--reinstall");
            }
            command.arg("--allow-downgrades");
        }
        AptMode::Remove => {
            command.arg(if args.purge { "purge" } else { "remove" });
            command.arg("-y");
        }
        AptMode::Update => {
            if package == "all" {
                command.arg("upgrade").arg("-y");
            } else {
                command.arg("install").arg("--only-upgrade").arg("-y");
            }
        }
    }
    command
        .arg("-o")
        .arg("Dpkg::Options::=--force-confdef")
        .arg("-o")
        .arg(conf_option)
        .arg("-o")
        .arg("Dpkg::Use-Pty=0")
        .arg("-o")
        .arg("Dpkg::Progress-Fancy=0")
        .arg("-o")
        .arg("APT::Color=0")
        .arg("-o")
        .arg("APT::Status-Fd=3");
    if !(mode == AptMode::Update && package == "all") {
        command.arg(package);
    }
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    unsafe {
        command.pre_exec(move || {
            if libc::dup2(write_fd, 3) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let mut child = command
        .spawn()
        .map_err(|e| format!("无法启动 apt-get: {e}"))?;
    unsafe {
        libc::close(write_fd);
    }

    let pid = child.id() as i32;
    let cancelled = Arc::new(AtomicBool::new(false));
    let dpkg_started = Arc::new(AtomicBool::new(false));
    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));

    {
        let stream = Arc::clone(stream);
        let dpkg_started = Arc::clone(&dpkg_started);
        thread::spawn(move || {
            let file = unsafe { File::from_raw_fd(read_fd) };
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                handle_status(&line, &stream, &dpkg_started);
            }
        });
    }

    if let Some(stdout) = child.stdout.take() {
        let stream = Arc::clone(stream);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                send_log(&stream, &line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let stream = Arc::clone(stream);
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                send_log(&stream, &line);
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 120 {
                    tail.pop_front();
                }
            }
        });
    }

    spawn_cancel_thread(stream, pid, &cancelled, Some(&dpkg_started));

    let status = child
        .wait()
        .map_err(|e| format!("等待 apt-get 失败: {e}"))?;

    if cancelled.load(Ordering::Relaxed) {
        send(stream, json!({"event": "cancelled"}));
        return Ok(());
    }

    if status.success() {
        if mode == AptMode::Remove && args.autoremove {
            run_autoremove(stream, args.purge);
        }
        refresh_caches();
        let reboot = matches!(mode, AptMode::Install | AptMode::Update)
            && Path::new("/var/run/reboot-required").exists();
        send(
            stream,
            json!({
                "event": "done",
                "reboot": reboot
            }),
        );
        return Ok(());
    }

    send_failure(stream, status.code(), &stderr_tail);
    Ok(())
}

/// `--autoremove` 是用户明确勾选的可选项；失败只记录日志，不影响已经完成的卸载。
fn run_autoremove(stream: &Arc<Mutex<UnixStream>>, purge: bool) {
    let mut command = Command::new("/usr/bin/apt-get");
    command.arg("autoremove").arg("-y");
    if purge {
        command.arg("--purge");
    }
    command
        .arg("-o")
        .arg("Dpkg::Use-Pty=0")
        .arg("-o")
        .arg("Dpkg::Progress-Fancy=0")
        .arg("-o")
        .arg("APT::Color=0")
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    send(
        stream,
        json!({"event": "indeterminate", "phase": "autoremove"}),
    );
    send_log(stream, "Running: apt-get autoremove -y");

    let Ok(mut child) = command.spawn() else {
        send_log(stream, "Could not start apt-get autoremove");
        return;
    };
    if let Some(stdout) = child.stdout.take() {
        let stream = Arc::clone(stream);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                send_log(&stream, &line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let stream = Arc::clone(stream);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                send_log(&stream, &line);
            }
        });
    }
    match child.wait() {
        Ok(status) if status.success() => send_log(stream, "autoremove finished"),
        Ok(status) => send_log(
            stream,
            &format!("autoremove exited with {}", status.code().unwrap_or(-1)),
        ),
        Err(error) => send_log(stream, &format!("autoremove failed: {error}")),
    }
}

// ---------------------------------------------------------------------------
// rpm / Arch：调用发行版自己的包管理器
// ---------------------------------------------------------------------------

fn run_generic(stream: &Arc<Mutex<UnixStream>>, args: &Args, package: &str) -> Result<(), String> {
    let (program, argv) = package_command(&args.kind, package)?;

    send(stream, json!({"event": "indeterminate"}));
    send(
        stream,
        json!({"event": "log", "line": format!("执行: {program} {}", argv.join(" "))}),
    );

    let mut child = Command::new(&program)
        .args(&argv)
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法启动 {program}: {e}"))?;

    let pid = child.id() as i32;
    let cancelled = Arc::new(AtomicBool::new(false));
    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));

    if let Some(stdout) = child.stdout.take() {
        let stream = Arc::clone(stream);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                send_log(&stream, &line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let stream = Arc::clone(stream);
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                send_log(&stream, &line);
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 120 {
                    tail.pop_front();
                }
            }
        });
    }

    spawn_cancel_thread(stream, pid, &cancelled, None);

    let status = child
        .wait()
        .map_err(|e| format!("等待 {program} 失败: {e}"))?;

    if cancelled.load(Ordering::Relaxed) {
        send(stream, json!({"event": "cancelled"}));
        return Ok(());
    }

    if status.success() {
        refresh_caches();
        send(stream, json!({"event": "done", "reboot": false}));
        return Ok(());
    }

    send_failure(stream, status.code(), &stderr_tail);
    Ok(())
}

// ---------------------------------------------------------------------------
// Flatpak / Snap 卸载
// ---------------------------------------------------------------------------

fn run_flatpak(stream: &Arc<Mutex<UnixStream>>, args: &Args) -> Result<(), String> {
    if args.scope != "system" {
        return Err("助手只处理系统级 Flatpak；用户级由界面进程直接卸载".into());
    }
    let mut command = Command::new("flatpak");
    command.args([
        "uninstall",
        "--system",
        "--noninteractive",
        "--assumeyes",
        &args.target,
    ]);
    run_simple(
        stream,
        command,
        "flatpak",
        &[
            ("HOME", "/root"),
            ("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
        ],
    )
}

fn run_snap(stream: &Arc<Mutex<UnixStream>>, args: &Args) -> Result<(), String> {
    let mut command = Command::new("snap");
    command.arg("remove");
    if args.purge {
        command.arg("--purge");
    }
    command.arg(&args.target);
    run_simple(stream, command, "snap", &[])
}

fn run_flatpak_update(stream: &Arc<Mutex<UnixStream>>, args: &Args) -> Result<(), String> {
    if args.scope != "system" {
        return Err("助手只处理系统级 Flatpak；用户级由界面进程直接升级".into());
    }
    let mut command = Command::new("flatpak");
    command.args(["update", "--system", "--noninteractive", "--assumeyes"]);
    if args.target != "all" {
        command.arg(&args.target);
    }
    run_simple(
        stream,
        command,
        "flatpak update",
        &[
            ("HOME", "/root"),
            ("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
        ],
    )
}

fn run_snap_update(stream: &Arc<Mutex<UnixStream>>, args: &Args) -> Result<(), String> {
    let mut command = Command::new("snap");
    command.arg("refresh");
    if args.target != "all" {
        command.arg(&args.target);
    }
    run_simple(stream, command, "snap refresh", &[])
}

fn run_cleanup_apt(stream: &Arc<Mutex<UnixStream>>, args: &Args) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/apt-get");
    match args.target.as_str() {
        "autoremove" => {
            command.args(["autoremove", "--purge", "-y"]);
        }
        "cache" => {
            command.arg("clean");
        }
        other => return Err(format!("不支持的 APT 清理任务: {other}")),
    }
    run_simple(
        stream,
        command,
        "apt cleanup",
        &[("DEBIAN_FRONTEND", "noninteractive")],
    )
}

fn run_cleanup_flatpak(stream: &Arc<Mutex<UnixStream>>, args: &Args) -> Result<(), String> {
    if args.target != "unused" {
        return Err(format!("不支持的 Flatpak 清理任务: {}", args.target));
    }
    let mut command = Command::new("flatpak");
    command.args([
        "uninstall",
        "--unused",
        "--system",
        "--noninteractive",
        "--assumeyes",
    ]);
    run_simple(
        stream,
        command,
        "flatpak cleanup",
        &[
            ("HOME", "/root"),
            ("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
        ],
    )
}

fn run_simple(
    stream: &Arc<Mutex<UnixStream>>,
    mut command: Command,
    label: &str,
    extra_env: &[(&str, &str)],
) -> Result<(), String> {
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in extra_env {
        command.env(key, value);
    }

    send(stream, json!({"event": "indeterminate"}));
    send_log(stream, &format!("Running: {label}"));

    let mut child = command
        .spawn()
        .map_err(|e| format!("无法启动 {label}: {e}"))?;

    let pid = child.id() as i32;
    let cancelled = Arc::new(AtomicBool::new(false));
    let stderr_tail: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));

    if let Some(stdout) = child.stdout.take() {
        let stream = Arc::clone(stream);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                send_log(&stream, &line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let stream = Arc::clone(stream);
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                send_log(&stream, &line);
                let mut tail = tail.lock().unwrap();
                tail.push_back(line);
                if tail.len() > 120 {
                    tail.pop_front();
                }
            }
        });
    }

    spawn_cancel_thread(stream, pid, &cancelled, None);

    let status = child
        .wait()
        .map_err(|e| format!("等待 {label} 失败: {e}"))?;

    if cancelled.load(Ordering::Relaxed) {
        send(stream, json!({"event": "cancelled"}));
        return Ok(());
    }

    if status.success() {
        refresh_caches();
        send(stream, json!({"event": "done", "reboot": false}));
        return Ok(());
    }

    send_failure(stream, status.code(), &stderr_tail);
    Ok(())
}

fn package_command(kind: &str, package: &str) -> Result<(String, Vec<String>), String> {
    match kind {
        "rpm" => {
            if find_tool("dnf").is_some() {
                Ok((
                    "dnf".into(),
                    vec!["install".into(), "-y".into(), package.into()],
                ))
            } else if find_tool("zypper").is_some() {
                Ok((
                    "zypper".into(),
                    vec![
                        "--non-interactive".into(),
                        "--no-refresh".into(),
                        "install".into(),
                        package.into(),
                    ],
                ))
            } else if find_tool("rpm").is_some() {
                Ok(("rpm".into(), vec!["-Uvh".into(), package.into()]))
            } else {
                Err("找不到 dnf / zypper / rpm".into())
            }
        }
        "arch" => {
            if find_tool("pacman").is_some() {
                Ok((
                    "pacman".into(),
                    vec!["-U".into(), "--noconfirm".into(), package.into()],
                ))
            } else {
                Err("找不到 pacman".into())
            }
        }
        other => Err(format!("不支持的格式: {other}")),
    }
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn refresh_caches() {
    let _ = Command::new("update-desktop-database")
        .arg("/usr/share/applications")
        .status();
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t", "/usr/share/icons/hicolor"])
        .status();
}

// ---------------------------------------------------------------------------
// 事件与工具
// ---------------------------------------------------------------------------

fn send_failure(
    stream: &Arc<Mutex<UnixStream>>,
    code: Option<i32>,
    stderr_tail: &Mutex<VecDeque<String>>,
) {
    let tail = stderr_tail.lock().unwrap().clone();
    let log = tail.iter().cloned().collect::<Vec<_>>().join("\n");
    let message = tail
        .iter()
        .rev()
        .find(|line| line.starts_with("E: "))
        .map(|line| line.trim_start_matches("E: ").to_string())
        .or_else(|| {
            tail.iter()
                .rev()
                .find(|line| !line.trim().is_empty())
                .cloned()
        })
        .unwrap_or_else(|| format!("命令退出码 {}", code.unwrap_or(-1)));

    send(
        stream,
        json!({
            "event": "error",
            "message": message,
            "code": code.unwrap_or(-1),
            "log": log,
        }),
    );
}

fn spawn_cancel_thread(
    stream: &Arc<Mutex<UnixStream>>,
    pid: i32,
    cancelled: &Arc<AtomicBool>,
    dpkg_started: Option<&Arc<AtomicBool>>,
) {
    let stream = Arc::clone(stream);
    let cancelled = Arc::clone(cancelled);
    let dpkg_started = dpkg_started.cloned();
    let control = stream
        .lock()
        .ok()
        .and_then(|stream| stream.try_clone().ok());
    let Some(control) = control else {
        return;
    };

    thread::spawn(move || {
        for line in BufReader::new(control).lines().map_while(Result::ok) {
            if !line.contains("\"cancel\"") {
                continue;
            }
            let too_late = dpkg_started
                .as_ref()
                .map(|started| started.load(Ordering::Relaxed))
                .unwrap_or(false);
            if too_late {
                send(&stream, json!({"event": "cancel_too_late"}));
            } else {
                cancelled.store(true, Ordering::Relaxed);
                unsafe {
                    libc::kill(pid, libc::SIGINT);
                }
            }
        }
    });
}

fn handle_status(line: &str, stream: &Arc<Mutex<UnixStream>>, dpkg_started: &AtomicBool) {
    if let Some(rest) = line.strip_prefix("dlstatus:") {
        let mut parts = rest.splitn(2, ':');
        let percent = parts.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
        send(
            stream,
            json!({
                "event": "progress",
                "pkg": "",
                "stage": "download",
                "percent": percent,
            }),
        );
        return;
    }

    let Some(rest) = line.strip_prefix("pmstatus:") else {
        return;
    };
    dpkg_started.store(true, Ordering::Relaxed);

    let mut parts = rest.splitn(3, ':');
    let pkg = parts.next().unwrap_or("").to_string();
    let percent = parts.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
    let message = parts.next().unwrap_or("").to_string();

    if pkg.is_empty() || pkg == "dpkg-exec" {
        return;
    }

    let lower = message.to_ascii_lowercase();
    let stage = if lower.contains("purg") || message.contains("清除") {
        "purge"
    } else if lower.contains("remov") || message.contains("移除") || message.contains("卸载") {
        "remove"
    } else if lower.contains("unpack") || message.contains("解包") {
        "unpack"
    } else if lower.contains("setting up") || lower.contains("configur") || message.contains("配置")
    {
        "configure"
    } else {
        "work"
    };

    send(
        stream,
        json!({
            "event": "progress",
            "pkg": pkg,
            "stage": stage,
            "percent": percent,
        }),
    );
}

fn send_log(stream: &Arc<Mutex<UnixStream>>, line: &str) {
    let line: String = line.chars().take(2000).collect();
    send(stream, json!({"event": "log", "line": line}));
}

fn send(stream: &Arc<Mutex<UnixStream>>, value: serde_json::Value) {
    let mut guard = match stream.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };
    let text = value.to_string();
    let _ = writeln!(guard, "{text}");
    let _ = guard.flush();
}

fn make_pipe() -> Result<(i32, i32), String> {
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(format!("创建管道失败: {}", std::io::Error::last_os_error()));
    }
    Ok((fds[0], fds[1]))
}

fn validate_socket(socket: &str) -> Result<(), String> {
    let path = Path::new(socket);
    if !path.is_absolute() {
        return Err("socket 路径必须是绝对路径".into());
    }

    let meta = std::fs::metadata(path).map_err(|e| format!("socket 不存在: {e}"))?;
    if !meta.file_type().is_socket() {
        return Err("指定的路径不是 socket".into());
    }

    if let Ok(uid) = env::var("PKEXEC_UID") {
        if let Ok(uid) = uid.parse::<u32>() {
            let expected = format!("/run/user/{uid}/");
            if !socket.starts_with(&expected) {
                return Err("socket 必须位于调用者的 XDG_RUNTIME_DIR 下".into());
            }
            if meta.uid() != uid {
                return Err("socket 所有者与调用者不一致".into());
            }
        }
    }

    Ok(())
}

fn validate_cleanup_target(args: &Args) -> Result<(), String> {
    match (args.source.as_str(), args.target.as_str()) {
        ("apt", "autoremove" | "cache") | ("flatpak", "unused") => Ok(()),
        (source, target) => Err(format!("不支持的清理任务: {source}/{target}")),
    }
}

fn validate_update_target(args: &Args) -> Result<(), String> {
    let target = args.target.as_str();
    if target.is_empty()
        || target.len() > 255
        || target.starts_with('-')
        || target
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace() || ch == '/')
    {
        return Err("非法的升级目标".into());
    }
    if target == "all" {
        if args.source == "flatpak" && args.scope != "system" {
            return Err("助手只处理系统级 Flatpak".into());
        }
        return match args.source.as_str() {
            "apt" | "flatpak" | "snap" => Ok(()),
            other => Err(format!("不支持的升级来源: {other}")),
        };
    }

    match args.source.as_str() {
        "apt" => {
            if !target.chars().all(|ch| {
                ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.' | ':' | '~' | '_')
            }) {
                return Err("非法的 APT 包名".into());
            }
            let output = Command::new("dpkg-query")
                .args(["-W", "-f=${Status}", target])
                .env("LC_ALL", "C")
                .output()
                .map_err(|error| format!("无法运行 dpkg-query: {error}"))?;
            let status = String::from_utf8_lossy(&output.stdout);
            if !output.status.success() || !status.trim().ends_with(" installed") {
                return Err("这个 APT 包没有安装".into());
            }
        }
        "flatpak" => {
            if args.scope != "system" {
                return Err("助手只处理系统级 Flatpak".into());
            }
            if !target
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
            {
                return Err("非法的 Flatpak 应用 ID".into());
            }
            let output = Command::new("flatpak")
                .args(["info", "--system", target])
                .env("LC_ALL", "C")
                .output()
                .map_err(|error| format!("无法运行 flatpak: {error}"))?;
            if !output.status.success() {
                return Err("这个 Flatpak 应用没有安装".into());
            }
        }
        "snap" => {
            if !target.chars().all(|ch| {
                ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_' | '.')
            }) {
                return Err("非法的 Snap 名称".into());
            }
            let output = Command::new("snap")
                .args(["list", target])
                .env("LC_ALL", "C")
                .output()
                .map_err(|error| format!("无法运行 snap: {error}"))?;
            if !output.status.success() {
                return Err("这个 Snap 没有安装".into());
            }
        }
        other => return Err(format!("不支持的升级来源: {other}")),
    }
    Ok(())
}

fn validate_remove_target(args: &Args) -> Result<(), String> {
    let target = args.target.as_str();
    if target.is_empty()
        || target.len() > 255
        || target.starts_with('-')
        || target
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace() || ch == '/')
    {
        return Err("非法的卸载目标".into());
    }

    match args.source.as_str() {
        "apt" => {
            if !target.chars().all(|ch| {
                ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.' | ':' | '~' | '_')
            }) {
                return Err("非法的 APT 包名".into());
            }
            let output = Command::new("dpkg-query")
                .args(["-W", "-f=${Status}", target])
                .env("LC_ALL", "C")
                .output()
                .map_err(|error| format!("无法运行 dpkg-query: {error}"))?;
            let status = String::from_utf8_lossy(&output.stdout);
            if !output.status.success() || !status.trim().ends_with(" installed") {
                return Err("这个 APT 包没有安装".into());
            }
        }
        "flatpak" => {
            if args.scope != "system" {
                return Err("助手只处理系统级 Flatpak".into());
            }
            if !target
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
            {
                return Err("非法的 Flatpak 应用 ID".into());
            }
            let output = Command::new("flatpak")
                .args(["info", "--system", target])
                .env("LC_ALL", "C")
                .output()
                .map_err(|error| format!("无法运行 flatpak: {error}"))?;
            if !output.status.success() {
                return Err("这个 Flatpak 应用没有安装".into());
            }
        }
        "snap" => {
            if !target.chars().all(|ch| {
                ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_' | '.')
            }) {
                return Err("非法的 Snap 名称".into());
            }
            let output = Command::new("snap")
                .args(["list", target])
                .env("LC_ALL", "C")
                .output()
                .map_err(|error| format!("无法运行 snap: {error}"))?;
            if !output.status.success() {
                return Err("这个 Snap 没有安装".into());
            }
        }
        other => return Err(format!("不支持的卸载来源: {other}")),
    }
    Ok(())
}

fn validate_package(package: &str, kind: &str) -> Result<(), String> {
    let path = Path::new(package);
    if !path.is_absolute() {
        return Err("软件包路径必须是绝对路径".into());
    }
    let canonical = std::fs::canonicalize(path).map_err(|e| format!("找不到软件包: {e}"))?;
    if !canonical.is_file() {
        return Err("指定的软件包不是普通文件".into());
    }
    let name = canonical
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let matches = match kind {
        "deb" => name.ends_with(".deb"),
        "rpm" => name.ends_with(".rpm"),
        "arch" => {
            name.ends_with(".pkg.tar.zst")
                || name.ends_with(".pkg.tar.xz")
                || name.ends_with(".pkg.tar.gz")
        }
        _ => false,
    };
    if !matches {
        return Err(format!("文件与格式 {kind} 不匹配"));
    }

    let size = std::fs::metadata(&canonical)
        .map_err(|e| format!("无法读取软件包: {e}"))?
        .len();
    if size > 8 * 1024 * 1024 * 1024 {
        return Err("软件包过大".into());
    }
    Ok(())
}
