//! 极简命令行工具，主要用于测试和脚本化。
//!
//!   dropinctl inspect <a.deb>    打印解析出的元数据（JSON）
//!   dropinctl simulate <a.deb>   打印 apt 模拟出的安装计划（JSON）
//!   dropinctl list [--all]       打印已安装软件（JSON）

use std::process::Command;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        usage();
    };

    if command == "list" {
        let include_all = args.any(|arg| arg == "--all");
        match dropin_manage::list(include_all) {
            Ok(apps) => println!("{}", serde_json::to_string_pretty(&apps).unwrap()),
            Err(error) => {
                eprintln!("读取失败: {error}");
                std::process::exit(1);
            }
        }
        return;
    }

    if command == "updates" {
        let updates = dropin_manage::list_updates();
        println!("{}", serde_json::to_string_pretty(&updates).unwrap());
        return;
    }

    if command == "preview" {
        let Some(id) = args.next() else {
            usage();
        };
        let purge = args.any(|arg| arg == "--purge");
        match dropin_manage::list(true) {
            Ok(apps) => {
                let Some(app) = apps.into_iter().find(|app| app.id == id) else {
                    eprintln!("找不到软件: {id}");
                    std::process::exit(1);
                };
                let preview = dropin_manage::preview_removal(&app, purge);
                println!("{}", serde_json::to_string_pretty(&preview).unwrap());
            }
            Err(error) => {
                eprintln!("读取失败: {error}");
                std::process::exit(1);
            }
        }
        return;
    }

    if command == "remove-appimage" {
        let Some(id) = args.next() else {
            usage();
        };
        let purge = args.any(|arg| arg == "--purge");
        match dropin_manage::list(true) {
            Ok(apps) => {
                let Some(app) = apps.into_iter().find(|app| app.id == id) else {
                    eprintln!("找不到软件: {id}");
                    std::process::exit(1);
                };
                if app.source != dropin_manage::Source::AppImage {
                    eprintln!("只能测试 AppImage 卸载: {id}");
                    std::process::exit(1);
                }
                match dropin_manage::remove_appimage(&app, purge, &mut |line| println!("{line}")) {
                    Ok(()) => println!("已卸载 {}", app.name),
                    Err(error) => {
                        eprintln!("卸载失败: {error}");
                        std::process::exit(1);
                    }
                }
            }
            Err(error) => {
                eprintln!("读取失败: {error}");
                std::process::exit(1);
            }
        }
        return;
    }

    let Some(path) = args.next() else {
        usage();
    };

    match command.as_str() {
        "inspect" => match dropin_core::inspect(&path) {
            Ok(package) => {
                println!("{}", serde_json::to_string_pretty(&package).unwrap());
            }
            Err(error) => {
                eprintln!("解析失败: {error}");
                std::process::exit(1);
            }
        },
        "simulate" => {
            let output = Command::new("apt-get")
                .args([
                    "install",
                    "-s",
                    "--allow-downgrades",
                    "-o",
                    "Debug::NoLocking=1",
                    "-o",
                    "APT::Get::Show-User-Simulation-Note=false",
                    &path,
                ])
                .env("LC_ALL", "C")
                .env("LANG", "C")
                .output()
                .expect("无法运行 apt-get");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let plan = dropin_core::parse_simulate(&text);
            println!("{}", serde_json::to_string_pretty(&plan).unwrap());
        }
        other => {
            eprintln!("未知命令: {other}");
            usage();
        }
    }
}

fn usage() -> ! {
    eprintln!(
        "用法:\n  dropinctl inspect <a.deb>\n  dropinctl simulate <a.deb>\n  dropinctl list [--all]\n  dropinctl updates\n  dropinctl preview <app-id> [--purge]\n  dropinctl remove-appimage <app-id> [--purge]"
    );
    std::process::exit(2);
}
