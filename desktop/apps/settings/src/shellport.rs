//! The production [`ShellPort`]: `org.pikkoos.Shell1` on the session bus.
//!
//! Every call is one fixed method with a closed argument and a 2 second
//! timeout, and never starts the shell: a missing or stuck shell becomes the
//! plain sentence [`UNREACHABLE`], never a hang or a technical message.

use gio::glib::ToVariant;
use pikko_shell_core::shellctl::{BUS_NAME, CANNED_ASK, INTERFACE, PATH};
use pikko_syscore::canned::CannedAsk;

use crate::ports::ShellPort;

/// How long the shell has to answer.
pub const TIMEOUT_MS: i32 = 2000;

/// What the person sees when the shell is not there, or does not answer.
pub const UNREACHABLE: &str = "I couldn't reach the desktop just now.";

/// A canned ask as the shell expects it on the wire (`free-up-space`, …):
/// the only thing a `CannedAsk` call carries.
pub fn wire_name(kind: CannedAsk) -> String {
    match serde_json::to_value(kind) {
        Ok(serde_json::Value::String(s)) => s,
        // The type is a closed list of unit variants; this cannot happen.
        _ => String::new(),
    }
}

pub struct ZbusShell;

impl ZbusShell {
    pub fn new() -> ZbusShell {
        ZbusShell
    }
}

impl Default for ZbusShell {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellPort for ZbusShell {
    fn canned_ask(&self, kind: CannedAsk) -> Result<(), String> {
        let unreachable = |why: gio::glib::Error| {
            // For whoever debugs it; never shown, and holds no user text.
            gio::glib::g_debug!("pikko-settings", "Shell1.{CANNED_ASK}: {why}");
            UNREACHABLE.to_owned()
        };
        let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
            .map_err(unreachable)?;
        conn.call_sync(
            Some(BUS_NAME),
            PATH,
            INTERFACE,
            CANNED_ASK,
            Some(&(wire_name(kind),).to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .map(|_| ())
        .map_err(unreachable)
    }
}
