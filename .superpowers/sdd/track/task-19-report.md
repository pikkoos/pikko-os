# Task 19 report: first-run host in the shell

Base: 549cc9b

## Built
- Gate (R18) in `desktop/shell/src/host/first_run.rs`, started from `main.rs` after the screens are watched. It loads the saved state; `Steps` opens the overlay on every output, `Tour` sends the dock chip (`Event::TourHint`, sent again after a restart and again whenever the dock page becomes ready), `Done` does nothing. Under `test-hooks`, `PIKKO_NO_FIRST_RUN=1` suppresses all of it. The screens hook (`sync_outputs`) re-runs it on hotplug.
- Overlay: main output gets a layer Overlay surface, anchored on all edges, keyboard Exclusive, namespace `pikko-first-run`, with the page and the native key slot. Every other output gets a native wallpaper cover (`Wallpapers::attach_cover`, Overlay layer, namespace `pikko-first-run-cover`, no web view, no keyboard, takes clicks). If the main output goes, the page is closed and opened on the new main output at the saved step.
- Store: `services/firstrun_store.rs` (`load`, `save`; `$XDG_STATE_HOME/pikko/first-run.json`, dir 0700, file 0600, temp file + fsync + rename) written after every step and phase change. `services/timezone.rs` reads `org.freedesktop.timedate1` `Timezone` (read-only).
- Bridge: `Call::FirstRun{Next,Back,Skip,SetPlaces,SetCap,SaveKey,Location,TourDone}`, `AiPlaces`, `FirstRunStep`, `FirstRunView`, `Event::FirstRun`, `Event::TourHint`. The Dock surface may reach the FirstRun namespace (Task 20's dock ends the tour); the host takes only `FirstRunTourDone` from it. TypeScript types in `ui/src/gen` were written by hand (no tests run).
- Behaviour as briefed: `SetPlaces` sends `SetDeviceOnly` and keeps the choice only once agentd accepts; `SetCap` accepts only 2, 5, 10 (default 5); `SaveKey` has no arguments, reads and clears the native field, sends `SetCloudKey` then `SetCloudCap`, and returns the reply's message (refusals show in `FirstRunView.error`); Next, Skip and Back clear the field and take the slot off the page; Model makes no agentd request; Location writes only `org.pikkoos.shell location-for-weather` (gschema key added, `'unset'|'yes'|'no'`, default `'unset'`); `BringOver` only with `/usr/libexec/pikko/pikko-import`; Next or Skip on the last screen enters the tour (overlay, covers and view freed, one `TourHint`); `FirstRunTourDone` sets `Done`, saves, sends `TourHint { chip: None }`.
- Security: the page cannot close itself (`SurfaceClose` refused); it may place only the Key slot, only on the Key screen; calls are refused outside the right phase; `TourDone` is refused during `Steps`. The key lives only in the request (SecretString), trimmed, never stored, logged or evented. Test state reports only `key_field_empty`.
- Test hooks: `ShellTestState.first_run` (phase, step, key_saved, key_field_empty, steps, tour hints sent, chip, cover count) and `first_run_cover` surfaces.

## Files
New: `desktop/shell/src/host/first_run.rs`, `desktop/shell/src/surfaces/firstrun.rs`, `desktop/shell/src/services/{firstrun_store.rs,timezone.rs}`, `desktop/ui/src/gen/{AiPlaces,FirstRunStep,FirstRunView}.ts`.
Changed: `desktop/bridge/src/{call,event,lib,surface}.rs`, `desktop/bridge/tests/decode.rs` (two existing permission tables updated for Dock, nothing added), `desktop/shell/src/{main.rs,test_hooks.rs}`, `desktop/shell/src/host/{mod.rs,native.rs}`, `desktop/shell/src/native/wallpaper.rs`, `desktop/shell/src/services/{clock,mod}.rs`, `desktop/shell/src/surfaces/mod.rs`, `desktop/shell-core/src/test_state.rs`, the gschema, `desktop/ui/src/gen/{Call,Event}.ts`.

## Left out
- Everything test-related (P36): `t_firstrun.sh`, RED/GREEN, rig and memory-gate runs.
- `FirstRunView` has no field for "Crash reports stay on this computer."; the brief's struct is exact, so the Privacy page (Task 20) shows that sentence itself (Task 20's brief lists it as page text).

## Concerns
- `cargo check` passes for pikko-bridge and pikko-shell-core; pikko-shell is Linux-only (no GTK on this Mac) so it was reviewed by reading, not compiled. Expect a possible small compile fix on the first Linux build.
- The page's overlay is transparent unless Task 20's page paints an opaque background (the sunrise wallpaper); otherwise the menu bar and dock show through on the main output.
- `ui/src/gen` was hand-written; the first `cargo test -p pikko-bridge` may rewrite comments/ordering.
- `NativeSurface::set_slot` now also takes the keyboard when a removed field is drawn again (needed for Back to the Key screen); lock and greeter never remove fields, so they are unaffected.
- An overlay closed by the compositor is re-made after 500 ms if the screens did not already do it.
