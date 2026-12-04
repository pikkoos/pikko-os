//! Pikko Settings' backend: one Rust module per page behind small port
//! traits ([`ports`]), so the logic runs against fakes in unit tests and
//! against the real system in `pikko-app settings`.
//!
//! This crate links GIO (D-Bus, gsettings) but never GTK, WebKit or the
//! layer-shell: the host (`pikko-app`) owns every window, and this crate only
//! answers the page's calls. The host's `AppBackend` lives in the `pikko-app`
//! binary, which cannot be a dependency of a library, so the host wraps
//! [`SettingsBackend`] in a thin adapter.

pub mod backend;
pub mod ports;
pub mod shellport;

use std::rc::Rc;

use pikko_app_bridge::{AppCall, PrefValue};
use serde_json::Value;

pub use backend::EventSink;
pub use backend::prefs::{GSettingsStore, MemStore, PrefStore, Prefs};
pub use ports::ShellPort;

/// The system as Settings sees it, one port per kind of thing. Later tasks
/// add fields.
#[derive(Clone)]
pub struct Ports {
    pub shell: Rc<dyn ShellPort>,
    pub prefs: Rc<dyn PrefStore>,
}

impl Ports {
    /// The real system.
    pub fn production() -> Ports {
        Ports {
            shell: Rc::new(shellport::ZbusShell::new()),
            prefs: Rc::new(GSettingsStore::new()),
        }
    }
}

const PREFS_FAILED: &str = "I couldn't read that setting.";

pub struct SettingsBackend {
    ports: Ports,
    prefs: Prefs,
}

impl SettingsBackend {
    pub fn new(ports: Ports) -> SettingsBackend {
        let prefs = Prefs::new(ports.prefs.clone());
        SettingsBackend { ports, prefs }
    }

    /// Where this backend's events (`Pref`) go: the current window's page.
    /// The host sets it before it passes a call on.
    pub fn set_sink(&self, sink: Rc<dyn EventSink>) {
        self.prefs.set_sink(sink);
    }

    pub fn ports(&self) -> &Ports {
        &self.ports
    }

    /// One call from the Settings page that the host did not answer itself.
    /// Errors are plain words for the person. Each page's task adds its calls
    /// here, inside its own namespace.
    pub async fn handle(&self, call: AppCall) -> Result<Value, String> {
        match call {
            AppCall::PrefsGet { pref } => {
                let v = self.prefs.get(pref)?;
                serde_json::to_value(PrefValue::from_sys(&v)).map_err(|_| PREFS_FAILED.to_string())
            }
            AppCall::PrefsSet { pref, value } => {
                self.prefs
                    .set(pref, value.to_sys())
                    .map_err(|e| e.to_string())?;
                Ok(Value::Null)
            }
            _ => Err("That isn't in this preview of Pikko yet.".into()),
        }
    }
}
