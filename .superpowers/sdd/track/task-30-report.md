# Task 30 report: Overview surface, Super+Tab

Base: 82d356f.

Built: the overview (full-screen panel, keyboard Exclusive, view freed 50 ms after it closes), the shell-owned spaces and timeline wired to it, Super+Tab (`toggle-overview`, `W-Tab`, `ShortcutId::live()` now lists Overview), and the dock's Overview button.

Files:
- bridge: `Surface::Overview`, `Namespace::Spaces` (Overview may use Surface, Spaces, Windows, Agent), calls `SpacesList/Go/Move/Rename/Sort/UndoSort`, `TimelineList/Restore`, `ShellTarget::Overview`, `Event::Overview`, `SpaceTile`, `SpaceWindow`, `TimelineEntry`; ts types in `desktop/ui/src/gen/` edited by hand (cargo test was not run).
- shell-core `shellctl.rs` (`ToggleOverview`, verb `toggle-overview`), `shell/src/dbus_shell.rs`, `shell/src/bin/pikko-shellctl.rs` (doc), `session/data/labwc/rc.xml`, `syscore/src/shortcuts.rs`.
- shell: `surfaces/overview.rs`, `surfaces/panel.rs` (Overview panel, exclusive zone -1, `frees_at_once`), `host/overview.rs` (spaces/timeline calls, sort, undo), `host/mod.rs` (fields, toplevel tracking, dispatch, Esc/close wiring), `web-host/src/scheme.rs`, `shell/Cargo.toml` + `Cargo.lock` (chrono).
- ui: `src/surfaces/overview/{index.tsx,overview.css}`, `build.mjs` title, dock button (`dock/index.tsx`, `dock.css`).
- Test files kept consistent by hand, not run: `shell-core/tests/dock.rs`, `syscore/tests/shortcuts.rs`.

Left out (ruling P36): Playwright `overview.spec.ts`, rig `t_overview.sh`, golden, axe, pikko-mem gate, all test runs. `npx tsc --noEmit`, eslint and `node build.mjs` pass; `cargo check` passes for bridge, shell-core, syscore. pikko-shell and web-host are Linux-only (pkg-config) and were not compiled: the host code was read twice, not built.

Deviations:
- `SpacesMove { window }` is u32, not u64 (ruling P10/P19: no u64 in Call/Event; toplevel ids are u32).
- `Event::Overview` carries two extra fields, `local_model` (button label and privacy line) and `can_undo_sort` (Undo sort button). The page needs both and has no other way to learn them.
- The page sends `agent_undo` for Put back (as the brief says); `TimelineRestore` exists in the bridge and does the same thing in the host. Both only accept a change the latest timeline listed as undoable, once.
- Esc: the host closes the overview from anywhere (as for the other panels), so Esc during the move chooser or the Put back question closes the whole overview (nothing is sent). The page closes the inner thing first when it sees Esc itself.
- Put back is not delayed or armed; Not now has the focus.
- Sorting does not move windows on screen; a space is gone to by clicking it. Undo sort also re-applies the restored current space.

Concerns:
- Nothing compiled for the shell crate: expect a small fix round if the Linux build finds a type slip (the likeliest: closure inference in `space_apply`, annotated already).
- Moving a window to a space that is not showing minimises it; one moved into the showing space is brought back.
- A put-back question that needs approval closes the overview so the dock's card can be answered.
- With agentd down the strip shows only "Now" and the button groups by app with no note; the fallback note shows only when `local_model` was last seen.
