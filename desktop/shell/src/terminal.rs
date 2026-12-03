//! Starts a terminal on the apps' socket, for the safe desktop's two ways
//! in: `pikko-shellctl open-terminal` (labwc's root menu, Ctrl+Alt+T) and
//! pikko-safe's **Open Terminal**. Both work with the shell dead (ruling
//! P13), so this is not the shell's code: each binary includes this file.
//!
//! It starts the first installed terminal of a fixed list
//! ([`pikko_shell_core::shellctl::TERMINALS`]) by desktop id, with
//! `WAYLAND_DISPLAY` set to the apps' socket from `pikko/apps.env` and an
//! allowlisted environment: the real socket the caller inherited never
//! reaches the terminal. No shell runs and no arguments of ours are added.
//!
//! - **A D-Bus-activatable terminal** (Ptyxis, GNOME Terminal): GIO asks
//!   the bus, which starts it in a unit of its own.
//! - **Any other** (foot): systemd starts it as a transient service of its
//!   own (`app-pikko-<id>-<rand>.service`, `StartTransientUnit` with the
//!   entry's `Exec=` words as `ExecStart` and the allowlisted environment),
//!   so the terminal and every process it forks are in that unit's cgroup
//!   from their first instruction, never in the caller's (pikko-safe's unit
//!   stopping never takes a terminal with it).
//! - When systemd won't start it: `pikko-shellctl` (labwc's child, in the
//!   session's scope) lets GIO start it directly, so a terminal still opens
//!   in an emergency; pikko-safe doesn't (a terminal in its unit would die
//!   with the card) and says why instead.

use gio::prelude::*;
use pikko_shell_core::shellctl::{
    apps_display, exec_argv, first_terminal, terminal_env, terminal_unit_name, utf8_env,
};
use zbus::Variant;

/// How a terminal was started.
#[derive(Debug)]
pub enum Started {
    /// systemd runs it in a transient service of its own.
    Unit,
    /// The bus started it (D-Bus activation).
    Bus,
    /// GIO started it directly (systemd couldn't be asked).
    Direct,
}

/// Starts the terminal, or says in plain words why it didn't.
/// `direct_fallback`: GIO may start it itself when systemd won't.
pub async fn open_terminal(direct_fallback: bool) -> Result<Started, String> {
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
    if !dbus_activatable(info) {
        let words = info
            .commandline()
            .and_then(|c| c.to_str().map(str::to_owned))
            .and_then(|c| gio::glib::shell_parse_argv(c).ok())
            .map(|w| {
                w.iter()
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
            });
        let Some(argv) = words.as_deref().and_then(exec_argv) else {
            return Err(format!("can't read how to start {id}"));
        };
        let program =
            program_path(&argv[0], &env).ok_or_else(|| format!("{} is not installed", argv[0]))?;
        let unit = terminal_unit_name(id, gio::glib::random_int());
        match start_unit(&unit, id, &program, &argv, &env).await {
            Ok(()) => return Ok(Started::Unit),
            Err(e) if direct_fallback => eprintln!("no unit for {id} ({e}); starting it directly"),
            Err(e) => {
                eprintln!("no unit for {id}: {e}");
                return Err(format!("the system couldn't start {}", info.name()));
            }
        }
    }
    let bus = dbus_activatable(info);
    launch_with_gio(info, &env).map_err(|e| format!("can't start {id}: {e}"))?;
    Ok(if bus { Started::Bus } else { Started::Direct })
}

/// `DBusActivatable=true` in the entry (read from its file, which GIO
/// names).
fn dbus_activatable(info: &gio::AppInfo) -> bool {
    if info.find_property("filename").is_none() {
        return false;
    }
    let Some(file) = info.property::<Option<String>>("filename") else {
        return false;
    };
    let kf = gio::glib::KeyFile::new();
    kf.load_from_file(&file, gio::glib::KeyFileFlags::NONE)
        .is_ok()
        && kf
            .boolean("Desktop Entry", "DBusActivatable")
            .unwrap_or(false)
}

/// The program's absolute path: as written when it has a `/`, else the
/// first match in the allowlisted `PATH`.
fn program_path(program: &str, env: &[(String, String)]) -> Option<String> {
    if program.contains('/') {
        return std::path::Path::new(program)
            .is_absolute()
            .then(|| program.to_owned());
    }
    let path = env
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v.as_str())?;
    path.split(':')
        .filter(|d| d.starts_with('/'))
        .map(|d| std::path::Path::new(d).join(program))
        .find(|p| p.is_file())
        .and_then(|p| p.to_str().map(str::to_owned))
}

/// The transient service: the terminal's words as `ExecStart`, exactly the
/// allowlisted environment.
async fn start_unit(
    unit: &str,
    id: &str,
    program: &str,
    argv: &[String],
    env: &[(String, String)],
) -> zbus::Result<()> {
    let conn = zbus::Connection::session().await?;
    let exec: Vec<(String, Vec<String>, bool)> = vec![(program.to_owned(), argv.to_vec(), false)];
    let environment: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let props: Vec<(&str, Variant)> = vec![
        ("Description", Variant::from(format!("Pikko app: {id}"))),
        ("ExecStart", Variant::from(exec)),
        ("Environment", Variant::from(environment)),
        ("CollectMode", Variant::from("inactive-or-failed")),
    ];
    let aux: Vec<(&str, Vec<(&str, Variant)>)> = Vec::new();
    conn.call_method(
        Some("org.freedesktop.systemd1"),
        "/org/freedesktop/systemd1",
        Some("org.freedesktop.systemd1.Manager"),
        "StartTransientUnit",
        &(unit, "fail", props, aux),
    )
    .await?;
    Ok(())
}

/// GIO's own launch with only the allowlisted environment.
fn launch_with_gio(info: &gio::AppInfo, env: &[(String, String)]) -> Result<(), gio::glib::Error> {
    let ctx = gio::AppLaunchContext::new();
    for (k, _) in std::env::vars_os() {
        if !k
            .to_str()
            .is_some_and(|k| env.iter().any(|(ek, _)| ek == k))
        {
            ctx.unsetenv(k);
        }
    }
    for (k, v) in env {
        ctx.setenv(k, v);
    }
    info.launch(&[], Some(&ctx))
}
