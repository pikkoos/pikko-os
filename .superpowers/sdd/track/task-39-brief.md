### Task 39: Shell: command-bar window actions

**Where:** Docker UI and Docker rig.

**Files:** Modify `desktop/bridge/src/call.rs` (`WindowAction` gains `SnapLeftHalf, SnapRightHalf, ThirdLeft, ThirdMiddle, ThirdRight, Centre, NextScreen`), `desktop/shell/src/wl/mod.rs` (`WlCommand::Action(u64, WindowAction)` using P3 with the stored `zwlr_foreign_toplevel_handle_v1`), the command bar's Windows mode UI, `desktop/ui/tests/cmdbar-modes.spec.ts`; Create `desktop/docker/cc-tests/t_window_actions.sh`.

**Interfaces:** Consumes SP1 Task 22's Windows mode and `WindowsAct { id, action }`, Task 11's `WorkerHandle::send`. On a Pikko session the Windows mode shows the new actions as an Actions-menu group "Place" (halves, thirds, centre, next screen); on stock labwc (the P3 global absent) those entries are hidden.

- [ ] **Step 1: Failing tests:** Playwright: `windows_mode_actions_menu_lists_place_actions_by_keyboard`; `place_actions_hidden_when_the_host_says_unsupported`; golden `cmdbar-windows-place`; axe clean. Rig: `left_half_via_the_command_bar_moves_the_window` (open with Super+Space, type, choose "Left half"; the `probe toplevels` geometry is the left half); `next_screen_moves_to_the_other_output`; `place_actions_unsupported_on_stock_labwc` (run once with `RIG_LABWC` unset).
- [ ] **Step 2:** `ui-run.sh npx playwright test cmdbar-modes` and `rig-run.sh desktop/docker/cc-tests/run.sh window_actions`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: command-bar window placement (halves, thirds, centre, next screen)`.

