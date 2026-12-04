//! The swaylock stopgap (Task 23, ruling P6): the fixed command line, and
//! what the shell does when a lock screen ends. Only a lock screen that
//! exited by itself with status 0 (the user unlocked) clears logind's
//! `LockedHint`; anything else keeps the session locked (fail closed).

use std::time::{Duration, Instant};

use pikko_shell_core::lock::{
    Children, Ended, Lock, MAX_RELAUNCHES, Next, Phase, RELAUNCH_WINDOW, SWAYLOCK, swaylock_argv,
    swaylock_children, unlocked,
};

#[test]
fn swaylock_runs_with_exactly_the_briefed_arguments() {
    assert_eq!(SWAYLOCK, "/usr/bin/swaylock");
    assert_eq!(
        swaylock_argv(),
        [
            "/usr/bin/swaylock",
            "-f",
            "-c",
            "0B1520",
            "--inside-color",
            "0B1520CC",
            "--ring-color",
            "9FD3FF",
            "--key-hl-color",
            "FF8A66",
            "--text-color",
            "EAF0F5",
            "--font",
            "Inter",
        ]
    );
}

#[test]
fn only_a_clean_exit_counts_as_unlocked() {
    // waitpid statuses: exited 0, exited 1, killed by SIGKILL, SIGSEGV with
    // a core, SIGTERM (systemd would call that clean; the lock didn't end
    // with an unlock, so it isn't), stopped.
    assert!(unlocked(0));
    assert!(!unlocked(1 << 8));
    assert!(!unlocked(2 << 8));
    assert!(!unlocked(9));
    assert!(!unlocked(11 | 0x80));
    assert!(!unlocked(15));
    assert!(!unlocked(0x137f));
}

#[test]
fn one_lock_at_a_time() {
    let mut lock = Lock::default();
    assert_eq!(lock.phase(), Phase::Idle);
    assert!(lock.request(), "the first request starts swaylock");
    assert_eq!(lock.phase(), Phase::Starting);
    assert!(
        !lock.request(),
        "Super+L twice, or logind's Lock echoing ours"
    );
    lock.started();
    assert_eq!(lock.phase(), Phase::Locked);
    assert!(!lock.request(), "already locked");
}

#[test]
fn an_unlock_clears_the_hint() {
    let now = Instant::now();
    let mut lock = Lock::default();
    assert!(lock.request());
    lock.started();
    assert_eq!(lock.ended(Ended::Unlocked, now), Next::ClearHint);
    assert_eq!(lock.phase(), Phase::Idle);
    assert!(lock.request(), "and the next lock starts afresh");
}

#[test]
fn a_lock_that_never_came_up_stays_locked() {
    // swaylock missing, refused by the compositor, or too slow: the screen
    // isn't locked, but nothing says it is unlocked either.
    let now = Instant::now();
    let mut lock = Lock::default();
    assert!(lock.request());
    assert_eq!(lock.ended(Ended::NotStarted, now), Next::StayLocked);
    assert_eq!(lock.phase(), Phase::Idle, "a later Super+L tries again");
    assert!(lock.request());
}

#[test]
fn a_lock_screen_that_cannot_be_followed_stays_locked() {
    let now = Instant::now();
    let mut lock = Lock::default();
    assert!(lock.request());
    lock.started();
    assert_eq!(lock.ended(Ended::Lost, now), Next::StayLocked);
    assert_eq!(lock.phase(), Phase::Idle);
}

#[test]
fn a_crash_starts_the_lock_screen_again_a_few_times_then_stays_locked() {
    let t0 = Instant::now();
    let mut lock = Lock::default();
    assert!(lock.request());
    lock.started();
    for i in 0..MAX_RELAUNCHES {
        let now = t0 + Duration::from_secs(i as u64);
        assert_eq!(lock.ended(Ended::Crashed, now), Next::Relaunch, "crash {i}");
        assert_eq!(lock.phase(), Phase::Starting, "a relaunch is under way");
        assert!(!lock.request());
        lock.started();
    }
    let now = t0 + Duration::from_secs(MAX_RELAUNCHES as u64);
    assert_eq!(lock.ended(Ended::Crashed, now), Next::StayLocked);
    assert_eq!(lock.phase(), Phase::Idle);

    // Crashes spread out over more than the window each get a relaunch.
    let mut lock = Lock::default();
    assert!(lock.request());
    lock.started();
    for i in 0..(MAX_RELAUNCHES * 3) {
        let now = t0 + RELAUNCH_WINDOW * (i as u32 + 1);
        assert_eq!(lock.ended(Ended::Crashed, now), Next::Relaunch, "crash {i}");
        lock.started();
    }
    // A clean unlock forgets the crashes.
    let now = t0 + RELAUNCH_WINDOW * 100;
    assert_eq!(lock.ended(Ended::Unlocked, now), Next::ClearHint);
}

#[test]
fn the_lock_screens_own_process_is_found_by_its_parent() {
    // /proc/<pid>/stat as the kernel writes it ("pid (comm) state ppid pgrp
    // session ..."); a name may hold spaces and parentheses. `swaylock -f`
    // forks once it has locked the screen; the lock screen calls setsid()
    // (it leads its own session), and swaylock's password helper, forked
    // earlier, stays in the first one's session. Once the first process
    // exits, both are the shell's children (it is their subreaper).
    let me = 500;
    let parent = 600;
    let stat = |pid: i32, comm: &str, ppid: i32, sid: i32| {
        (
            pid,
            format!("{pid} ({comm}) S {ppid} {sid} {sid} 0 -1 4194368"),
        )
    };
    let procs = vec![
        stat(1, "systemd", 0, 1),
        stat(600, "swaylock", 1, 1),
        stat(601, "swaylock", me, 1),
        stat(602, "swaylock", me, 602),
        stat(603, "swaylock x", me, 603),
        stat(604, "swaylock) S 500 604 (", 1, 1),
        stat(605, "swaylock", 77, 605),
    ];
    assert_eq!(
        swaylock_children(procs, me, parent),
        Children {
            lock_screen: Some(602),
            helpers: vec![601]
        }
    );
    // Not the first process itself, nor anyone else's.
    assert_eq!(
        swaylock_children(vec![stat(600, "swaylock", me, 600)], me, parent),
        Children::default()
    );
    assert_eq!(
        swaylock_children(vec![stat(605, "swaylock", 77, 605)], me, parent),
        Children::default()
    );
    // Two session leaders: which one locks the screen is unknown (both are
    // still reaped).
    let two = vec![
        stat(602, "swaylock", me, 602),
        stat(606, "swaylock", me, 606),
    ];
    assert_eq!(
        swaylock_children(two, me, parent),
        Children {
            lock_screen: None,
            helpers: vec![602, 606]
        }
    );
    // Garbage never matches.
    assert_eq!(
        swaylock_children(
            vec![(9, "9 swaylock S 500 9 9".to_owned()), (10, String::new())],
            me,
            parent
        ),
        Children::default()
    );
}

/// The lock helper (`pikko-lock-stopgap`, the subreaper for swaylock, so the
/// shell itself never is one): what it saw, from the children it reaped,
/// to its exit code; and the shell's reading of that code.
#[test]
fn the_helper_reaps_everything_and_reports_how_the_lock_ended() {
    use pikko_shell_core::lock::{Reaped, Watch, ended_from_helper, helper_code};
    let first = 10;
    let kids = |lock: Option<i32>, helpers: Vec<i32>| Children {
        lock_screen: lock,
        helpers,
    };

    // Locked, then unlocked: swaylock's helper (11) may go before or after.
    let mut w = Watch::new(first);
    assert_eq!(w.reaped(first, 0), Reaped::Locked);
    w.found(kids(Some(12), vec![11]));
    assert_eq!(w.reaped(11, 0), Reaped::Nothing);
    assert_eq!(w.reaped(12, 0), Reaped::Nothing);
    assert_eq!(w.finish(), Ended::Unlocked);

    // The lock screen killed (SIGKILL) or crashing (SIGSEGV, core).
    for status in [9, 11 | 0x80, 1 << 8, 15] {
        let mut w = Watch::new(first);
        assert_eq!(w.reaped(first, 0), Reaped::Locked);
        w.found(kids(Some(12), vec![11]));
        w.reaped(12, status);
        w.reaped(11, 0);
        assert_eq!(w.finish(), Ended::Crashed, "{status}");
    }

    // swaylock couldn't lock (another lock screen holds the screen: 2).
    let mut w = Watch::new(first);
    assert_eq!(w.reaped(first, 2 << 8), Reaped::Nothing);
    w.reaped(11, 0);
    assert_eq!(w.finish(), Ended::NotStarted);
    // Killed before it locked (the helper's timeout).
    let mut w = Watch::new(first);
    assert_eq!(w.reaped(first, 9), Reaped::Nothing);
    assert_eq!(w.finish(), Ended::NotStarted);
    // Locked, but no lock screen found among the children.
    let mut w = Watch::new(first);
    assert_eq!(w.reaped(first, 0), Reaped::Locked);
    w.found(kids(None, vec![11, 12]));
    w.reaped(11, 0);
    w.reaped(12, 0);
    assert_eq!(w.finish(), Ended::Lost);
    // A child that isn't swaylock's (none should exist) changes nothing.
    let mut w = Watch::new(first);
    assert_eq!(w.reaped(99, 0), Reaped::Nothing);
    assert_eq!(w.reaped(first, 0), Reaped::Locked);
    w.found(kids(Some(12), vec![]));
    w.reaped(12, 0);
    assert_eq!(w.finish(), Ended::Unlocked);

    // Exit codes, both ways; the shell trusts "unlocked" only with the
    // "locked" line first, and reads anything unknown as not unlocked.
    for how in [
        Ended::Unlocked,
        Ended::Crashed,
        Ended::NotStarted,
        Ended::Lost,
    ] {
        let said_locked = how != Ended::NotStarted;
        assert_eq!(
            ended_from_helper(Some(i32::from(helper_code(how))), said_locked),
            how
        );
    }
    assert_eq!(helper_code(Ended::Unlocked), 0);
    assert_eq!(ended_from_helper(Some(0), false), Ended::NotStarted);
    assert_eq!(
        ended_from_helper(None, true),
        Ended::Lost,
        "the helper was killed"
    );
    assert_eq!(ended_from_helper(None, false), Ended::NotStarted);
    assert_eq!(ended_from_helper(Some(77), true), Ended::Lost);
    assert_eq!(ended_from_helper(Some(77), false), Ended::NotStarted);
}

/// The notification hold for the lock (`HoldReason::Locked`): only the lock
/// service sets and clears it while its lock screen runs. logind's
/// `LockedHint` (the shell's own, or anyone's) may turn it on, but never
/// off while the lock service holds it.
#[test]
fn logind_hint_cannot_clear_the_lock_services_hold() {
    use pikko_shell_core::lock::LockedHold;
    let mut h = LockedHold::default();
    assert!(!h.held());
    // Super+L: the service holds first, then sets the hint true.
    assert!(h.service(true));
    assert!(h.hint(true));
    // Something else clears the hint while swaylock runs: still held.
    assert!(h.hint(false), "logind can't clear the lock service's hold");
    // The user unlocks: the service clears the hint, then its hold.
    assert!(!h.service(false));
    // Locked by something else (the hint set at start): held until it
    // clears, with no lock service hold involved.
    assert!(h.hint(true));
    assert!(!h.hint(false));
    // A lock that ended without an unlock keeps the service's hold.
    assert!(h.service(true));
    assert!(h.hint(false));
}

/// pikko-lock-stopgap stopped (SIGTERM or SIGINT, the shell's backstop or
/// systemd): swaylock is asked to end, then killed if it hasn't, and every
/// child is reaped before the helper exits.
#[test]
fn a_stopped_helper_ends_swaylock_with_term_then_kill() {
    use pikko_shell_core::lock::{STOP_GRACE, StopSignal, stop_signal};
    assert_eq!(STOP_GRACE, Duration::from_secs(2));
    assert_eq!(stop_signal(Duration::ZERO), StopSignal::Term);
    assert_eq!(stop_signal(Duration::from_millis(1999)), StopSignal::Term);
    assert_eq!(stop_signal(STOP_GRACE), StopSignal::Kill);
    assert_eq!(stop_signal(Duration::from_secs(60)), StopSignal::Kill);
}
