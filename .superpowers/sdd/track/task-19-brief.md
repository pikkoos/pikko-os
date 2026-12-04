### Task 19: Terminal danger warnings, paste guard and broadcast typing

Runs in the Docker rig.

**Files:**
- Create: `desktop/terminal/src/{danger_bar.rs,paste.rs,broadcast.rs}`.
- Modify: `desktop/terminal/src/pane.rs`, `tab.rs`.
- Test: `desktop/docker/app-tests/t_terminal_danger.sh`.

**Interfaces:**
- **Consumes:** Tasks 15 (`danger::classify`), 17, 18 (the `line` event and the at-prompt state).
- **Produces:**
  - **Enter guard:** a capture-phase key controller on the pane. On Return, when integration is active and the pane is between a `Prompt` and its `Command`, it swallows the key, feeds the line-report sequence (Task 18), and waits up to 500 ms for the `line` event. No screen is read. `classify` runs on the line's text. With no warning (and no `#` ask, Task 20) it feeds Return through `Pane::feed_child`, so the controller does not see it again. With a warning it shows the `DangerBar` (a native widget under the pane): **Cancel** (the line stays typed, nothing is fed), **Run anyway** (feeds the Return) and, when `safer` exists, the safer button (**Move to Bin instead**: feeds Ctrl+E, Ctrl+U and the replacement text, never a Return). The bar says the warning's plain text. If no `line` event arrives in 500 ms (the shell is busy), it feeds the Return and counts `State().guard_timeouts` (the guard is a nudge, ruling 11). A truncated line is classified on its first 2900 bytes.
  - **Paste guard:** every paste (Ctrl+Shift+V, middle click, Shift+Insert) is read as text, run through `classify` line by line, and if it has a warning or contains a newline together with any warning, the paste is held and the bar shows the text with the warning. **Paste anyway** calls `Pane::paste`; **Cancel** drops it. A multi-line paste with no warning goes straight through.
  - **Broadcast:** Ctrl+Shift+B toggles "type into every pane in this tab". The tab strip shows an obvious banner while on. Broadcast keystrokes pass through the same Enter guard on each pane.
  - The guard is off for panes without integration, and the footer from Task 18 says so.
- [ ] **Step 1: Failing rig tests** (`t_terminal_danger.sh`, bash with integration):
  - `rm_rf_warns_and_cancel_runs_nothing`: create `/tmp/x/keep`, type `rm -rf /tmp/x`, Return: the bar appears (AT-SPI), nothing is deleted; **Cancel** keeps the line typed;
  - `run_anyway_runs_it` (fixture file is gone only after **Run anyway**);
  - `move_to_bin_instead_puts_gio_trash_at_prompt_without_running` (`gio trash -- /tmp/x` is typed, the folder still exists until Return);
  - `paste_with_newline_and_rm_rf_warns_before_feeding`: put `echo hi\nrm -rf /tmp/x\n` on the clipboard (`wl-copy`), Ctrl+Shift+V: the bar shows and `State().pty_bytes_fed` has not grown; **Cancel** leaves it unchanged;
  - `plain_multiline_paste_goes_through`;
  - `harmless_commands_never_show_the_bar` (`ls`, `rm file`);
  - `no_line_report_in_500ms_feeds_return_and_counts` (a pane running `sleep 5`, forced to the at-prompt state with the test hook `ForceAtPrompt(pane)`: Return reaches the pty after 500 ms and `guard_timeouts` is 1);
  - `broadcast_types_into_two_panes_and_guard_applies` (the banner shows; `rm -rf` typed once warns in both panes).
- [ ] **Step 2:** Run `rig-run.sh … run.sh t_terminal_danger`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun with `t_terminal_integration`. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Terminal danger warnings, paste guard and broadcast typing`.

