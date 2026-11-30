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

/// The environment a terminal gets: BASE with `WAYLAND_DISPLAY` set to the
/// apps' socket. The real socket labwc's child inherited never reaches it.
pub fn terminal_env(base: &[(String, String)], apps_display: &str) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = base
        .iter()
        .filter(|(k, _)| k != "WAYLAND_DISPLAY")
        .cloned()
        .collect();
    env.push(("WAYLAND_DISPLAY".into(), apps_display.into()));
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_gets_the_apps_socket_not_the_real_one() {
        let base = vec![
            (
                "WAYLAND_DISPLAY".to_string(),
                "/run/user/1000/pikko-wl/real".to_string(),
            ),
            ("HOME".to_string(), "/home/u".to_string()),
        ];
        let env = terminal_env(&base, "wayland-1");
        let wl: Vec<_> = env.iter().filter(|(k, _)| k == "WAYLAND_DISPLAY").collect();
        assert_eq!(wl.len(), 1);
        assert_eq!(wl[0].1, "wayland-1");
        assert!(env.iter().any(|(k, v)| k == "HOME" && v == "/home/u"));
        assert!(!env.iter().any(|(_, v)| v.contains("pikko-wl")));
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
