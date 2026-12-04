//! Wi-Fi's password prompt: [`ask`] keeps its signature and is a thin
//! wrapper over the native card ([`super::prompt`]).

use gtk4::glib;
use pikko_shell_core::wifi::prompt_label;
use secrecy::ExposeSecret;

use super::prompt::{self, PromptKind, PromptResult, PromptSpec};

/// The prompt's layer-shell namespace.
pub use super::prompt::NAMESPACE;

/// The prompt's window while one is open (for protected-surface
/// registration and the test hooks).
pub use super::prompt::current;

/// Shows the prompt for `network_name` under `title`. Resolves to the
/// typed text on Connect, `None` on Cancel, Esc or the prompt going away.
/// Dropping the future closes the prompt.
pub fn ask(
    title: &str,
    network_name: &str,
) -> impl Future<Output = Option<glib::GString>> + 'static {
    let spec = PromptSpec {
        kind: PromptKind::WifiPassword,
        title: title.to_owned(),
        body: String::new(),
        app_name: None,
        note: None,
        confirm_label: "Connect".to_owned(),
        cancel_label: "Cancel".to_owned(),
        want_password: true,
        password_label: prompt_label(network_name),
        confirm_password: false,
        choice_label: None,
    };
    async move {
        match prompt::show(spec).await {
            PromptResult::Password(p) => Some(glib::GString::from(p.expose_secret())),
            PromptResult::Confirmed
            | PromptResult::Cancelled
            | PromptResult::Answered { .. } => None,
        }
    }
}
