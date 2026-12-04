# Task 13: The Bin moves into Files (report)

Base: 949a574. No tests written or run (P36). `cargo check -p pikko-bridge --tests` passes; `tsc --noEmit` in desktop/ui passes. The shell crates are Linux-only and were not compiled here; the diff was read carefully.

## Built
- bridge: removed `Surface::BinWindow`, the four `Bin*` calls, `Namespace::Bin` (and its rows in the permission table, including the command bar's), `Event::Bin` and `BinEmptyAsk`. `ShellTarget::BinWindow` stays (it now opens Files at the Bin). `BinItem`/`MovedItem` stay because `pikko_shell_core::bin` (and Files' `moved_by_pikko`) still build them.
- web-host: scheme rows for the Bin surface removed.
- shell: `surfaces/binwin.rs` deleted; `trash_dirs` and `item_count` moved to `host/bin.rs` (made `pub mod`), which keeps the daily purge. Bin window code, `BinState`, the bin call handler and the Bin arms of the agent calls are gone. `open_bin_window()` now launches Files' Bin action. `services::apps::launch_action(desktop_id, action)` accepts only `org.pikkoos.Files.desktop` + `Bin`, runs the action's own `Exec=` through the same systemd path, no shell, no GIO fallback.
- The Bin icon, menu/ShellOpen `BinWindow` and command bar "Empty Bin" all open Files at the Bin.
- `org.pikkoos.Files.desktop`: `Actions=Bin;` and `[Desktop Action Bin]` with `Exec=pikko-app files --place bin`.
- ui: `surfaces/bin/*`, `tests/bin.spec.ts`, `goldens/bin.png` deleted; Bin cases removed from `a11y.spec.ts`; title row removed from `build.mjs`; generated bindings (`Call.ts`, `Event.ts`, `Namespace.ts`, `Surface.ts`, `BinEmptyAsk.ts`) edited by hand to match.
- Existing decode tests that named the removed surface/calls were trimmed so the file compiles; `bindings_are_current` exports `BinItem`/`MovedItem` explicitly.
- `t_a11y.sh`: the Bin window steps removed.

## Left out
- Tests, RED/GREEN, `bin_window_surface_is_gone` trybuild test, Bin assertions in `files.spec.ts`, rig runs (P36).
- `docker/session-tests/t_bin.sh` is NOT rewritten and is stale (still drives `bin_window`); rewrite when tests resume.
- Command bar Empty Bin opens Files at the Bin; it cannot open directly at the confirm because the fixed CLI has only `--place`. The user presses Empty Bin in Files, which asks first. Nothing is deleted without that.

## Concerns
- Shell crate changes are uncompiled on Linux; watch for small compile errors (`services/apps.rs` `Service::of` action path, unused imports in `host/bin.rs`).
- Generated TS bindings were hand-edited; `bindings_are_current` should be run when tests resume.
- Opening Bin while Files is already open starts a second Files window (no single-instance handling in the brief).
- Stale doc comments mentioning "the Bin window" remain in `shell-core/src/{bin,launcher}.rs`.
