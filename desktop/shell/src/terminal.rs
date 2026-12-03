//! Starts a terminal on the apps' socket, for the safe desktop's two ways
//! in: `pikko-shellctl open-terminal` (labwc's root menu, Ctrl+Alt+T) and
//! pikko-safe's **Open Terminal**. Both work with the shell dead (ruling
//! P13), so this is not the shell's code: each binary includes this file.
//!
//! It starts the first installed terminal of a fixed list
//! ([`pikko_shell_core::shellctl::TERMINALS`]) by desktop id, through GIO
//! (the entry's `Exec=`, no shell, no arguments of ours), with
//! `WAYLAND_DISPLAY` set to the apps' socket from `pikko/apps.env` and an
//! allowlisted environment: the real socket the caller inherited never
//! reaches the terminal. Each process GIO starts then gets a transient
//! scope of its own ([`scope`]), as the dock's apps do, so it outlives the
//! program that started it (pikko-safe's unit stopping, for one).

use gio::prelude::*;
use pikko_shell_core::dock::app_scope_name;
use pikko_shell_core::shellctl::{apps_display, first_terminal, terminal_env, utf8_env};
use zbus::Variant;

/// A terminal started: its desktop id, and the processes GIO started for
/// it (none when the bus starts a D-Bus-activatable terminal in its own
/// unit).
pub struct Started {
    pub id: &'static str,
    pub pids: Vec<u32>,
}

/// Starts the terminal, or says in plain words why it didn't.
pub fn open_terminal() -> Result<Started, String> {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) else {
        return Err("XDG_RUNTIME_DIR is not set".into());
    };
    let path = std::path::Path::new(&runtime).join("pikko/apps.env");
    let Some(display) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| apps_display(&t))
    else {
        return Err("can't find the apps' screen socket, so no terminal was started".into());
    };
    let apps = gio::AppInfo::all();
    let find = |id: &str| apps.iter().find(|a| a.id().is_some_and(|i| i == id));
    let Some((id, info)) =
        first_terminal(|id| find(id).is_some()).and_then(|id| find(id).map(|i| (id, i)))
    else {
        return Err("no terminal is installed (Ptyxis, GNOME Terminal or foot)".into());
    };
    let base: Vec<(String, String)> = utf8_env(std::env::vars_os());
    let env = terminal_env(&base, &display)
        .map_err(|why| format!("{why}, so no terminal was started"))?;
    // The terminal gets the allowlisted environment only: whatever else
    // this process inherited is removed from the launch.
    let ctx = gio::AppLaunchContext::new();
    for (k, _) in std::env::vars_os() {
        if !k
            .to_str()
            .is_some_and(|k| env.iter().any(|(ek, _)| ek == k))
        {
            ctx.unsetenv(k);
        }
    }
    for (k, v) in &env {
        ctx.setenv(k, v);
    }
    // GIO reports each process it starts.
    let pids = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = pids.clone();
    let handler = ctx.connect_launched(move |_, _, data| {
        let pid = gio::glib::VariantDict::new(Some(data))
            .lookup::<i32>("pid")
            .ok()
            .flatten()
            .and_then(|p| u32::try_from(p).ok())
            .filter(|p| *p > 0);
        if let Some(pid) = pid {
            seen.borrow_mut().push(pid);
        }
    });
    let launched = info.launch(&[], Some(&ctx));
    ctx.disconnect(handler);
    launched.map_err(|e| format!("can't start {id}: {e}"))?;
    let pids = pids.take();
    Ok(Started { id, pids })
}

/// Puts each process of `started` in a new transient scope of the systemd
/// user manager (`app-pikko-<id>-<random>.scope`, the dock's form). A
/// failure is only said: the terminal runs either way.
pub async fn scope(started: &Started) {
    if started.pids.is_empty() {
        return;
    }
    let conn = match zbus::Connection::session().await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no scope for {}: {e}", started.id);
            return;
        }
    };
    for pid in &started.pids {
        let unit = app_scope_name(started.id, gio::glib::random_int());
        let props: Vec<(&str, Variant)> = vec![
            ("PIDs", Variant::from(vec![*pid])),
            ("CollectMode", Variant::from("inactive-or-failed")),
            (
                "Description",
                Variant::from(format!("Pikko app: {}", started.id)),
            ),
        ];
        let aux: Vec<(&str, Vec<(&str, Variant)>)> = Vec::new();
        if let Err(e) = conn
            .call_method(
                Some("org.freedesktop.systemd1"),
                "/org/freedesktop/systemd1",
                Some("org.freedesktop.systemd1.Manager"),
                "StartTransientUnit",
                &(unit.as_str(), "fail", props, aux),
            )
            .await
        {
            eprintln!("no scope for {}: {e}", started.id);
        }
    }
}
