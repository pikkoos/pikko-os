//! pikko-lock-stopgap: runs the lock screen stopgap for pikko-shell
//! (`/usr/libexec/pikko/`; the shell starts it, nothing else should).
//!
//! It takes no arguments. It makes itself a child subreaper, then runs
//! swaylock with its fixed command line (no shell). `swaylock -f` forks
//! once the screen is locked and its first process exits 0; the lock screen
//! and swaylock's password helper are then this process's children. It
//! prints `locked` on stdout at that moment, reaps every child until none
//! is left, and exits with how the lock ended
//! (`pikko_shell_core::lock::helper_code`): 0 unlocked (the lock screen
//! exited 0), 1 the lock screen died any other way, 2 the screen never
//! locked (swaylock failed, or took longer than `LOCK_TIMEOUT` and was
//! killed), 3 locked but the lock screen couldn't be told apart.
//!
//! Being the subreaper here, not in the shell, means only swaylock's
//! processes are ever adopted and all of them are reaped: the shell's other
//! children (apps, WebKit) are reaped exactly as before.
//!
//! Told to stop (SIGTERM or SIGINT: systemd stopping the shell, or the
//! shell's own backstop), it ends swaylock's processes (SIGTERM, then
//! SIGKILL after `STOP_GRACE`) and reaps every one before it exits, so no
//! lock screen outlives it unfollowed. swaylock's first process also gets
//! SIGTERM if this one dies without that chance (`PR_SET_PDEATHSIG`); the
//! kernel clears that across swaylock's own fork, so it covers swaylock
//! until the screen is locked.

use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use pikko_shell_core::lock::{
    Ended, LOCK_TIMEOUT, LOCKED_LINE, Reaped, SWAYLOCK, SWAYLOCK_ARGS, StopSignal, Watch,
    helper_code, stop_signal, swaylock_children,
};
use rustix::process::{
    Pid, Signal, WaitOptions, getpid, kill_process, set_child_subreaper,
    set_parent_process_death_signal, wait,
};

/// How often the helper looks while swaylock is starting or stopping.
const TICK: Duration = Duration::from_millis(50);

fn main() -> ExitCode {
    if std::env::args_os().len() > 1 {
        eprintln!("pikko-lock-stopgap: takes no arguments");
        return ExitCode::from(helper_code(Ended::NotStarted));
    }
    let me = getpid();
    if let Err(e) = set_child_subreaper(Some(me)) {
        eprintln!("pikko-lock-stopgap: can't follow the lock screen: {e}");
        return ExitCode::from(helper_code(Ended::NotStarted));
    }
    // Taken one at a time below (never by a handler), so a stop request or
    // a child's end is never missed between two looks.
    let signals = match Signals::block() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("pikko-lock-stopgap: can't take signals: {e}");
            return ExitCode::from(helper_code(Ended::NotStarted));
        }
    };
    let parent = me.as_raw_nonzero().get();
    let mut swaylock = Command::new(SWAYLOCK);
    swaylock
        .args(SWAYLOCK_ARGS)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    // SAFETY: only async-signal-safe calls (sigprocmask, prctl, getppid)
    // between fork and exec.
    unsafe {
        swaylock.pre_exec(move || {
            Signals::unblock_all()?;
            set_parent_process_death_signal(Some(Signal::TERM))?;
            // This process may have died before the line above.
            if libc::getppid() != parent {
                return Err(io::Error::other("the lock helper is gone"));
            }
            Ok(())
        });
    }
    let first = match swaylock.spawn() {
        Ok(child) => child.id() as i32,
        Err(e) => {
            eprintln!("pikko-lock-stopgap: swaylock didn't start: {e}");
            return ExitCode::from(helper_code(Ended::NotStarted));
        }
    };
    let mut watch = Watch::new(first);
    let deadline = Instant::now() + LOCK_TIMEOUT;
    let mut first_done = false;
    let mut killed = false;
    let mut stopping: Option<Instant> = None;
    loop {
        // Every child that has ended; none left: the lock is over.
        loop {
            match wait(WaitOptions::NOHANG) {
                Ok(Some((pid, status))) => {
                    let pid = pid.as_raw_nonzero().get();
                    if pid == first {
                        first_done = true;
                        // It never locked: what it left (its password
                        // helper) has nothing to do, so it goes too.
                        if status.as_raw() != 0 {
                            kill_children(me, Signal::KILL);
                        }
                    }
                    if watch.reaped(pid, status.as_raw()) == Reaped::Locked {
                        let procs = proc_stats();
                        watch.found(swaylock_children(procs, parent, first));
                        let mut out = std::io::stdout();
                        let _ = writeln!(out, "{LOCKED_LINE}");
                        let _ = out.flush();
                    }
                }
                Ok(None) => break,
                Err(rustix::io::Errno::INTR) => {}
                // No children left: every one is reaped.
                Err(rustix::io::Errno::CHILD) => {
                    return ExitCode::from(helper_code(watch.finish()));
                }
                Err(e) => {
                    eprintln!("pikko-lock-stopgap: wait: {e}");
                    return ExitCode::from(helper_code(watch.finish()));
                }
            }
        }
        if let Some(since) = stopping {
            // Again each turn: a process adopted meanwhile gets it too.
            let signal = match stop_signal(since.elapsed()) {
                StopSignal::Term => Signal::TERM,
                StopSignal::Kill => Signal::KILL,
            };
            kill_children(me, signal);
        } else if !first_done && !killed && Instant::now() >= deadline {
            eprintln!("pikko-lock-stopgap: swaylock didn't lock the screen in time");
            kill_children(me, Signal::KILL);
            killed = true;
        }
        // Until the screen is locked, and while stopping, look every tick;
        // otherwise sleep until a child ends or a stop request comes.
        let timeout = (stopping.is_some() || !first_done).then_some(TICK);
        match signals.wait(timeout) {
            Some(libc::SIGTERM | libc::SIGINT) if stopping.is_none() => {
                eprintln!("pikko-lock-stopgap: stopping; ending the lock screen");
                stopping = Some(Instant::now());
            }
            // A child ended, a timeout, or a repeated stop request.
            _ => {}
        }
    }
}

/// SIGTERM, SIGINT and SIGCHLD, blocked in this process and taken one at a
/// time with `sigtimedwait`.
struct Signals(libc::sigset_t);

impl Signals {
    fn set() -> libc::sigset_t {
        // SAFETY: sigemptyset initialises the set before sigaddset uses it.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for s in [libc::SIGTERM, libc::SIGINT, libc::SIGCHLD] {
                libc::sigaddset(&mut set, s);
            }
            set
        }
    }

    fn block() -> io::Result<Signals> {
        let set = Self::set();
        // SAFETY: a valid set; the old mask isn't wanted.
        let rc = unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()) };
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc));
        }
        Ok(Signals(set))
    }

    /// In swaylock, before it runs: nothing blocked (the mask is inherited
    /// across exec). Async-signal-safe.
    fn unblock_all() -> io::Result<()> {
        // SAFETY: sigemptyset and sigprocmask on a local set.
        unsafe {
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            if libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// The next of them, waiting at most `timeout` (`None`: no limit);
    /// `None` when the time ran out (or the wait was interrupted).
    fn wait(&self, timeout: Option<Duration>) -> Option<i32> {
        let ts = timeout.map(|t| libc::timespec {
            tv_sec: t.as_secs() as libc::time_t,
            tv_nsec: t.subsec_nanos() as libc::c_long,
        });
        let ts_ptr = ts
            .as_ref()
            .map_or(std::ptr::null(), |t| t as *const libc::timespec);
        // SAFETY: a valid set, no siginfo wanted, a valid timespec or null.
        let rc = unsafe { libc::sigtimedwait(&self.0, std::ptr::null_mut(), ts_ptr) };
        (rc > 0).then_some(rc)
    }
}

/// `(pid, /proc/<pid>/stat)` of every process that can be read.
fn proc_stats() -> Vec<(i32, String)> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.filter_map(|e| {
        let pid: i32 = e.ok()?.file_name().to_str()?.parse().ok()?;
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        Some((pid, stat))
    })
    .collect()
}

/// Sends `signal` to every child of this process (only swaylock's can be
/// there).
fn kill_children(me: Pid, signal: Signal) {
    let me = me.as_raw_nonzero().get();
    for (pid, stat) in proc_stats() {
        let ppid = stat
            .rfind(')')
            .and_then(|i| stat[i + 1..].split_ascii_whitespace().nth(1))
            .and_then(|p| p.parse::<i32>().ok());
        if ppid == Some(me)
            && let Some(pid) = Pid::from_raw(pid)
        {
            let _ = kill_process(pid, signal);
        }
    }
}
