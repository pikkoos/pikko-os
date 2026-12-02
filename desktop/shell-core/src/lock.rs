//! The lock screen stopgap (design 9.1.5; sub-project 3 brings
//! `pikko-lock`): swaylock with Pikko's colours, and what the shell does
//! when a lock screen ends (ruling P6).
//!
//! Before swaylock starts, the shell sets logind's `LockedHint` on its own
//! session (agentd's locked mode follows it, and notifications are held).
//! Only a lock screen that exited by itself with status 0, which swaylock
//! does once the user has unlocked, sets it back to false. Anything else
//! fails closed: a crash or a lock screen that never came up leaves the
//! hint true. A crashed lock screen is started again a few times
//! ([`MAX_RELAUNCHES`] within [`RELAUNCH_WINDOW`]), so the screen the
//! compositor keeps locked can still be unlocked.
//!
//! `swaylock -f` forks once the screen is locked and its first process
//! exits; the process left that leads its own session is the lock screen
//! (swaylock's password helper, forked earlier, stays too). Neither is the
//! shell's child. A small helper ([`HELPER`]) runs swaylock as its child
//! subreaper: both become its children ([`swaylock_children`]), it reaps
//! every one of them and exits with how the lock ended ([`Watch`],
//! [`helper_code`]). The shell only waits for the helper; it is never a
//! subreaper itself, so nothing else it starts is reaped any differently.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// swaylock, by its absolute path (never looked up in `PATH`).
pub const SWAYLOCK: &str = "/usr/bin/swaylock";

/// Its arguments, exactly: daemonize once locked, and Pikko's colours (ink,
/// sky, coral, mist) in Inter.
pub const SWAYLOCK_ARGS: [&str; 13] = [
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
];

/// The process name the kernel gives swaylock (`/proc/<pid>/stat`).
pub const SWAYLOCK_COMM: &str = "swaylock";

/// How long swaylock may take to lock the screen (its first process exits
/// then); longer counts as a lock that never came up.
pub const LOCK_TIMEOUT: Duration = Duration::from_secs(10);

/// A crashed lock screen is started again at most this many times ...
pub const MAX_RELAUNCHES: usize = 3;
/// ... within this long.
pub const RELAUNCH_WINDOW: Duration = Duration::from_secs(60);

/// The whole command line: [`SWAYLOCK`] then [`SWAYLOCK_ARGS`].
pub fn swaylock_argv() -> Vec<&'static str> {
    std::iter::once(SWAYLOCK).chain(SWAYLOCK_ARGS).collect()
}

/// Whether a lock screen's wait status (as `waitpid` reports it) means the
/// user unlocked: it exited by itself with status 0. A signal, even
/// SIGTERM, is not an unlock.
pub fn unlocked(wait_status: i32) -> bool {
    wait_status == 0
}

/// The name, parent and session of a process, from its `/proc/<pid>/stat`
/// text ("pid (comm) state ppid pgrp session ..."). The name may hold
/// spaces and parentheses: it runs to the last `)`.
fn comm_ppid_session(stat: &str) -> Option<(&str, i32, i32)> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let comm = stat.get(open + 1..close)?;
    let mut rest = stat.get(close + 1..)?.split_ascii_whitespace();
    let _state = rest.next()?;
    let ppid = rest.next()?.parse().ok()?;
    let _pgrp = rest.next()?;
    let session = rest.next()?.parse().ok()?;
    Some((comm, ppid, session))
}

/// What `swaylock -f` left once its first process exited.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Children {
    /// The lock screen: the one that called setsid() (it leads its own
    /// session). None when there is none, or more than one.
    pub lock_screen: Option<i32>,
    /// The other swaylock children (its password helper; every leader when
    /// there were several): reaped when they end, nothing more.
    pub helpers: Vec<i32>,
}

/// The swaylock processes whose parent is `me` (the lock helper, their
/// subreaper), from `(pid, /proc/<pid>/stat)` pairs, without `parent` (the
/// first process).
pub fn swaylock_children(
    procs: impl IntoIterator<Item = (i32, String)>,
    me: i32,
    parent: i32,
) -> Children {
    let mut leaders = Vec::new();
    let mut helpers = Vec::new();
    for (pid, stat) in procs {
        if pid == parent || pid == me {
            continue;
        }
        match comm_ppid_session(&stat) {
            Some((comm, ppid, session)) if comm == SWAYLOCK_COMM && ppid == me => {
                if session == pid {
                    leaders.push(pid);
                } else {
                    helpers.push(pid);
                }
            }
            _ => {}
        }
    }
    if leaders.len() == 1 {
        Children {
            lock_screen: leaders.pop(),
            helpers,
        }
    } else {
        helpers.extend(leaders);
        helpers.sort_unstable();
        Children {
            lock_screen: None,
            helpers,
        }
    }
}

/// The lock helper: the process that runs swaylock as its child subreaper
/// (so the shell never is one), reaps everything swaylock leaves, and says
/// how the lock ended. A fixed path, never looked up in `PATH`.
pub const HELPER: &str = "/usr/libexec/pikko/pikko-lock-stopgap";
/// What the helper prints on its stdout, once, when the screen is locked.
pub const LOCKED_LINE: &str = "locked";

/// The helper's exit code for how the lock ended.
pub fn helper_code(how: Ended) -> u8 {
    match how {
        Ended::Unlocked => 0,
        Ended::Crashed => 1,
        Ended::NotStarted => 2,
        Ended::Lost => 3,
    }
}

/// The shell's reading of the helper: its exit code (`None`: killed by a
/// signal) and whether it said the screen was locked. Only a "locked" line
/// followed by exit 0 is an unlock; without that line the lock never came
/// up; anything unknown after it is a lock the shell can't follow.
pub fn ended_from_helper(code: Option<i32>, said_locked: bool) -> Ended {
    if !said_locked {
        return Ended::NotStarted;
    }
    match code {
        Some(0) => Ended::Unlocked,
        Some(1) => Ended::Crashed,
        _ => Ended::Lost,
    }
}

/// How long the helper waits, once it is told to stop (SIGTERM or SIGINT),
/// for swaylock to end before it kills it.
pub const STOP_GRACE: Duration = Duration::from_secs(2);

/// What the helper sends its children once it is told to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopSignal {
    Term,
    Kill,
}

/// The signal for swaylock's processes `since` the helper was told to stop:
/// SIGTERM, then SIGKILL after [`STOP_GRACE`]. The helper reaps every one
/// before it exits, so no lock screen outlives it.
pub fn stop_signal(since: Duration) -> StopSignal {
    if since < STOP_GRACE {
        StopSignal::Term
    } else {
        StopSignal::Kill
    }
}

/// Who holds notifications for the lock (`HoldReason::Locked`). The lock
/// service holds them from before swaylock starts until the user unlocks
/// (or for good, when the lock ended without an unlock); logind's
/// `LockedHint` holds them too while it is true. The hint can add a hold
/// but never take away the lock service's: only the service clears its
/// own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LockedHold {
    service: bool,
    hint: bool,
}

impl LockedHold {
    /// The lock service holds (or lets go); whether notifications are held.
    pub fn service(&mut self, on: bool) -> bool {
        self.service = on;
        self.held()
    }

    /// logind's `LockedHint` changed; whether notifications are held.
    pub fn hint(&mut self, locked: bool) -> bool {
        self.hint = locked;
        self.held()
    }

    pub fn held(&self) -> bool {
        self.service || self.hint
    }
}

/// What a reaped child meant to the helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaped {
    /// swaylock's first process exited 0: the screen is locked (now find
    /// what it left: [`swaylock_children`]).
    Locked,
    Nothing,
}

/// The helper's view of one swaylock run, from the children it reaps
/// (wait statuses as `waitpid` gives them). It reaps until it has no
/// children left, then exits with [`helper_code`] of [`Watch::finish`].
#[derive(Debug)]
pub struct Watch {
    first: i32,
    locked: bool,
    lock_screen: Option<i32>,
    lock_screen_status: Option<i32>,
}

impl Watch {
    /// swaylock started as `first`.
    pub fn new(first: i32) -> Watch {
        Watch {
            first,
            locked: false,
            lock_screen: None,
            lock_screen_status: None,
        }
    }

    /// Child `pid` was reaped with `status`.
    pub fn reaped(&mut self, pid: i32, status: i32) -> Reaped {
        if pid == self.first {
            if status == 0 {
                self.locked = true;
                return Reaped::Locked;
            }
            return Reaped::Nothing;
        }
        if Some(pid) == self.lock_screen {
            self.lock_screen_status = Some(status);
        }
        Reaped::Nothing
    }

    /// What swaylock left once its first process exited.
    pub fn found(&mut self, children: Children) {
        self.lock_screen = children.lock_screen;
    }

    /// How the lock ended, once every child is reaped.
    pub fn finish(&self) -> Ended {
        if !self.locked {
            return Ended::NotStarted;
        }
        if self.lock_screen.is_none() {
            return Ended::Lost;
        }
        match self.lock_screen_status {
            Some(status) if unlocked(status) => Ended::Unlocked,
            Some(_) => Ended::Crashed,
            None => Ended::Lost,
        }
    }
}

/// Where the lock is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No lock screen of the shell's runs.
    Idle,
    /// swaylock is starting (it hasn't locked yet).
    Starting,
    /// The screen is locked and the shell waits for the lock screen.
    Locked,
}

/// How a lock screen ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// It exited by itself with status 0: the user unlocked.
    Unlocked,
    /// It was locked and died any other way.
    Crashed,
    /// It never locked the screen (missing, refused, too slow).
    NotStarted,
    /// It locked the screen, but the shell can't follow it.
    Lost,
}

/// What the shell does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// `SetLockedHint(false)` and the notification hold off.
    ClearHint,
    /// Start swaylock again (the hint stays true).
    Relaunch,
    /// Leave the hint true (fail closed).
    StayLocked,
}

/// The shell's lock: one lock screen at a time.
#[derive(Debug, Default)]
pub struct Lock {
    phase: Option<Phase>,
    /// When the recent crashes were relaunched.
    relaunched: VecDeque<Instant>,
}

impl Lock {
    pub fn phase(&self) -> Phase {
        self.phase.unwrap_or(Phase::Idle)
    }

    /// A lock was asked for (Super+L, the menus, logind's `Lock`): true to
    /// start swaylock, false when one is starting or locked already.
    pub fn request(&mut self) -> bool {
        if self.phase() != Phase::Idle {
            return false;
        }
        self.phase = Some(Phase::Starting);
        true
    }

    /// swaylock locked the screen.
    pub fn started(&mut self) {
        self.phase = Some(Phase::Locked);
    }

    /// The lock screen ended `how` at `now`.
    pub fn ended(&mut self, how: Ended, now: Instant) -> Next {
        match how {
            Ended::Unlocked => {
                self.phase = Some(Phase::Idle);
                self.relaunched.clear();
                Next::ClearHint
            }
            Ended::Crashed => {
                while self
                    .relaunched
                    .front()
                    .is_some_and(|t| now.saturating_duration_since(*t) >= RELAUNCH_WINDOW)
                {
                    self.relaunched.pop_front();
                }
                if self.relaunched.len() < MAX_RELAUNCHES {
                    self.relaunched.push_back(now);
                    self.phase = Some(Phase::Starting);
                    Next::Relaunch
                } else {
                    self.phase = Some(Phase::Idle);
                    Next::StayLocked
                }
            }
            Ended::NotStarted | Ended::Lost => {
                self.phase = Some(Phase::Idle);
                Next::StayLocked
            }
        }
    }
}
