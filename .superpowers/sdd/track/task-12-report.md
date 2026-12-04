# Task 12 report: Files UI

Base: d81a0b4. No tests written or run (P36). Checked with `npx tsc --noEmit`, `npx eslint` and `node build.mjs` in desktop/ui: all clean. The Rust edits are not compiled (app-host is Linux-only); read carefully.

## Built
- `desktop/ui/src/apps/files/index.tsx` and `files.css`: sidebar (places, Devices with mount, eject and "Connect to a server", Bin with a count), breadcrumbs, filter (Ctrl+F; Enter searches), sort menu (name, date, size, kind, direction, hidden files), grid and list toggle, smart-folder chips (plain), preview pane (text, image thumb, none), Bin view (Put back, Empty Bin with the host's exact copy, "Moved by Pikko" rows with Put back via `agent_undo{change_id}`), status line with Undo.
- Ask Files: Working, Done (where-tag, Undo), Needs your OK (details, not-run, `approve_label`, one click only), Refused, errors, and a `Files` reply with one row per result and the "n results ... hidden" line. Click on a result navigates to its folder and selects it; Enter calls `files_open`. Esc on a Needs-your-OK card declines it.
- Drag and drop: `dragstart` sends `files_drag_start` and sets only `application/x-pikko-drag`; drops on folder rows, breadcrumbs, sidebar places and mounted drives send `files_drop {dest, copy: ctrlKey}` only when the marker is present; any other drop does nothing (and cannot navigate the view).
- Keyboard: arrows, Enter, Backspace, F2, Delete, Ctrl+C/X/V/Z/A/H, Ctrl+F, Esc. Delete in the Bin asks first ("Delete n items forever? ...", Delete forever / Keep them).
- Names are text nodes with `title`, clamped to two lines, `unicode-bidi: isolate`. A link that leads outside shows a mark and never opens.
- `_shell/index.tsx`: `AppApi.launch` (from the `app_ready` reply).

## Host edits the page needed (small, Rust)
- `window.rs` and `apps/files/mod.rs`: `app_ready` now also returns `launch {place, folder, notice}` for Files, so the page can open at `--place` or at a launch folder; a launch argument outside home and drives gives Home plus "That folder isn't in your files or drives." (ruling 8).
- `apps/files/list.rs`: `files_list` on a file's token lists the folder the file is in (only if inside the roots), which is how an Ask Files result is navigated to ("found through the result's token"). The page selects the file by name.

## Left out
- Playwright spec, goldens, axe run, rig script `t_files_ui.sh` and the mock bridge's Files answers (P36).
- Open with, context menus (not in the brief).
- Real-pointer drag is for Task 14 as the brief says.

## Concerns
- Rust edits uncompiled; `Launch` is `pub` in window.rs and used from files/mod.rs.
- Selecting a result by name is ambiguous only if names repeat, which a single folder does not allow.
- Window title is set to "Files: <folder>" per window.
- The toast and the card share the same bottom spot (a card hides the status line).

## Fix round 1

- Finding 1: added a `renameDone` ref in the Files app. `finishRename` returns early if it is already set, and sets it before `setRenaming(null)` and `focusList()`. The blur from moving focus no longer re-enters, so Esc cancels without renaming and Enter sends `files_rename` once. The ref is reset where rename starts (`startRename` and new folder).
- Finding 2: review-range note only, no change.
- No tests run (P36). `tsc --noEmit` run in desktop/ui.
