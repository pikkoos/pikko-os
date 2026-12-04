//! The ports Settings' pages talk to the system through. Each page's task
//! adds its trait here and a field to [`crate::Ports`]; production gets a real
//! implementation of each (D-Bus, gsettings, files) and a unit test gets a
//! fake, so no page's logic needs a bus or a screen.

use pikko_syscore::canned::CannedAsk;

/// The desktop shell (`org.pikkoos.Shell1`). Task 14 adds `heads` and
/// `reapply_displays`.
pub trait ShellPort {
    /// Asks the dock to send the assistant one of the fixed asks, as if the
    /// person had typed it. Only the ask's wire name travels; the shell
    /// accepts nothing outside the closed list.
    fn canned_ask(&self, kind: CannedAsk) -> Result<(), String>;
}
