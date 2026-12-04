//! `pikko-snapup`: snapshot updates and the boot-report verbs used by the systemd units.
//!   pikko-snapup prepare | confirm | discard | rollback <id>   root only (polkit action org.pikkoos.snapup)
//!   pikko-snapup guard                 timer: restart a pending root that never confirmed
//!   pikko-snapup list [--json] | status [--json]
//!   pikko-snapup mark-clean-shutdown   system unit ExecStop: write the clean-shutdown marker
//!   pikko-snapup boot-report           system unit ExecStart: read and remove the marker, write the report
//!   pikko-snapup boot-note             user unit: send at most one notification from the report
//! Test overrides: PIKKO_VAR (default /var/lib/pikko) and PIKKO_BOOT_REPORT (default /run/pikko/boot-report.json).
use pikko_os_core::SystemRunner;
use pikko_snapup::backend::{self, Ctx, Prepared};
use pikko_snapup::bootreport::{self, Paths};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let var = std::env::var_os("PIKKO_VAR").map(PathBuf::from);
    let paths = var
        .as_deref()
        .map(Paths::under)
        .unwrap_or_else(Paths::system);
    let report_path = std::env::var_os("PIKKO_BOOT_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(bootreport::REPORT_PATH));
    let args: Vec<String> = std::env::args().collect();
    let verb = args.get(1).cloned().unwrap_or_default();
    let rest: Vec<&str> = args.iter().skip(2).map(String::as_str).collect();
    if matches!(
        verb.as_str(),
        "prepare" | "confirm" | "discard" | "rollback" | "guard" | "__inner"
    ) {
        return snap_verb(&verb, &rest);
    }
    if matches!(verb.as_str(), "list" | "status") {
        return read_verb(&verb, &rest);
    }
    let result = match verb.as_str() {
        "mark-clean-shutdown" => bootreport::mark_clean_shutdown(&paths.clean_marker),
        "boot-report" => {
            bootreport::collect(&paths).and_then(|r| bootreport::save_report(&r, &report_path))
        }
        "boot-note" => boot_note(&report_path),
        _ => {
            eprintln!(
                "usage: pikko-snapup prepare | list [--json] | status [--json] | confirm | discard | rollback <id>"
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pikko-snapup {verb}: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Once per boot: the "sent" marker lives in the user's runtime dir, which is cleared at boot.
fn boot_note(report_path: &std::path::Path) -> std::io::Result<()> {
    let Some(report) = bootreport::load_report(report_path) else {
        return Ok(());
    };
    let Some(note) = bootreport::note_for(&report) else {
        return Ok(());
    };
    let sent =
        std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("pikko-boot-note-sent"));
    if sent.as_ref().is_some_and(|s| s.exists()) {
        return Ok(());
    }
    let status = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
        ])
        .args([
            "org.freedesktop.Notifications",
            "Notify",
            "susssasa{sv}i",
            "Pikko OS",
            "0",
            "",
            &note.summary,
            &note.body,
            "0",
            "0",
            "10000",
        ])
        .stdout(std::process::Stdio::null())
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other(
            "the notification service did not take the note",
        ));
    }
    if let Some(s) = sent {
        std::fs::write(s, b"1\n")?;
    }
    Ok(())
}

fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .map(|m| m.uid() == 0)
        .unwrap_or(false)
}

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("pikko-snapup: {msg}");
    ExitCode::FAILURE
}

/// The verbs that change the machine: root only (the polkit action runs this binary as root).
fn snap_verb(verb: &str, rest: &[&str]) -> ExitCode {
    if !is_root() {
        return fail("this needs administrator rights (use the Pikko settings, or pkexec)");
    }
    let ctx = Ctx::from_env();
    let r = SystemRunner;
    match (verb, rest) {
        ("prepare", []) => match backend::prepare(&ctx, &r) {
            Ok(Prepared::Ready(s)) => {
                println!("Ready for the next restart: {} ({}).", s.id, s.summary);
                ExitCode::SUCCESS
            }
            Ok(Prepared::NothingToDo) => {
                println!("Nothing to update.");
                ExitCode::SUCCESS
            }
            Ok(Prepared::AlreadyPrepared(id)) => {
                println!("An update is already ready for the next restart: {id}.");
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        ("guard", []) => match backend::pending_unconfirmed(&ctx, &r) {
            Ok(true) => Command::new("systemctl")
                .arg("reboot")
                .status()
                .map_or_else(fail, |_| ExitCode::SUCCESS),
            Ok(false) => ExitCode::SUCCESS,
            Err(e) => fail(e),
        },
        ("confirm", []) => backend::confirm(&ctx, &r).map_or_else(fail, |_| ExitCode::SUCCESS),
        ("discard", []) => match backend::discard(&ctx, &r) {
            Ok(Some(id)) => {
                println!("Discarded {id}.");
                ExitCode::SUCCESS
            }
            Ok(None) => {
                println!("No update was waiting.");
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        ("rollback", [id]) => backend::rollback(&ctx, &r, id).map_or_else(fail, |_| {
            println!("The next start uses {id}.");
            ExitCode::SUCCESS
        }),
        ("__inner", [id]) => {
            if std::env::var_os("PIKKO_SNAPUP_INNER").is_none() || !backend::valid_id(id) {
                return fail("internal step: not for direct use");
            }
            pikko_snapup::chroot::inner(&ctx, &r, id).map_or_else(fail, |_| ExitCode::SUCCESS)
        }
        _ => {
            eprintln!("usage: pikko-snapup prepare | confirm | discard | rollback <id>");
            ExitCode::from(2)
        }
    }
}

fn read_verb(verb: &str, rest: &[&str]) -> ExitCode {
    let json = match rest {
        [] => false,
        ["--json"] => true,
        _ => {
            eprintln!("usage: pikko-snapup {verb} [--json]");
            return ExitCode::from(2);
        }
    };
    let ctx = Ctx::from_env();
    if verb == "list" {
        let rows = backend::list(&ctx);
        if json {
            println!("{}", serde_json::to_string(&rows).unwrap_or_default());
        } else if rows.is_empty() {
            println!("No saved versions yet.");
        } else {
            for h in rows {
                println!("{}  {}  kernel {}", h.id, h.summary, h.kernel);
            }
        }
        return ExitCode::SUCCESS;
    }
    match backend::status(&ctx, &SystemRunner) {
        Ok(st) => {
            if json {
                println!("{}", serde_json::to_string(&st).unwrap_or_default());
            } else {
                match &st.prepared {
                    Some(p) if st.stale => println!(
                        "An update was prepared ({}), but it is out of date; it will be redone.",
                        p.id
                    ),
                    Some(p) => println!("An update is ready for the next restart: {}.", p.summary),
                    None => println!("No update is waiting."),
                }
                if !st.words.is_empty() {
                    println!("{}", st.words);
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
