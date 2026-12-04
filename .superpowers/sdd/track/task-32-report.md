# Task 32: screenshot bar and screen recording

Built to the brief, no tests written or run (P36). Checked natively: `cargo check` of pikko-bridge, pikko-shell-core, pikko-syscore and `npx tsc --noEmit` in desktop/ui pass. pikko-shell and pikko-web-host are Linux-only (soup3/pkg-config missing on this Mac), so the shell code was read, not compiled.

## Built
- Bridge: `Surface::ScreenshotBar`, `Namespace::Capture` (allowed for that surface plus Surface), `CaptureMode { Area, Window, Screen, Record }`, calls `CaptureStart { mode }`, `CaptureRect { x, y, width, height }`, `CaptureStopRecording`, `Event::ShotBar { recording, window }`. TS gen files edited by hand to match.
- Shell: `surfaces/shotbar.rs`, `host/shotbar.rs` (panel over the main screen, no exclusive zone, bar closes 250 ms before any picture), `services/recorder.rs` (fixed argv `wf-recorder -o <output> -f <Videos>/Recording from <stamp>.mp4`, one at a time, SIGINT and wait on stop, parent-death SIGINT, 2 h cap, output name validated plus checked against connected heads, file created O_EXCL/NOFOLLOW first, "Recording saved" + Open, plain notification when the screen goes), `wl/capture.rs::crop_png` with `shell-core::screenshot::picture_rect` (bounds and scales a logical rect to picture pixels), Print's path refactored into `take_screenshot(crop)`.
- Recording stops on lock (hook in the lock-hold callback in main.rs), when its screen goes, after 2 hours, and on the shell's exit.
- Shell1 `ScreenshotBar()`, `pikko-shellctl screenshot-bar`, `S-Print` in rc.xml, `ShortcutId::live()` now includes ScreenshotBar (same commit), `wf-recorder` in rig.Dockerfile and as a Recommends of pikko-desktop.
- UI: `ui/src/surfaces/shotbar` (bar with Area/Window/Screen/Record-Stop/Close, arrow-key focus, drag overlay, status line). Two existing tests' expectations (shellctl table, live ids) were updated to match the new verb; not run.

## Left out and why
- Tests, goldens, t_shotbar.sh, test hook `CaptureRect`: P36. (`CaptureRect` is a real call here, because the page needs it for the drag.)
- Window mode: the shell has no window geometry (Toplevel carries none), so per the brief the button is hidden (`window: false`) and `CaptureStart{Window}` answers "Window capture isn't ready yet."
- `MenuBar.looking` dot with reason `Recording`: SP2 Task 20 is not on this branch (only on sp2-track) and I was told to merge only sp5-track. Instead a notification says recording started and how to stop; the bar shows Stop when reopened. Wire the dot when SP2 merges.

## Concerns
- Recording has no always-visible indicator until the looking dot is wired (notification only). Privacy-relevant; worth doing at merge.
- Area selection is pointer-only; Screen is the keyboard route to a picture.
- Recording and capture are of the main screen only; Area is on the main screen (the bar opens there).
- Shell code uncompiled on this Mac: first Linux build may need small fixes (clippy -D warnings in CI).

## Fix round 1

Finding 1 (MenuBar `looking` dot, reason `Recording`): NOT fixed, needs a founder ruling.

- Checked this branch: no `looking` field or dot exists anywhere in desktop/ (only an unrelated mention in desktop/ui/tests/power.spec.ts). SP2 T20 lives only on sp2-track. Wiring the dot here would mean inventing the MenuBar API that SP2 owns, and would conflict at merge.
- Today the only sign of a recording is the one-off notification in desktop/shell/src/host/shotbar.rs (start_recording), plus Stop in the shot bar. A recording can run up to 2 hours with no always-visible indicator. Privacy-relevant.
- Options: (a) hold Task 32 until SP2 T20 is merged into this track, then wire the dot (recommended); (b) land now and accept the gap until SP2 merges; (c) pull SP2 T20 onto sp4-track.
- Concern stays open: wire `MenuBar.looking = Recording` on start_recording and clear it on stop/timeout/screen loss when SP2 merges.

## Fix round 2 (after the sp2/sp5 merge)

The `looking` dot is now on while recording. `MenuBarState` has a separate `recording` flag (`set_recording`); the `menu_bar` event sends `looking = computer-control looking OR recording`, so neither source clears the other. `Host::sync_recording_dot` (host/shotbar.rs) runs after start, after stop (user, lock, screen gone, 2 h cap) and when the recorder ends by itself. The wire shape is unchanged (a bool, no reason field exists in SP2's API); the dot's label stays "Pikko is looking at your screen". Linux-only shell code, read but not compiled.
