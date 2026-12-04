//! The lock screen stopgap (design 9.1.5) until sub-project 3's
//! `pikko-lock`: swaylock with Pikko's colours, and logind's `LockedHint`
//! around it (ruling P6). [`lock_now`] is the one way in: Super+L
//! (`Shell1.Lock`), the menu bar's and the command bar's Lock, and logind's
//! `Lock` signal for this session ([`watch_logind`]).
//!
//! 1. The notification hold for the lock goes on, and the session's
//!    `LockedHint` is set true (agentd's locked mode follows it).
//! 2. swaylock runs under `pikko-lock-stopgap`
//!    ([`pikko_shell_core::lock::HELPER`], started through GIO with no
//!    arguments and no shell, with the shell's own environment: swaylock
//!    needs the compositor's real socket for ext-session-lock, which the
//!    apps' socket hides). The helper runs swaylock's fixed command line
//!    ([`pikko_shell_core::lock::swaylock_argv`]) as its child subreaper:
//!    `swaylock -f` forks once the screen is locked, and what it leaves (the
//!    lock screen and its password helper) becomes the helper's children,
//!    all reaped there. It prints `locked`, then exits with how the lock
//!    ended. The shell itself is never a subreaper, so the apps and
//!    processes it starts are reaped exactly as before.
//! 3. Only "locked" followed by exit 0 (the lock screen exited 0: unlocked)
//!    sets `LockedHint` false and the hold off. A crash keeps both (fail
//!    closed) and starts swaylock again a few times; a lock that never came
//!    up, or one that can't be followed, keeps both.
//!
//! The helper and swaylock are not put in a scope of their own: if the
//! shell dies, systemd stops them with the shell, the compositor keeps the
//! screen locked, and the restarted shell finds `LockedHint` true and
//! starts it again. Stopped (SIGTERM, also the shell's backstop below), the
//! helper ends and reaps swaylock before it exits.
//!
//! Idle lock and lock-before-sleep wait for `pikko-lock` (sub-project 3).

use std::cell::RefCell;
use std::ffi::OsStr;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{gio, glib};
use pikko_shell_core::lock::{self as core, Ended, Lock, Next};

use crate::services::logind;

/// Turns the notification hold for the lock on or off.
type Hold = Box<dyn Fn(bool)>;

/// How much longer than the helper's own deadline the shell waits.
const HELPER_GRACE: Duration = Duration::from_secs(5);

thread_local! {
    static LOCK: RefCell<Lock> = RefCell::new(Lock::default());
    static HOLD: RefCell<Option<Hold>> = const { RefCell::new(None) };
}

/// `f` turns the notification hold for the lock on or off.
pub fn on_hold(f: impl Fn(bool) + 'static) {
    HOLD.with_borrow_mut(|h| *h = Some(Box::new(f)));
}

fn hold(on: bool) {
    HOLD.with_borrow(|h| {
        if let Some(f) = h {
            f(on);
        }
    });
}

/// Locks the screen (see the module notes). Returns at once; nothing
/// happens when a lock screen is already starting or up. Main loop only.
pub fn lock_now() {
    if !LOCK.with_borrow_mut(|l| l.request()) {
        return;
    }
    glib::MainContext::default().spawn_local(run());
}

/// Answers logind's `Lock` signal for this session, and locks again at
/// start when the session is still marked locked.
pub fn watch_logind() {
    glib::MainContext::default().spawn_local(logind::watch_lock_requests(lock_now));
}

/// One lock, from the hint going true until it is cleared or left set.
async fn run() {
    loop {
        hold(true);
        if let Err(e) = logind::set_locked_hint(true).await {
            // The screen still locks; agentd may not know (logged once per lock).
            eprintln!("pikko-shell: LockedHint not set: {e}");
        }
        let how = lock_screen().await;
        let next = LOCK.with_borrow_mut(|l| l.ended(how, Instant::now()));
        match next {
            Next::ClearHint => {
                if let Err(e) = logind::set_locked_hint(false).await {
                    eprintln!("pikko-shell: LockedHint not cleared: {e}");
                }
                hold(false);
                return;
            }
            Next::Relaunch => {
                eprintln!(
                    "pikko-shell: the lock screen stopped without an unlock; starting it again"
                );
            }
            Next::StayLocked => {
                eprintln!(
                    "pikko-shell: the lock screen ended without an unlock ({how:?}); the session stays marked locked"
                );
                return;
            }
        }
    }
}

/// The helper's path (test builds: `PIKKO_TEST_LOCK_HELPER`, the one just
/// built).
fn helper() -> String {
    #[cfg(feature = "test-hooks")]
    if let Some(p) = std::env::var("PIKKO_TEST_LOCK_HELPER")
        .ok()
        .filter(|p| p.starts_with('/'))
    {
        return p;
    }
    core::HELPER.to_owned()
}

/// Asks the helper to stop: it ends swaylock and reaps it before it exits
/// (within `STOP_GRACE`), so nothing it started outlives it. Killed if it
/// hasn't gone a while after.
fn stop_helper(sub: &gio::Subprocess) {
    sub.send_signal(libc::SIGTERM);
    let sub = sub.clone();
    // Nothing happens if it has exited by then.
    glib::timeout_add_local_once(core::STOP_GRACE + HELPER_GRACE, move || sub.force_exit());
}

/// Runs the lock screen (through the helper) until it ends, and says how.
async fn lock_screen() -> Ended {
    let path = helper();
    let sub = match gio::Subprocess::newv(&[OsStr::new(&path)], gio::SubprocessFlags::STDOUT_PIPE) {
        Ok(sub) => sub,
        Err(e) => {
            eprintln!("pikko-shell: the lock screen didn't start: {e}");
            return Ended::NotStarted;
        }
    };
    // The helper says "locked" within LOCK_TIMEOUT or gives up by itself;
    // this is only a backstop.
    let said_locked = match sub.stdout_pipe() {
        Some(out) => {
            let lines = gio::DataInputStream::new(&out);
            let read = lines.read_line_utf8_future(glib::Priority::DEFAULT);
            match glib::future_with_timeout(core::LOCK_TIMEOUT + HELPER_GRACE, read).await {
                Ok(Ok(Some(line))) => line.as_str() == core::LOCKED_LINE,
                Ok(_) => false,
                Err(_) => {
                    eprintln!("pikko-shell: the lock screen didn't come up in time");
                    stop_helper(&sub);
                    false
                }
            }
        }
        None => false,
    };
    if said_locked {
        LOCK.with_borrow_mut(|l| l.started());
    }
    let code = match sub.wait_future().await {
        Ok(()) if sub.has_exited() => Some(sub.exit_status()),
        _ => None,
    };
    core::ended_from_helper(code, said_locked)
}
