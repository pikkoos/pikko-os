//! The session's environment and its files in `$XDG_RUNTIME_DIR`.

use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use pikko_shell_core::layout::{XkbLayout, xkb_from_gnome_sources};

/// The systemd user target `pikko-session-start` starts and stops.
pub const SESSION_TARGET: &str = "pikko-session.target";

/// Where labwc's config lives, and the startup command labwc runs.
pub const LABWC_CONFIG_DIR: &str = "/usr/share/pikko/labwc";
pub const SESSION_START: &str = "/usr/libexec/pikko/pikko-session-start";

/// What `pikko-session` sets before it starts labwc: Pikko's desktop names,
/// toolkit hints for Wayland, and the keyboard layout from GNOME's setting
/// (when one was read).
pub fn session_env(xkb: Option<&XkbLayout>) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = [
        ("XDG_CURRENT_DESKTOP", "Pikko:wlroots"),
        ("XDG_SESSION_DESKTOP", "pikko"),
        ("MOZ_ENABLE_WAYLAND", "1"),
        ("QT_QPA_PLATFORM", "wayland;xcb"),
        ("ELECTRON_OZONE_PLATFORM_HINT", "auto"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    if let Some(xkb) = xkb {
        env.push(("XKB_DEFAULT_LAYOUT".into(), xkb.layouts.clone()));
        env.push(("XKB_DEFAULT_VARIANT".into(), xkb.variants.clone()));
    }
    env
}

/// GNOME's input sources as `gsettings` prints them (fixed argv), or `None`
/// when gsettings is missing or fails.
pub fn gnome_input_sources() -> Option<String> {
    let out = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.input-sources", "sources"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// The keyboard layout from GNOME's setting, if any.
pub fn gnome_xkb_layout() -> Option<XkbLayout> {
    xkb_from_gnome_sources(&gnome_input_sources()?)
}

/// `$XDG_RUNTIME_DIR/pikko`: trusted.env and the apps' socket.
pub fn pikko_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("pikko")
}

/// `$XDG_RUNTIME_DIR/pikko-wl`: where `pikko-labwc` puts the real socket
/// (exported to labwc as `PIKKO_WL_DIR`; stock labwc ignores it).
pub fn wl_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("pikko-wl")
}

/// The socket ordinary apps get: `$XDG_RUNTIME_DIR/pikko/apps-wayland`.
pub fn apps_socket(runtime_dir: &Path) -> PathBuf {
    pikko_dir(runtime_dir).join("apps-wayland")
}

/// `$XDG_RUNTIME_DIR/pikko/trusted.env`: the real display, read only by
/// trusted units through `EnvironmentFile=`.
pub fn trusted_env_path(runtime_dir: &Path) -> PathBuf {
    pikko_dir(runtime_dir).join("trusted.env")
}

/// Where the real socket is for a `WAYLAND_DISPLAY` value: an absolute
/// path is used as it is (pikko-labwc), a name is looked up in the runtime
/// folder (stock labwc), as libwayland does.
pub fn real_display_path(wayland_display: &str, runtime_dir: &Path) -> Option<PathBuf> {
    if wayland_display.is_empty() {
        return None;
    }
    let p = Path::new(wayland_display);
    if p.is_absolute() {
        Some(p.to_path_buf())
    } else {
        Some(runtime_dir.join(p))
    }
}

/// trusted.env's text: `WAYLAND_DISPLAY=<value as labwc gave it>`. A name
/// or an absolute path both work for the reader (libwayland resolves a
/// name against its own `XDG_RUNTIME_DIR`, which a user unit has).
/// Refuses values systemd's `EnvironmentFile=` would read differently
/// (line breaks, quotes, backslashes, leading space) or a NUL.
pub fn trusted_env_contents(wayland_display: &str) -> Option<String> {
    let ok = !wayland_display.is_empty()
        && !wayland_display.starts_with(char::is_whitespace)
        && !wayland_display
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '\'' || c == '\\');
    ok.then(|| format!("WAYLAND_DISPLAY={wayland_display}\n"))
}

/// What `pikko-session-start` imports into systemd and D-Bus activation, in
/// this order: `WAYLAND_DISPLAY` set to the apps' restricted socket, then
/// `XDG_CURRENT_DESKTOP`, `XDG_SESSION_ID` and `DISPLAY` from `get` (each
/// only when set and not empty).
pub fn imported_env(
    apps_socket: &Path,
    get: impl Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let mut env = vec![(
        "WAYLAND_DISPLAY".to_string(),
        apps_socket.display().to_string(),
    )];
    for key in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_ID", "DISPLAY"] {
        if let Some(v) = get(key).filter(|v| !v.is_empty()) {
            env.push((key.to_string(), v));
        }
    }
    env
}

/// Makes DIR a folder only this user can open (0700). An existing folder is
/// kept if it is a real folder owned by this user; its mode is set to 0700.
/// A symlink, a file, or another owner's folder is an error.
pub fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(dir)?;
            if !meta.file_type().is_dir() {
                return Err(io::Error::other(format!(
                    "{} is not a folder",
                    dir.display()
                )));
            }
            // SAFETY: getuid has no preconditions and cannot fail.
            if meta.uid() != unsafe { libc::getuid() } {
                return Err(io::Error::other(format!(
                    "{} belongs to another user",
                    dir.display()
                )));
            }
        }
        Err(e) => return Err(e),
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

/// Writes FILE with mode 0600 through a temporary file and a rename, so a
/// reader never sees half of it.
pub fn write_private_file(file: &Path, contents: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = file.with_extension("tmp");
    let _ = fs::remove_file(&tmp);
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(contents.as_bytes())?;
    f.sync_all()?;
    fs::rename(&tmp, file)
}
