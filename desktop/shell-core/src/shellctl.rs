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
