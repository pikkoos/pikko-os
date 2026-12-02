//! `pikko-snapup`: boot-report verbs used by the systemd units (more verbs arrive with later tasks).
//!   pikko-snapup mark-clean-shutdown   system unit ExecStop: write the clean-shutdown marker
//!   pikko-snapup boot-report           system unit ExecStart: read and remove the marker, write the report
//!   pikko-snapup boot-note             user unit: send at most one notification from the report
//! Test overrides: PIKKO_VAR (default /var/lib/pikko) and PIKKO_BOOT_REPORT (default /run/pikko/boot-report.json).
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
    let verb = std::env::args().nth(1).unwrap_or_default();
    let result = match verb.as_str() {
        "mark-clean-shutdown" => bootreport::mark_clean_shutdown(&paths.clean_marker),
        "boot-report" => {
            bootreport::collect(&paths).and_then(|r| bootreport::save_report(&r, &report_path))
        }
        "boot-note" => boot_note(&report_path),
        _ => {
            eprintln!("usage: pikko-snapup mark-clean-shutdown | boot-report | boot-note");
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
