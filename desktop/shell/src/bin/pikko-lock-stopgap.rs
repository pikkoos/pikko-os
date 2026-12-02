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

use std::io::Write;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use pikko_shell_core::lock::{
    Ended, LOCK_TIMEOUT, LOCKED_LINE, Reaped, SWAYLOCK, SWAYLOCK_ARGS, Watch, helper_code,
    swaylock_children,
};
use rustix::process::{Pid, Signal, WaitOptions, getpid, kill_process, set_child_subreaper, wait};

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
    let first = match Command::new(SWAYLOCK)
        .args(SWAYLOCK_ARGS)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
    {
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
    loop {
        // Until the screen is locked, look every 50 ms (to give up at the
        // deadline); after that, sleep until a child ends.
        let options = if first_done {
            WaitOptions::empty()
        } else {
            WaitOptions::NOHANG
        };
        match wait(options) {
            Ok(Some((pid, status))) => {
                let pid = pid.as_raw_nonzero().get();
                if pid == first {
                    first_done = true;
                    // It never locked: what it left (its password helper)
                    // has nothing to do, so it goes too.
                    if status.as_raw() != 0 {
                        kill_children(me);
                    }
                }
                if watch.reaped(pid, status.as_raw()) == Reaped::Locked {
                    let procs = proc_stats();
                    watch.found(swaylock_children(procs, me.as_raw_nonzero().get(), first));
                    let mut out = std::io::stdout();
                    let _ = writeln!(out, "{LOCKED_LINE}");
                    let _ = out.flush();
                }
            }
            Ok(None) => {
                if !killed && Instant::now() >= deadline {
                    eprintln!("pikko-lock-stopgap: swaylock didn't lock the screen in time");
                    kill_children(me);
                    killed = true;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            // No children left: every one is reaped.
            Err(rustix::io::Errno::CHILD) => break,
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => {
                eprintln!("pikko-lock-stopgap: wait: {e}");
                break;
            }
        }
    }
    ExitCode::from(helper_code(watch.finish()))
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

/// Kills every child of this process (only swaylock's can be there).
fn kill_children(me: Pid) {
    let me = me.as_raw_nonzero().get();
    for (pid, stat) in proc_stats() {
        let ppid = stat
            .rfind(')')
            .and_then(|i| stat[i + 1..].split_ascii_whitespace().nth(1))
            .and_then(|p| p.parse::<i32>().ok());
        if ppid == Some(me)
            && let Some(pid) = Pid::from_raw(pid)
        {
            let _ = kill_process(pid, Signal::KILL);
        }
    }
}
