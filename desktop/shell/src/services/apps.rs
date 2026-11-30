//! Installed apps, and starting them for the dock.
//!
//! An app starts only from its `.desktop` entry, by a desktop id GIO lists
//! and would show ([`launch`] refuses anything else), through GIO's own
//! launcher (no shell, the entry's `Exec=` as GIO reads it), with the apps'
//! restricted Wayland socket, and in a systemd transient scope of its own
//! so it outlives the shell.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use pikko_shell_core::appmatch::AppEntry;
use pikko_shell_core::dock::app_scope_name;

use super::systemd;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// Not an installed app GIO would show.
    NotListed,
    /// The session's app socket isn't known (apps never get the shell's).
    NoAppsDisplay,
    /// GIO couldn't start it.
    Failed(String),
}

impl LaunchError {
    /// The words for the page.
    pub fn words(&self) -> &'static str {
        match self {
            LaunchError::NotListed => "That app isn't installed.",
            LaunchError::NoAppsDisplay => "Apps can't be opened right now. Log out and in again.",
            LaunchError::Failed(_) => "That app didn't open. Try again.",
        }
    }
}

/// Every installed app, for naming windows: its desktop id, name and
/// `StartupWMClass` (read from its `.desktop` file).
pub fn installed() -> Vec<AppEntry> {
    let dirs: Vec<PathBuf> = std::iter::once(glib::user_data_dir())
        .chain(glib::system_data_dirs())
        .map(|d| d.join("applications"))
        .collect();
    gio::AppInfo::all()
        .into_iter()
        .filter_map(|a| {
            let id = a.id()?.to_string();
            Some(AppEntry {
                wm_class: wm_class(&dirs, &id),
                name: a.name().to_string(),
                id,
            })
        })
        .collect()
}

/// The desktop ids the dock may start: installed entries GIO would show.
pub fn launchable() -> Vec<String> {
    shown()
        .filter_map(|a| a.id().map(|s| s.to_string()))
        .collect()
}

/// `[{desktop_id, name}]` of every launchable app, by name.
pub fn list() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = shown()
        .filter_map(|a| Some((a.id()?.to_string(), a.name().to_string())))
        .collect();
    v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    v
}

fn shown() -> impl Iterator<Item = gio::AppInfo> {
    gio::AppInfo::all().into_iter().filter(|a| a.should_show())
}

/// Starts the app `desktop_id` (see the module notes).
pub async fn launch(desktop_id: &str) -> Result<(), LaunchError> {
    let app = shown()
        .find(|a| a.id().is_some_and(|id| id == desktop_id))
        .ok_or(LaunchError::NotListed)?;
    let display = systemd::apps_wayland_display()
        .await
        .ok_or(LaunchError::NoAppsDisplay)?;
    let ctx: gio::AppLaunchContext = match gdk::Display::default() {
        Some(d) => d.app_launch_context().upcast(),
        None => gio::AppLaunchContext::new(),
    };
    ctx.setenv("WAYLAND_DISPLAY", &display);
    // GIO reports each process it starts (none for a D-Bus activated app,
    // which the bus starts in its own unit).
    let pids: Rc<RefCell<Vec<u32>>> = Rc::default();
    let seen = pids.clone();
    let handler = ctx.connect_launched(move |_, _, data| {
        let pid = glib::VariantDict::new(Some(data))
            .lookup::<i32>("pid")
            .ok()
            .flatten()
            .and_then(|p| u32::try_from(p).ok())
            .filter(|p| *p > 0);
        if let Some(pid) = pid {
            seen.borrow_mut().push(pid);
        }
    });
    let launched = app.launch(&[], Some(&ctx));
    ctx.disconnect(handler);
    launched.map_err(|e| LaunchError::Failed(e.to_string()))?;
    let pids = pids.take();
    for pid in pids {
        let unit = app_scope_name(desktop_id, glib::random_int());
        if let Err(e) = systemd::scope_app(&unit, pid, desktop_id).await {
            // The app runs; it just shares the shell's cgroup.
            eprintln!("pikko-shell: no scope for {desktop_id}: {e}");
        }
    }
    Ok(())
}

/// `StartupWMClass=` of the desktop file `id`, looked up the way desktop ids
/// map to files (`a-b.desktop` may be `a/b.desktop`), first match wins.
fn wm_class(dirs: &[PathBuf], id: &str) -> Option<String> {
    let mut names = vec![PathBuf::from(id)];
    let parts: Vec<&str> = id.split('-').collect();
    for i in 1..parts.len() {
        names.push(PathBuf::from(parts[..i].join("/")).join(parts[i..].join("-")));
    }
    for dir in dirs {
        for name in &names {
            let path = dir.join(name);
            if !path.is_file() {
                continue;
            }
            let kf = glib::KeyFile::new();
            if kf.load_from_file(&path, glib::KeyFileFlags::NONE).is_err() {
                return None;
            }
            return kf
                .string("Desktop Entry", "StartupWMClass")
                .ok()
                .map(|s| s.to_string());
        }
    }
    None
}
