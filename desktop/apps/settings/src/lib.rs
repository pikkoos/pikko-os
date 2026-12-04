//! Pikko Settings' backend: one Rust module per page behind small port
//! traits ([`ports`]), so the logic runs against fakes in unit tests and
//! against the real system in `pikko-app settings`.
//!
//! This crate links GIO (D-Bus, gsettings) but never GTK, WebKit or the
//! layer-shell: the host (`pikko-app`) owns every window, and this crate only
//! answers the page's calls. The host's `AppBackend` lives in the `pikko-app`
//! binary, which cannot be a dependency of a library, so the host wraps
//! [`SettingsBackend`] in a thin adapter.

pub mod ports;
pub mod shellport;

use std::rc::Rc;

use pikko_app_bridge::AppCall;
use serde_json::Value;

pub use ports::ShellPort;

/// The system as Settings sees it, one port per kind of thing. Later tasks
/// add fields.
#[derive(Clone)]
pub struct Ports {
    pub shell: Rc<dyn ShellPort>,
}

impl Ports {
    /// The real system.
    pub fn production() -> Ports {
        Ports {
            shell: Rc::new(shellport::ZbusShell::new()),
        }
    }
}

pub struct SettingsBackend {
    ports: Ports,
}

impl SettingsBackend {
    pub fn new(ports: Ports) -> SettingsBackend {
        SettingsBackend { ports }
    }

    pub fn ports(&self) -> &Ports {
        &self.ports
    }

    /// One call from the Settings page that the host did not answer itself.
    /// Errors are plain words for the person. Each page's task adds its calls
    /// here, inside its own namespace.
    pub async fn handle(&self, call: AppCall) -> Result<Value, String> {
        let _ = call;
        Err("That isn't in this preview of Pikko yet.".into())
    }
}
