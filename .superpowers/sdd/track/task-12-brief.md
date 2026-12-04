### Task 12: Files UI

Runs in the Docker UI image and the rig.

**Files:**
- Create: `desktop/ui/src/apps/files/*` (sidebar, toolbar, breadcrumbs, grid and list views, preview pane, Bin view, ask card).
- Modify: `desktop/apps/data/org.pikkoos.Files.desktop` (`Exec=pikko-app files %U`, `MimeType=inode/directory;`, `StartupWMClass=org.pikkoos.Files`).
- Test: `desktop/ui/tests/files.spec.ts`, `desktop/docker/app-tests/t_files_ui.sh`.

**Interfaces:**
- **Consumes:** Tasks 10 and 11 (every call above), Task 16 (through `AppAgentReply::Files`), SP1 Task 13 (`Card`, `Button`, where-tag).
- **Produces:**
  - Layout from the AppFiles board: sidebar (places, **Devices**, Bin with a count), breadcrumbs, sort menu, grid and list toggle, smart-folder row (Recent, Pictures, Documents, Large files; plain, with no "Made by AI" mark), preview pane, **Ask Files** box.
  - Ask Files shows agentd's reply as the dock does: Working, Done with where-tag, Needs your OK with the exact list and the `approve_label`, Refused. Approve disables itself after one click. A `Files` reply shows the message with its where-tag and one row per result (name as text, folder, size, date). Clicking a row navigates to its folder and selects it (`FilesList` on the folder, found through the result's token); Enter on a row calls `FilesOpen`. The "n results are hidden" line shows when `hidden > 0`.
  - **Drag and drop:** `dragstart` sends `FilesDragStart` and sets only the marker type `application/x-pikko-drag` in `dataTransfer`; `drop` on a folder row, a breadcrumb or the sidebar sends `FilesDrop { dest, copy: ctrlKey }` when that marker is present. A drop with no marker (a file from outside) does nothing.
  - Keyboard: arrows move, Enter opens, Backspace goes up, F2 renames, Delete trashes, Ctrl+C/X send `FilesClipboardSet`, Ctrl+V sends `FilesPaste { dest: current folder }` (so copy in one folder pastes in another), Ctrl+Z calls `FilesUndo`, Ctrl+F focuses the filter, Esc closes cards and returns focus.
  - File names render as text nodes with `title` fallback; long names clamp to two lines (as the board).
  - The page opens at `--place` (`home` by default, `recent`, `bin`). A launch URI is handled by the backend (ruling 8).
  - Windows: each `pikko-app files` invocation with a different place opens a new window in the same process.
- [ ] **Step 1: Failing tests:**
  - Playwright `files.spec.ts` (mock bridge):
    - `arrow keys and Enter navigate`;
    - `F2 rename sends files_rename`;
    - `a name with markup and RTL override renders as text` (the DOM has no `<b>` or `<img>` element);
    - `ctrl+z sends files_undo`;
    - `copy in one folder then paste in another sends clipboard_set then paste`;
    - `drag from one window and drop in another sends drag_start then drop` (two pages sharing one mock host);
    - `a drop without the pikko marker sends nothing`;
    - `file results render as rows; click navigates; hidden count shows`;
    - `bin empty asks with the exact copy`;
    - `moved by pikko put back sends its change_id`;
    - `ask files approve double click sends one request`;
    - `link outside shows the mark and no open`;
    - goldens `files-grid`, `files-list`, `files-bin`; axe clean.
  - Rig `t_files_ui.sh`: `pikko-app files --place home` in a test home shows the five fixture files in the AT-SPI dump with role and name; `rig_key Down Return` opens a folder; `pikko-app files /etc` shows Home with "That folder isn't in your files or drives."; two `pikko-app files` windows plus `CallAs` `FilesDragStart`/`FilesDrop` from one to the other copies the file (real pointer drag is checked at Task 14, because the headless rig has no pointer).
- [ ] **Step 2:** Run `ui-run.sh … files` and `rig-run.sh … run.sh t_files_ui`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Files app UI`.

