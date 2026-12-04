# Task 25 report: draft recovery at sign-in

Built: `pikko-drafts --scan` (desktop/app-host/src/bin/pikko-drafts.rs), a read-only, GTK-free binary. It runs `scan_orphans` over the drafts folder, then `pending_recoveries` against the notes folder. Nothing pending: exits silently. Otherwise one Notify (title "I kept your unsaved work", body "{n} unsaved note(s) from last time. Open Notes to see them.", action "Open Notes" = key `open-notes`, desktop-entry hint `org.pikkoos.Notes`). Counts only, no note text. It never clears or applies a draft; Notes' start-up does.

Files: desktop/app-host/src/bin/pikko-drafts.rs, desktop/app-host/Cargo.toml (bin, zbus dep, deb assets), desktop/session/data/units/pikko-drafts.service, desktop/session/data/units/pikko-session.target.d/pikko-drafts.conf, desktop/docker/apps-package-test.sh (file, ExecStart, drop-in, systemd-analyze verify, ldd, test-hook checks).

Left out: t_drafts.sh and all rig tests (ruling P36). Not compiled: cargo check needs GTK pkg-config, absent on this Mac; reviewed by reading.

Concerns:
- cargo-deb cannot ship symlinks, so the `pikko-session.target.wants` link is replaced by a drop-in with `Wants=pikko-drafts.service` (same effect, no maintainer script). The unit's [Install] WantedBy is kept as well.
- A oneshot cannot wait for ActionInvoked; the shell currently only emits that signal and nothing launches Notes from it. Opening Notes from the action needs the SP1 Task 19 handler to act on the `open-notes` key or the desktop-entry hint. Not verified.
- Two scans before Notes is opened would post twice; the unit runs once per session.
- Notes path logic is duplicated from app-host's notes.rs (the bin crate has no lib).
