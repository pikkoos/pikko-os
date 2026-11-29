//! `pikko-session`: what the "Pikko (preview)" login-screen entry runs.
//!
//! Sets the session's environment (desktop names, toolkit hints, keyboard
//! layout from GNOME's setting, `PIKKO_WL_DIR`), then supervises labwc: it
//! starts labwc as a child, forwards SIGTERM, SIGHUP and SIGINT to it, and
//! exits with labwc's status (128 + signal when labwc was killed).

use std::path::{Path, PathBuf};
use std::process::Command;

use pikko_session::env::{
    LABWC_CONFIG_DIR, SESSION_START, ensure_private_dir, gnome_xkb_layout, session_env, wl_dir,
};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

fn fail(msg: &str) -> ! {
    eprintln!("pikko-session: {msg}");
    std::process::exit(1);
}

/// labwc, its config folder and its startup command. Test builds may take
/// them from the environment; packaged builds never do.
fn launch_paths() -> (PathBuf, PathBuf, PathBuf) {
    #[allow(unused_mut)]
    let mut paths = (
        PathBuf::from("labwc"),
        PathBuf::from(LABWC_CONFIG_DIR),
        PathBuf::from(SESSION_START),
    );
    #[cfg(feature = "test-hooks")]
    {
        let get = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if let Some(p) = get("PIKKO_SESSION_LABWC") {
            paths.0 = p;
        }
        if let Some(p) = get("PIKKO_SESSION_LABWC_CONFIG") {
            paths.1 = p;
        }
        if let Some(p) = get("PIKKO_SESSION_START") {
            paths.2 = p;
        }
    }
    paths
}

fn main() {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| fail("XDG_RUNTIME_DIR is not set"));
    let wl = wl_dir(&runtime);
    if let Err(e) = ensure_private_dir(&wl) {
        fail(&format!("can't prepare {}: {e}", wl.display()));
    }

    let mut env = session_env(gnome_xkb_layout().as_ref());
    env.push(("PIKKO_WL_DIR".into(), wl.display().to_string()));

    // Registered before labwc starts, so no signal is lost in between.
    let mut signals = Signals::new([SIGTERM, SIGHUP, SIGINT])
        .unwrap_or_else(|e| fail(&format!("can't watch signals: {e}")));

    let (labwc, config, start) = launch_paths();
    let mut child = Command::new(&labwc)
        .arg("-C")
        .arg(&config)
        .arg("-s")
        .arg(&start)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .spawn()
        .unwrap_or_else(|e| fail(&format!("can't start {}: {e}", Path::new(&labwc).display())));
    let pid = child.id() as libc::pid_t;

    std::thread::spawn(move || {
        for sig in signals.forever() {
            // SAFETY: kill has no memory-safety preconditions. labwc is not
            // reaped before the main thread's wait returns, so the pid is
            // still labwc's.
            unsafe {
                libc::kill(pid, sig);
            }
        }
    });

    let status = child
        .wait()
        .unwrap_or_else(|e| fail(&format!("lost labwc: {e}")));
    let code = match status.code() {
        Some(c) => c,
        None => {
            use std::os::unix::process::ExitStatusExt;
            128 + status.signal().unwrap_or(0)
        }
    };
    std::process::exit(code);
}
