### Task 13: The Bin moves into Files

Runs in the Docker rig and UI image. Modifies SP1 files after SP1 Tasks 27, 28 and 29 merge.

**Files:**
- Modify: `desktop/bridge/src/{surface.rs,call.rs}` (remove `Surface::BinWindow`, the `Bin` namespace calls, and their rows in the table), `desktop/shell/src/surfaces/binwin.rs` (delete), `desktop/ui/src/surfaces/bin/*` (delete), `desktop/ui/tests/bin.spec.ts` (delete; its assertions live in `files.spec.ts`), `desktop/shell/src/native/icons.rs` (Bin icon opens Files), the menu bar and command bar "Empty Bin", `desktop/apps/data/org.pikkoos.Files.desktop` (add `[Desktop Action Bin]`).
- Keep: `pikko_shell_core::bin` and the daily purge pass (shell side); only the window moves.
- Test: `desktop/docker/session-tests/t_bin.sh` (rewritten), `desktop/app-bridge/tests/decode.rs`.

**Interfaces:**
- **Consumes:** Task 12; SP1 Task 28's `ShellTarget::BinWindow` and `bin.rs`.
- **Produces:**
  - `ShellTarget::BinWindow` now launches `org.pikkoos.Files.desktop` with its **Bin** desktop action (`Exec=pikko-app files --place bin`). `services::apps::launch_action(desktop_id: &str, action: &str)` accepts only that pair.
  - The Bin desktop icon, its drop target, and the label "Bin (n)" are unchanged.
  - Command bar **Empty Bin** still asks first, and opens Files at the Bin's confirm.
  - The Bin's 30-day rule, the 7-day "Moved by Pikko" rule and the copy are unchanged (they now live in Task 10's calls over the same `bin.rs`).
- [ ] **Step 1: Failing tests:**
  - `t_bin.sh` rewritten: clicking Bin (or `ShellOpen{BinWindow}` through `CallAs`) opens a window with app id `org.pikkoos.Files` showing the Bin place; the "free up space" approve flow shows "Moved by Pikko", **Put back** restores the fake file; dropping a file on the icon (the `DropOnBin(uri)` hook from SP1 Task 27) raises the label to "Bin (1)" and the file shows in Files.
  - `decode.rs` (bridge): `bin_window_surface_is_gone` (decoding for the old surface name fails to compile; asserted by a `trybuild` test).
  - Playwright: the Bin assertions of the removed `bin.spec.ts` pass in `files.spec.ts`.
- [ ] **Step 2:** Run `rig-run.sh … session-tests/run.sh t_bin` and `ui-run.sh … files`. Expected: FAIL.
- [ ] **Step 3: Implement.** Run SP1's other session tests afterwards to prove nothing else used the old window.
- [ ] **Step 4:** Rerun, plus `cargo test -p pikko-bridge -p pikko-shell-core`, the full `session-tests/run.sh` and `app-tests/run.sh`. Expected: all PASS.
- [ ] **Step 5: Commit** `desktop: the Bin lives in Files (9.2.2)`.

