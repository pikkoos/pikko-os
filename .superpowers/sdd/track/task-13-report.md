# Task 13 report: apps.install and apps.uninstall

Base: 0f22b32. Branch: sp7-track. `cargo check -p pikko-agent -p agentd --tests` passes on macOS; no tests written or run (P36).

## Built
- `core/pikko-agent/src/appsrc_runner.rs`: `AppSourceRunner` trait (plan, install, uninstall, plus a default `installed`) and `HelperRunner`. It spawns the helper with the fixed subcommands, reads JSON lines (progress, error, ok), kills it after 60 s (plan, installed) or 30 min (install, uninstall) and reports `Interrupted`. A non-zero exit with no `error` line, or no `ok` line, is `Other` with a fixed sentence that holds no command, path or stderr. A plan answer for a different app than asked is refused.
- `core/pikko-agent/src/tools/apps_install.rs`: tools `apps.install` and `apps.uninstall` (AsksFirst, unknown fields refused, `AppRef::parse` first). Card: "Install {name}", details From / Snap service step with size / Download / permissions Strong first; approve label "Install {name}". One approval covers snapd and the app. Failures are plain words; a failed or interrupted install is `Refused`, so there is no history entry and no change_id. Already installed is refused at plan with no card. Result `{source, id, name}`.
- `undo.rs`: new `SnapshotKind::SourceApp` and `SourceAppStep`; `FallbackUndo::with_app_sources`; `apps.install` undo is uninstall, `apps.uninstall` undo is install. Routed to the fallback store, not the system one. `detect_undo_store` takes the runner as a new argument.
- `executor.rs` (change kind), `tier.rs` (`apps.uninstall` AsksFirst), `lib.rs`, `tools/mod.rs`, `Cargo.toml` (depends on `pikko-appsrc`, not libflatpak), `agentd/src/main.rs` (registers the tools and the undo runner on the real path only).

## Left out
- Tests, RED/GREEN, clippy and test runs (P36).
- Progress events: no IPC event for install progress exists, so progress lines from the helper are read but not published.
- Not registered under `--fake-system`, so tests of the pretend system never start the real helper.

## Concerns
- `can_undo("apps.install")` is true only when an app-source runner is attached (`with_app_sources`), so a bare `FallbackUndo::new` still says false (existing `tests/undo.rs` line 47 expects that). The brief's literal "becomes true" holds in agentd.
- The Snap service size on the card comes from a second `plan` call for apt `snapd`, since `InstallPlan` has no separate field. If that fails the card omits the size. "Download" is the plan's total, which already includes snapd.
- "Already installed" and uninstall's name lookup use the helper's `installed` command (a runner extension beyond the brief's trait).
- App undo restore points are in memory only and are lost on agentd restart.
- Sizes use decimal MB.
