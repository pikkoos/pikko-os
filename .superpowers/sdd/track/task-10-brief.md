### Task 10: Files backend: listing, operations, Bin, undo

Runs in the Docker rig (GIO). 

**Files:**
- Create: `desktop/app-host/src/apps/files/{mod.rs,list.rs,ops.rs,bin.rs,preview.rs,trash.rs}` (`trash.rs` holds `trait TrashStore`, `GioTrash` and the test-only `DirTrash`, ruling 22).
- Modify: `app-bridge/src/call.rs` (the Files variants below), `desktop/apps/data/org.pikkoos.Files.desktop`.
- Test: `desktop/docker/app-tests/{t_files_backend.sh,t_files_trash.sh}` (a test `pikko-app files` driven through `CallAs`), `desktop/app-host/tests/files_ops.rs`.

**Interfaces:**
- **Consumes:** Tasks 0, 3, 4, 9, 16 (`Response::FileResults`); SP1 Task 28 (`pikko_shell_core::bin::{first_start, expired, moved_by_pikko}`, `HistoryItem`).
- **Produces** (calls; every location is a token the host issued: per window, stable for the same target, kept until the window closes or the target's drive goes away, ruling 20):
  - `FilesPlaces` → `Vec<Place { id: String, label: String, kind: PlaceKind, token: String }>` (Home, Desktop, Documents, Downloads, Pictures, Music, Videos, Recent, Bin; drives come in Task 11).
  - `FilesList { token: String, offset: u32 }` → `Listing { crumbs: Vec<Crumb { label, token }>, entries: Vec<Entry { token, name, kind, size, modified, is_dir, hidden, link_outside: bool }>, next_offset: Option<u32> }`. Pages of 500, enumerated with `enumerate_children_async`, never blocking the main loop. `display_name` is applied to every name.
  - `FilesOpen { token }` (default handler through `gio::AppInfo`, files only; a folder navigates), `FilesOpenWithList { token }` → `Vec<{ desktop_id, name }>` and `FilesOpenWith { token, desktop_id }` (only ids from that list).
  - `FilesNewFolder { parent: String, name: String }`, `FilesRename { token, name }`, `FilesClipboardSet { items: Vec<String>, mode: PasteMode }` (Ctrl+C / Ctrl+X: resolves the tokens to targets and stores them in `AppShared.clipboard`, replacing it), `FilesPaste { dest: String }` (pastes `AppShared.clipboard` into `dest`; after a Move the clipboard is cleared; an empty clipboard says "Nothing to paste."), `FilesDragStart { items: Vec<String>, mode: PasteMode }` and `FilesDrop { dest: String, copy: bool }` (the same, through `AppShared.drag`, so a drag between two Files windows of the process works; a drop with no host-held drag is ignored; `FilesDragEnd` clears it), `FilesTrash { tokens: Vec<String> }`, `FilesDeleteForever { tokens: Vec<String> }` (allowed only inside the Bin, or for a drive whose Bin is unsupported), `FilesUndo`.
  - `FilesBinList` → `{ items: Vec<BinItem { token, name, original_dir, deleted_at }>, moved: Vec<MovedItem { change_id, summary, at }> }`, `FilesBinRestore { token }` (refuses to overwrite: "Something with that name is already there."), `FilesBinEmptyRequest` → `{ count }`, `FilesBinEmptyConfirm`. Copy for the confirm: "Delete {n} items forever? Snapshots don't cover the bin, so this can't be undone." with **Delete forever** / **Keep them**. "Moved by Pikko: undo works for 7 days" rows come from `moved_by_pikko` and use `AgentUndo { change_id }`.
  - `FilesPreview { token }` → `Preview::{ Text { head: String }, Image { thumb: String }, None { reason: String } }`. Text is the first 4 KB through the Task 22 decoder rules (until then, UTF-8 only). Images are a PNG scaled to at most 512 px, served at `pikko://app/files/thumb/<token>`; a file over 50 MB or over 100 megapixels gives `None { reason: "Too big to preview" }`.
  - `FilesSearch { token: String, text: String }` → a bounded name filter under that folder with `SMART_BUDGET`; `FilesSmart { which: SmartFolder }`.
  - `FilesAsk { text }` is `AgentAsk`, and the host sends `Request::Ask { accept: ["file_results"] }` for Files only. A `Response::FileResults` becomes `AppAgentReply::Files`: each path is canonicalised and checked with `Roots::contains`, kept paths get a token (`FileResultView.folder` is the home-relative folder as text), and the count of dropped paths is `hidden` (the page says "{n} results are outside your files and are hidden."). The page never sees a path.
  - Every path is canonicalised before use and checked with `Roots::contains`. A symlink whose target is outside is listed with `link_outside: true` and refused by every call except `FilesTrash`/`FilesRename` of the link itself.
  - Every operation that moves or removes pushes an `UndoStep`. `FilesUndo` pops one and answers in plain words when things have changed ("That was already moved.").
  - **Trash** goes through `TrashStore`, never GIO directly (ruling 22). `FilesBinList`, restore, delete forever and empty all use it, and `bin.rs` (SP1) supplies only the 30-day and 7-day rules.
  - Paste uses `gio::File::copy_async`/`move_async` with `FileCopyFlags::NONE` and `unique_name` for conflicts. Partial copies are written to `name.pikko-part` and renamed on success.
- [ ] **Step 1: Failing tests:**
  - `files_ops.rs` (tempdir home; copy and move through real GIO, trash through `DirTrash`; run with `with-bus.sh`):
    - `copy_in_one_folder_paste_in_another` (`FilesClipboardSet` on a listing of A, a listing of B, `FilesPaste` into B: the file is there, and the tokens from A still resolve);
    - `cut_paste_moves_and_clears_clipboard`;
    - `drag_between_two_windows` (two `AppCtx` with separate token tables and one `AppShared`: `FilesDragStart` in window 1, `FilesDrop` in window 2 copies; a `FilesDrop` with no drag does nothing);
    - `token_for_a_vanished_item_says_not_there` (replaces the old "old listing" test);
    - `file_results_outside_roots_are_dropped_and_counted`;
    - `copy_conflict_keeps_both` (`a.txt` pasted onto itself gives `a (2).txt`, the original untouched);
    - `move_then_undo_moves_back`;
    - `trash_then_undo_restores`;
    - `new_folder_then_undo_removes_only_if_empty`;
    - `rename_rejects_slash_and_dotdot`;
    - `bin_restore_refuses_overwrite`;
    - `delete_forever_refused_outside_bin`;
    - `symlink_outside_roots_is_refused` (a link `~/etc -> /etc`: listed with `link_outside`, `FilesList` and `FilesOpen` on it fail with "That link leads outside your files.");
    - `image_preview_caps_dimensions` (a generated 200-megapixel PNG header).
  - Rig `t_files_trash.sh` (real GIO and gvfsd under `with-bus.sh`, with `XDG_DATA_HOME` and the fixtures in the same tempdir): `trash_then_undo_restores_with_gio`, `bin_list_shows_original_dir`, `empty_bin_confirm_then_empty`.
  - Rig `t_files_backend.sh`:
    - `big_folder_pages_and_stays_responsive`: 100 000 empty files; the first `FilesList` replies in under 500 ms, `next_offset` is `Some(500)`, and a concurrent `FilesNewFolder` call in the same second succeeds;
    - the bridge reply for a file named `"<b>x</b>‮.txt"` holds U+FFFD and no U+202E;
    - ask "free up space" through `AgentAsk` with agentd `--fake-system`, approve, and `FilesBinList.moved` has a row; `AgentUndo` puts the fake file back (the same flow as SP1's `t_bin.sh`).
- [ ] **Step 2:** Run `rig-run.sh with-bus.sh cargo test -p pikko-app-host --test files_ops` and `rig-run.sh … app-tests/run.sh t_files_backend t_files_trash`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Files backend with paged listing, safe operations, Bin and undo`.

