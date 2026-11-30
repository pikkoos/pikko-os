//! `pikko-mem`: how much memory Pikko's desktop is using, in plain words.
//!
//!     pikko-mem [--json] [--gate shell+compositor=<MB>]
//!
//! Reads `/proc/*/smaps_rollup` (PSS) for this user's processes and prints one
//! sentence (or, with `--json`, the numbers). With `--gate`, exits 1 when the
//! shell and compositor together use more than `<MB>`, or when no shell is
//! running. Exits 2 on a usage error. Reads only; changes nothing.

use std::path::Path;
use std::process::ExitCode;

use pikko_shell_core::mem::{gate, parse_gate, read_procs, summarize, to_json, words};

const USAGE: &str = "usage: pikko-mem [--json] [--gate shell+compositor=<MB>]";

fn usage(msg: &str) -> ExitCode {
    eprintln!("pikko-mem: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut json = false;
    let mut limit = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = match arg.as_str() {
            "--json" => {
                json = true;
                continue;
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--gate" => match args.next() {
                Some(v) => v,
                None => return usage("--gate needs shell+compositor=<MB>"),
            },
            a => match a.strip_prefix("--gate=") {
                Some(v) => v.to_string(),
                None => return usage(&format!("unknown argument {a:?}")),
            },
        };
        match parse_gate(&value) {
            Ok(mb) => limit = Some(mb),
            Err(e) => return usage(&e),
        }
    }

    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let summary = summarize(&read_procs(Path::new("/proc"), uid), None);
    if json {
        println!("{}", to_json(&summary));
    } else {
        println!("{}", words(&summary));
    }
    if let Some(limit) = limit
        && let Err(e) = gate(&summary, limit)
    {
        eprintln!("{e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
