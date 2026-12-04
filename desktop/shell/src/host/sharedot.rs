//! The menu bar's sharing dot (reason `Shared`): on while another program
//! is sharing the screen through the portal. `pw-dump` (fixed arguments,
//! nothing from the network) is looked at every `POLL_EVERY`; a failed or
//! slow look counts as not sharing.

use std::rc::Rc;

use gtk4::glib;
use pikko_shell_core::sharing::POLL_EVERY;

use super::Host;
use crate::services::computer_control::screen_shared_now;

impl Host {
    /// Starts the watch (once, at startup; it ends with the shell).
    pub fn start_share_dot(self: &Rc<Self>) {
        let host = Rc::downgrade(self);
        glib::timeout_add_local(POLL_EVERY, move || {
            let Some(host) = host.upgrade() else {
                return glib::ControlFlow::Break;
            };
            glib::MainContext::default().spawn_local(async move {
                let shared = screen_shared_now().await;
                if host.menubar.borrow_mut().set_shared(shared) {
                    host.menubar_changed();
                }
            });
            glib::ControlFlow::Continue
        });
    }
}
