//! `pikko-session-start`: labwc's startup command (`labwc -s`).
//!
//! 1. Registers the apps' restricted socket `$XDG_RUNTIME_DIR/pikko/apps-wayland`
//!    with security-context-v1 on the real display (`WAYLAND_DISPLAY`, a name
//!    or an absolute path) and holds it open.
//! 2. Writes `$XDG_RUNTIME_DIR/pikko/trusted.env` (`WAYLAND_DISPLAY=<real
//!    display as labwc gave it>`), read only by trusted units.
//! 3. Imports `WAYLAND_DISPLAY=<apps socket>`, `XDG_CURRENT_DESKTOP`,
//!    `XDG_SESSION_ID` and `DISPLAY` into systemd and D-Bus activation, then
//!    starts `pikko-session.target`, then the autostart entries, each in a
//!    transient scope.
//! 4. On SIGTERM/SIGINT/SIGHUP, or when labwc goes away, stops the target,
//!    unsets what it imported, and removes trusted.env and the apps' socket.

use std::path::PathBuf;
use std::sync::mpsc;

use pikko_session::env::{
    SESSION_TARGET, apps_socket, ensure_private_dir, imported_env, pikko_dir, real_display_path,
    trusted_env_contents, trusted_env_path, write_private_file,
};
use pikko_session::seccontext;
use pikko_session::systemd::{AutostartDirs, SessionManager, Systemd};
use pikko_shell_core::autostart::{SYSTEM_ALLOW, select};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

fn log(msg: &str) {
    eprintln!("pikko-session-start: {msg}");
}

fn fail(msg: &str) -> ! {
    log(msg);
    std::process::exit(1);
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

fn manager(
    app_env: Vec<(String, String)>,
    dirs: AutostartDirs,
    runtime: &std::path::Path,
) -> Option<Box<dyn SessionManager>> {
    #[cfg(feature = "test-hooks")]
    if var("PIKKO_SESSION_NO_SYSTEMD").as_deref() == Some("1") {
        let path = var("PIKKO_SESSION_RECORD")
            .map(PathBuf::from)
            .unwrap_or_else(|| pikko_dir(runtime).join("systemd.calls"));
        return Some(Box::new(pikko_session::systemd::Recorder::new(path)));
    }
    let _ = runtime;
    match Systemd::connect(app_env, dirs) {
        Ok(m) => Some(Box::new(m)),
        Err(e) => {
            log(&format!(
                "no systemd user manager, the session starts without its units: {e}"
            ));
            None
        }
    }
}

enum End {
    Signal(i32),
    CompositorGone(std::io::Error),
}

fn main() {
    // Watch signals first, so a stop during start-up still cleans up.
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP])
        .unwrap_or_else(|e| fail(&format!("can't watch signals: {e}")));

    let runtime = var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| fail("XDG_RUNTIME_DIR is not set"));
    let display = var("WAYLAND_DISPLAY").unwrap_or_default();
    let real =
        real_display_path(&display, &runtime).unwrap_or_else(|| fail("WAYLAND_DISPLAY is not set"));
    let trusted = trusted_env_contents(&display).unwrap_or_else(|| {
        fail("WAYLAND_DISPLAY has characters a unit's EnvironmentFile can't hold")
    });

    let dir = pikko_dir(&runtime);
    if let Err(e) = ensure_private_dir(&dir) {
        fail(&format!("can't prepare {}: {e}", dir.display()));
    }

    // No restricted socket means no session: apps never get the real one.
    let (apps, link) = seccontext::create(&real, &apps_socket(&runtime))
        .unwrap_or_else(|e| fail(&format!("can't make the apps' socket: {e}")));

    let trusted_path = trusted_env_path(&runtime);
    if let Err(e) = write_private_file(&trusted_path, &trusted) {
        fail(&format!("can't write {}: {e}", trusted_path.display()));
    }

    let imported = imported_env(apps.path(), var);
    let dirs = AutostartDirs::from_env(var);
    let mgr = manager(imported.clone(), dirs.clone(), &runtime);

    if let Some(m) = &mgr {
        // XDG_SESSION_ID must be in the manager before the target starts.
        if let Err(e) = m.import_env(&imported) {
            log(&format!("environment import failed: {e}"));
        }
        if let Err(e) = m.start_target(SESSION_TARGET) {
            log(&format!("can't start {SESSION_TARGET}: {e}"));
        }
        for id in select(&dirs.user_entries(), &dirs.system_entries(), SYSTEM_ALLOW) {
            if let Err(e) = m.launch_scope(&id) {
                log(&format!("autostart {id}: {e}"));
            }
        }
    }

    let (tx, rx) = mpsc::channel();
    let sig_tx = tx.clone();
    std::thread::spawn(move || {
        if let Some(sig) = signals.forever().next() {
            let _ = sig_tx.send(End::Signal(sig));
        }
    });
    std::thread::spawn(move || {
        let _ = tx.send(End::CompositorGone(link.run()));
    });

    match rx.recv() {
        Ok(End::Signal(sig)) => log(&format!("stopping (signal {sig})")),
        Ok(End::CompositorGone(e)) => log(&format!("stopping: {e}")),
        Err(_) => log("stopping"),
    }

    if let Some(m) = &mgr {
        if let Err(e) = m.stop_target(SESSION_TARGET) {
            log(&format!("can't stop {SESSION_TARGET}: {e}"));
        }
        let names: Vec<String> = imported.iter().map(|(k, _)| k.clone()).collect();
        if let Err(e) = m.unset_env(&names) {
            log(&format!("can't unset the session environment: {e}"));
        }
    }
    let _ = std::fs::remove_file(&trusted_path);
    drop(apps);
}
