//! `org.pikkoos.Shell1`, the shell's own D-Bus interface (on the shell's
//! name `org.pikkoos.Shell`, at `/org/pikkoos/Shell1`), and the verbs of
//! `pikko-shellctl`, one per method. Keyboard shortcuts in labwc's
//! `rc.xml` run `pikko-shellctl <verb>`; nothing takes free-form input.
//! Later tasks add one method (and its verb) per shortcut.

pub const BUS_NAME: &str = "org.pikkoos.Shell";
pub const PATH: &str = "/org/pikkoos/Shell1";
pub const INTERFACE: &str = "org.pikkoos.Shell1";

/// The interface, as the shell registers it.
pub const XML: &str = r#"<node>
  <interface name="org.pikkoos.Shell1">
    <method name="FocusAskBar"/>
  </interface>
</node>"#;

/// A `pikko-shellctl` verb: exactly one `Shell1` method, no arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verb {
    /// Super (tap): the keyboard goes to the dock's ask bar.
    FocusAskBar,
}

impl Verb {
    pub const ALL: &'static [Verb] = &[Verb::FocusAskBar];

    /// The verb as typed: the method's name in kebab case.
    pub fn name(self) -> &'static str {
        match self {
            Verb::FocusAskBar => "focus-ask-bar",
        }
    }

    /// The `Shell1` method it calls.
    pub fn method(self) -> &'static str {
        match self {
            Verb::FocusAskBar => "FocusAskBar",
        }
    }

    pub fn from_name(name: &str) -> Option<Verb> {
        Verb::ALL.iter().copied().find(|v| v.name() == name)
    }

    pub fn from_method(method: &str) -> Option<Verb> {
        Verb::ALL.iter().copied().find(|v| v.method() == method)
    }
}

/// `pikko-shellctl open-terminal` is not a `Shell1` method: it is the safe
/// desktop's fallback (labwc's root menu) and must work with the shell dead,
/// so the tool itself starts the terminal.
pub const OPEN_TERMINAL: &str = "open-terminal";

/// The terminals `open-terminal` tries, in order, by desktop id.
pub const TERMINALS: [&str; 3] = [
    "org.gnome.Ptyxis.desktop",
    "org.gnome.Terminal.desktop",
    "foot.desktop",
];

/// The first of [`TERMINALS`] that `installed` accepts.
pub fn first_terminal(installed: impl Fn(&str) -> bool) -> Option<&'static str> {
    TERMINALS.iter().copied().find(|id| installed(id))
}

/// The apps' socket name in `pikko/apps.env` (`WAYLAND_DISPLAY=wayland-<N>`,
/// written by pikko-session-start). Anything else is refused, so a damaged
/// file never yields a path or another socket.
pub fn apps_display(apps_env: &str) -> Option<String> {
    let name = apps_env
        .trim_end_matches('\n')
        .strip_prefix("WAYLAND_DISPLAY=")?;
    let n = name.strip_prefix("wayland-")?;
    (!n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
        .then(|| name.to_string())
}

/// Variables a terminal may keep from labwc's environment, besides the
/// prefixes in [`TERMINAL_ENV_PREFIXES`]: the ordinary session variables and
/// the harmless ones `pikko-session-start` imports. Everything else is
/// dropped: `PIKKO_*` (the real socket's folder), `WAYLAND_SOCKET`,
/// `LABWC_*` and the rest of the compositor's private variables.
pub const TERMINAL_ENV_KEEP: &[&str] = &[
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "PATH",
    "LANG",
    "LANGUAGE",
    "TERM",
    "DBUS_SESSION_BUS_ADDRESS",
    // Xwayland's display, which pikko-session-start imports too.
    "DISPLAY",
    // The toolkit hints pikko-session sets.
    "MOZ_ENABLE_WAYLAND",
    "QT_QPA_PLATFORM",
    "ELECTRON_OZONE_PLATFORM_HINT",
];
pub const TERMINAL_ENV_PREFIXES: &[&str] = &["LC_", "XDG_", "XCURSOR_"];
/// `XDG_*` names that are one-time tokens, never inherited.
const TERMINAL_ENV_DROP: &[&str] = &["XDG_ACTIVATION_TOKEN"];

/// Whether a terminal gets the variable NAME from labwc's environment.
pub fn terminal_env_keeps(name: &str) -> bool {
    !TERMINAL_ENV_DROP.contains(&name)
        && (TERMINAL_ENV_KEEP.contains(&name)
            || TERMINAL_ENV_PREFIXES.iter().any(|p| name.starts_with(p)))
}

/// The environment a terminal gets: the allowlisted part of BASE, with
/// `WAYLAND_DISPLAY` set to the apps' socket. The real socket labwc's child
/// inherited never reaches it. An error when the apps' socket is the very
/// one BASE names (then `apps.env` is wrong and nothing may start).
///
/// A D-Bus-activatable terminal (Ptyxis, GNOME Terminal) is started by its
/// own service and gets the session's activation environment instead, which
/// `pikko-session-start` set to the apps' socket (checked on the founder VM).
pub fn terminal_env(
    base: &[(String, String)],
    apps_display: &str,
) -> Result<Vec<(String, String)>, &'static str> {
    let inherited = base
        .iter()
        .find(|(k, _)| k == "WAYLAND_DISPLAY")
        .map(|(_, v)| v.as_str());
    let same = |v: &str| v == apps_display || v.rsplit('/').next() == Some(apps_display);
    if inherited.is_some_and(same) {
        return Err("the apps' screen socket is the compositor's own");
    }
    let mut env: Vec<(String, String)> = base
        .iter()
        .filter(|(k, _)| terminal_env_keeps(k))
        .cloned()
        .collect();
    env.push(("WAYLAND_DISPLAY".into(), apps_display.into()));
    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn terminal_gets_the_apps_socket_not_the_real_one() {
        let base = kv(&[
            ("WAYLAND_DISPLAY", "/run/user/1000/pikko-wl/real"),
            ("HOME", "/home/u"),
        ]);
        let env = terminal_env(&base, "wayland-1").unwrap();
        let wl: Vec<_> = env.iter().filter(|(k, _)| k == "WAYLAND_DISPLAY").collect();
        assert_eq!(wl.len(), 1);
        assert_eq!(wl[0].1, "wayland-1");
        assert!(env.iter().any(|(k, v)| k == "HOME" && v == "/home/u"));
        assert!(!env.iter().any(|(_, v)| v.contains("pikko-wl")));
    }

    #[test]
    fn terminal_environment_is_an_allowlist() {
        let base = kv(&[
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("PIKKO_WL_DIR", "/run/user/1000/pikko-wl"),
            ("WAYLAND_SOCKET", "7"),
            ("LABWC_PID", "123"),
            ("LABWC_UPDATE_ACTIVATION_ENV", "false"),
            ("XDG_ACTIVATION_TOKEN", "tok"),
            ("SECRET_THING", "x"),
            ("HOME", "/home/u"),
            ("PATH", "/usr/bin"),
            ("LC_ALL", "C"),
            ("LANG", "en_GB.UTF-8"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
            ("XDG_CURRENT_DESKTOP", "Pikko:wlroots"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
            ("DISPLAY", ":0"),
            ("XCURSOR_SIZE", "24"),
        ]);
        let env = terminal_env(&base, "wayland-1").unwrap();
        let names: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
        for gone in [
            "PIKKO_WL_DIR",
            "WAYLAND_SOCKET",
            "LABWC_PID",
            "LABWC_UPDATE_ACTIVATION_ENV",
            "XDG_ACTIVATION_TOKEN",
            "SECRET_THING",
        ] {
            assert!(!names.contains(&gone), "{gone} must not reach the terminal");
        }
        for kept in [
            "HOME",
            "PATH",
            "LC_ALL",
            "LANG",
            "XDG_RUNTIME_DIR",
            "XDG_CURRENT_DESKTOP",
            "DBUS_SESSION_BUS_ADDRESS",
            "DISPLAY",
            "XCURSOR_SIZE",
            "WAYLAND_DISPLAY",
        ] {
            assert!(names.contains(&kept), "{kept} must stay");
        }
    }

    #[test]
    fn terminal_refuses_when_the_apps_socket_is_the_compositors() {
        let base = kv(&[("WAYLAND_DISPLAY", "wayland-1")]);
        assert!(terminal_env(&base, "wayland-1").is_err());
        let base = kv(&[("WAYLAND_DISPLAY", "/run/user/1000/pikko-wl/wayland-1")]);
        assert!(terminal_env(&base, "wayland-1").is_err());
    }

    #[test]
    fn apps_display_accepts_only_a_socket_name() {
        assert_eq!(
            apps_display("WAYLAND_DISPLAY=wayland-1\n").as_deref(),
            Some("wayland-1")
        );
        for bad in [
            "",
            "WAYLAND_DISPLAY=\n",
            "WAYLAND_DISPLAY=/run/x/wayland-1",
            "WAYLAND_DISPLAY=wayland-0/../x",
            "WAYLAND_DISPLAY=wayland-",
            "X=wayland-1",
            "WAYLAND_DISPLAY=wayland-1\nFOO=1",
        ] {
            assert_eq!(apps_display(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn first_installed_terminal_wins_in_preference_order() {
        assert_eq!(first_terminal(|_| true), Some("org.gnome.Ptyxis.desktop"));
        assert_eq!(
            first_terminal(|id| id != "org.gnome.Ptyxis.desktop"),
            Some("org.gnome.Terminal.desktop")
        );
        assert_eq!(
            first_terminal(|id| id == "foot.desktop"),
            Some("foot.desktop")
        );
        assert_eq!(first_terminal(|_| false), None);
    }
}
