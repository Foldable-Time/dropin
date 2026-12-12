//! Dropin 的“已安装软件”后端。
//!
//! 只做枚举、模拟和用户态清理；真正需要 root 的安装、升级和卸载由 `dropin-helper` 执行。

pub mod appimage;
pub mod apt;
pub mod cleanup;
pub mod desktop;
pub mod flatpak;
pub mod icons;
pub mod model;
pub mod remove;
pub mod running;
pub mod snap;
pub mod updates;
pub mod userdata;

pub use cleanup::{CleanupPackage, CleanupPreview};
pub use model::{InstalledApp, RemovalPreview, Source, UserDataResult};
pub use updates::{list_updates, UpdateEntry};

/// 汇总四个渠道的已安装软件。
pub fn list(include_all: bool) -> Result<Vec<InstalledApp>, String> {
    let mut apps = apt::list_apps(include_all)?;
    apps.extend(flatpak::list_apps());
    apps.extend(snap::list_apps(include_all));
    apps.extend(appimage::list_apps());

    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.source.label().cmp(b.source.label()))
            .then_with(|| a.package.cmp(&b.package))
    });
    Ok(apps)
}

pub fn preview_removal(app: &InstalledApp, purge: bool) -> RemovalPreview {
    remove::preview(app, purge)
}

pub fn remove_appimage(
    app: &InstalledApp,
    delete_user_data: bool,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    remove::remove_appimage(app, delete_user_data, log)
}

pub fn remove_tarball(
    app: &InstalledApp,
    delete_user_data: bool,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    remove::remove_tarball(app, delete_user_data, log)
}

pub fn delete_user_data(paths: &[String], log: &mut dyn FnMut(String)) -> UserDataResult {
    userdata::delete(paths, log)
}

pub fn invalidate_caches() {
    icons::invalidate();
}
