//! Computer control's side of the host: the bar's state and what follows
//! from it (the menu bar's dot, the notification hold, the sharing poll),
//! the events the helper takes, and the guard. The D-Bus service is
//! `services::computer_control`; the pure parts are `pikko_shell_core::cc`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use pikko_shell_core::cc::{BarPress, CcError};
use pikko_shell_core::notify::HoldReason;

use super::Host;
use crate::native::secret_prompt;
use crate::services::computer_control::{POLKIT_APP_IDS, shared_now};

/// How often a session or look checks for a share.
const SHARE_EVERY: Duration = Duration::from_secs(2);
/// A share answer older than this is asked again.
const SHARE_FRESH: Duration = Duration::from_millis(2500);

/// What `Guard()` answers.
pub struct Guard {
    pub locked: bool,
    pub shared: bool,
    pub system_prompt: bool,
    pub protected_focus: bool,
    /// `(x, y, width, height, what)` in layout points.
    pub protected: Vec<(f64, f64, f64, f64, String)>,
}

impl Host {
    /// A call the service answered.
    pub fn cc_counted(&self) {
        self.cc_calls.set(self.cc_calls.get().saturating_add(1));
    }

    /// `Bar(state, text)`.
    pub fn cc_bar(self: &Rc<Self>, state: &str, text: &str) -> Result<(), CcError> {
        let view = self
            .cc
            .borrow_mut()
            .apply_bar(state, text, Instant::now())?;
        if self.menubar.borrow_mut().set_looking(view.looking) {
            self.menubar_changed();
        }
        self.notifications
            .set_hold(HoldReason::ComputerControl, view.hold);
        // Task 21 shows the bar itself from `view`.
        self.cc_poll(view.looking || view.bar);
        Ok(())
    }

    /// The events since the last call.
    pub fn cc_take_events(&self) -> Vec<String> {
        self.cc.borrow_mut().take_events()
    }

    /// A button on the bar was pressed (the bar is Task 21's).
    #[allow(dead_code)]
    pub fn cc_press(&self, what: BarPress) {
        self.cc.borrow_mut().on_bar_press(what);
    }

    /// The bar's state, as the test hooks name it.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn cc_state_name(&self) -> &'static str {
        self.cc.borrow().view().state.name()
    }

    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn cc_calls(&self) -> u32 {
        self.cc_calls.get()
    }

    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn cc_looking(&self) -> bool {
        self.cc.borrow().view().looking
    }

    /// Starts (or stops) asking about a share every [`SHARE_EVERY`]: only
    /// while a session or a look runs.
    fn cc_poll(self: &Rc<Self>, on: bool) {
        let mut timer = self.cc_poll_timer.borrow_mut();
        if !on {
            if let Some(id) = timer.take() {
                id.remove();
            }
            *self.cc_share.borrow_mut() = None;
            return;
        }
        if timer.is_some() {
            return;
        }
        self.cc_refresh_share();
        let host = Rc::downgrade(self);
        *timer = Some(glib::timeout_add_local(SHARE_EVERY, move || {
            match host.upgrade() {
                Some(host) => {
                    host.cc_refresh_share();
                    glib::ControlFlow::Continue
                }
                None => glib::ControlFlow::Break,
            }
        }));
    }

    fn cc_refresh_share(self: &Rc<Self>) {
        let host = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let shared = shared_now().await;
            if let Some(host) = host.upgrade()
                && host.cc_poll_timer.borrow().is_some()
            {
                *host.cc_share.borrow_mut() = Some((Instant::now(), shared));
            }
        });
    }

    /// `Guard()`: what computer control must check before it acts.
    pub async fn cc_guard(self: &Rc<Self>) -> Guard {
        let fresh = self
            .cc_share
            .borrow()
            .filter(|(at, _)| at.elapsed() < SHARE_FRESH)
            .map(|(_, shared)| shared);
        let shared = match fresh {
            Some(s) => s,
            None => {
                let s = shared_now().await;
                if self.cc_poll_timer.borrow().is_some() {
                    *self.cc_share.borrow_mut() = Some((Instant::now(), s));
                }
                s
            }
        };
        let snapshot = self.protected_snapshot();
        let system_prompt = secret_prompt::current().is_some_and(|w| w.is_mapped())
            || self
                .windows
                .borrow()
                .all()
                .iter()
                .any(|w| POLKIT_APP_IDS.contains(&w.app_id.as_str()));
        Guard {
            locked: self.notifications.holding(HoldReason::Locked),
            shared,
            system_prompt,
            protected_focus: snapshot.protected_focus,
            protected: snapshot
                .rects
                .into_iter()
                .map(|p| (p.rect.x, p.rect.y, p.rect.w, p.rect.h, p.what))
                .collect(),
        }
    }
}
