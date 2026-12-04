# Task 10: Files backend (report)

Base a1c5989. No tests written or run (ruling P36). Checked natively with `cargo check` for pikko-app-bridge, pikko-apps-core and pikko-shell-core, and `npx tsc --noEmit` in desktop/ui. pikko-app-host is Linux/GTK only and was NOT compiled (no gtk4 on this Mac), so it has been read, not built.

## Built
- app-bridge: all Files calls (`files_*`), reply types in `app-bridge/src/files.rs`, size limits for Files calls in `decode.rs`, `namespace()` mapping. TS bindings under `ui/src/gen/apps/` written by hand in ts-rs's format (no doc comments), so `cargo test -p pikko-app-bridge` will rewrite them.
- app-host `apps/files/`: `mod.rs` (token resolve and root checks, agent ask/approve/decline/undo, dispatch), `list.rs` (places, 500-entry pages with a kept enumerator, search and smart folders on a worker thread within SMART_BUDGET), `ops.rs` (open, open with, new folder, rename, clipboard, drag, paste/drop, trash, undo), `bin.rs`, `preview.rs`, `trash.rs` (`TrashStore`, `GioTrash`).
- `AppBackend::dynamic()` so Files serves thumbnails at `pikko://app/files/thumb/<token>`; `backend_for(Files)`; home root canonicalised in app.rs; Files .desktop completed (stub removed, MimeType inode/directory).
- Small additive changes elsewhere: `AgentClient::ask_accepting` (sends `accept: ["file_results"]`), `UndoStep::Batch`, `sort_by_meta` in apps-core, `bin::goes_in_days` made pub.

## Left out
- `DirTrash` and every test, rig script and golden (P36).
- Sorting is per page (a 100k-file folder is not globally sorted; the page sorts what it has).
- Drives (Task 11): `Roots.drives` is empty, so Delete forever on a no-Bin drive is written but unreachable now.
- Launch-argument-outside-roots message is the page's (Task 12+).

## Concerns
- host crate uncompiled: expect a few type errors on first Linux build.
- A move of a folder across drives copies it then sends the original to the Bin (no undo step for that case).
- GIO's own cross-device move of a plain file writes directly to the final name (GIO's fallback, not `.pikko-part`).
- Empty Bin deletes by Bin id; an item re-binned under the same name between question and confirm could be deleted too.
