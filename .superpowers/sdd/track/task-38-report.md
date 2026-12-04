# Task 38 report: crash and low-resource notices

Base: c13b704

## Built
- desktop/shell/src/services/sysnotice.rs: Watcher follows the user journal (fixed argv, coredump id + systemd lines) and, only if the system journal is readable, a second oomd follower. Bounded line reader (64 KiB, longer lines dropped), one restart then log and stop, PDEATHSIG so children go with the shell. Crash notices through notify_own: display_name rules, Reopen only for ids apps::launch accepts, Send a report, 60 s coalescing via replaces_id ("keeps closing (N times)"), oom_copy with Reopen. Report link built by report_url, opened with the default https handler.
- desktop/shell/src/services/disk.rs: Monitor every 5 min on / and $HOME's filesystem (if different device), DiskMonitor::update, one notice (replaced, never doubled) with Free up space -> Host::canned_ask(FreeUpSpace).
- desktop/shell/src/host/mod.rs: starts both in start_notifications; Call::CrashReport handler and Host::crash_report.
- desktop/bridge (call.rs, surface.rs) and ui/src/gen (Call.ts, Namespace.ts, edited by hand to match): Call::CrashReport { id } in new Namespace::Crash, allowed for Banners and NotificationHistory.
- Packaging: shell/Cargo.toml Recommends systemd-coredump, ships session/data/journald/50-pikko.conf (Storage=persistent, SplitMode=uid) to usr/lib/systemd/journald.conf.d/; no maintainer script.

## Left out (P36)
t_sysnotice.sh, package-test.sh extension, dock.spec.ts extension, all RED/GREEN/rerun steps.

## Concerns
- pikko-shell is Linux-only; not compiled here (pkg-config missing). pikko-bridge checks; read carefully only.
- Unit names: Pikko apps run as app-pikko-<id>-<rand>.service (app_unit_name) while app_from_unit expects .scope; I map .service to .scope and undo systemd's \xNN escapes before the desktop lookup.
- oomd's user-manager line has SYSLOG_IDENTIFIER=systemd, which parse_journal_line ignores (it matches only systemd-oomd); the user-journal follower's oomd terms need the founder run's recorded lines, as the brief says. Unknown killed app is named "An app".
- Send a report via notification action runs in-shell; Call::CrashReport is the bridge route (looks up the kept crash by notice id, then dismisses).
