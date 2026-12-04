# Task 39 report: command-bar window placement

Base: eb280a9. Branch: sp2-track.

## Built
- bridge: `WindowAction` gains SnapLeftHalf, SnapRightHalf, ThirdLeft, ThirdMiddle, ThirdRight, Centre, NextScreen (+ `is_place()`). `Event::Windows` gains `place: bool` (the host says whether the compositor can place windows); the `windows_list` and `search_query` (Windows) replies carry `place` too. Generated TS (`WindowAction.ts`, `Event.ts`) edited by hand to match.
- shell wl worker: binds `pikko_shell_control_manager_v1` (optional), emits `WlEvent::CanPlace`, and `WlCommand::Action(id, WindowAction)` sends `window_action` with the stored foreign-toplevel handle (closed/unknown id = silent no-op, P15; NextScreen = action 7). Dependency on `pikko-wl-protocols` added to `desktop/shell` (Cargo.lock updated: that crate and wayland-protocols-misc only).
- host: `can_place` state; `window_act` refuses placements with words when unsupported; the Windows event/replies carry `place`.
- UI: Menu items can have a `group`; the command bar's Actions menu shows a "Place" group (Left half, Right half, Left third, Middle third, Right third, Centre, Next screen) only when `place === true`, so stock labwc (global absent) and old mocks show none.
- `package.Dockerfile` and its dockerignore now copy `os/pikko-labwc/protocols` (the bindings read those XML files at build).
- Existing bridge decode assertions updated for the new variants and field (not new tests).

## Left out (P36)
Playwright specs, golden, axe, `t_window_actions.sh`, rig runs, RED/GREEN steps.

## Concerns
- Shell crate cannot compile on macOS (gtk pkg-config); the shell/UI changes are read-checked only. `cargo check -p pikko-bridge` passes; `tsc` not run (no node_modules).
- Brief says `Action(u64, ...)`; ids in the codebase are `ToplevelId = u32`, so used that.
- Action 8 (previous output) is in the protocol but the brief lists no UI entry; not exposed.
- Placement while window is maximised/fullscreen is left to the compositor (patch 0007).
