### Task 20: Terminal `#` asks (suggest only, never run)

Runs in the Docker rig (agentd `--fake-system --fake-cloud`).

**Files:**
- Create: `desktop/terminal/src/{ask.rs,suggest_card.rs}`.
- Modify: `desktop/terminal/src/pane.rs`, `desktop/terminal/Cargo.toml` (depends on `pikko-shell-core` for `AgentClient`).
- Test: `desktop/docker/app-tests/t_terminal_ask.sh`.

**Interfaces:**
- **Consumes:** Task 15 (`ask::{parse_ask, validate_suggestion}`), Task 16 (`Request::SuggestCommand`, `Response::Suggestion`), Task 17, Tasks 18 and 19 (the `line` event and the Enter guard), SP1 Task 9 (`AgentClient::call`).
- **Produces:**
  - The `#` line is detected on Return by the Task 19 guard from the `line` event's text (`parse_ask`). The guard then feeds the Return, so the shell treats it as a comment and returns to a new prompt (bash keeps comment lines in history). The Terminal sends `SuggestCommand { text }` through `AgentClient::call`. Terminal output and scrollback are never sent in SP5 (masking is a later phase).
  - `suggest_card::SuggestCard` (native, under the pane): working state with where-tag, then the command in the mono font, each part as "`bit` means…" lines, buttons **Put at my prompt** and **Close**. The where-tag says "on this device" or "in the cloud" only from `place`; with no `place` it shows no tag. A warning from `classify` on the suggested command is shown inside the card as well.
  - **Put at my prompt** runs `validate_suggestion` again, then `feed_child` of the command text only (Ctrl+E, Ctrl+U before it; never Return, never a newline). A refusal shows `SuggestionRefusal::words()` and offers no put button. There is no "run" action anywhere in the card.
  - A `Refused`, `Error`, or any response other than `Suggestion` shows its plain message. A `NeedsApproval` or `Done` (an agentd that ignores the new request) shows "Pikko wanted to do something instead of suggesting a command, so I stopped." and declines a pending approval with `Request::Decline`.
  - agentd down: "Pikko's assistant isn't running." with no card button.
- [ ] **Step 1: Failing rig tests:**
  - `hash_line_shows_card_and_runs_nothing`: type `# find big files in Downloads`, Return: the card shows `du -ah ~/Downloads | sort -rh | head -n 10`, its three parts and "on this device"; a marker file the test planted in `~/Downloads` is untouched and `State().commands_run` has no entry after the `#` line;
  - `put_at_prompt_does_not_press_enter`: after the button, the pane's current line holds the command, no `Command` event arrives, and nothing ran;
  - `suggestion_with_newline_is_not_put_at_prompt`: with a test hook that makes the fake agentd return `"ls\nrm -rf ~"` (bypassing Task 16's own check by a canned socket), the card shows the refusal words and has no put button;
  - `esc_in_suggestion_is_refused` (`"ls\x1b[2J"`);
  - `approval_reply_is_not_a_suggestion` (the fake socket answers `NeedsApproval`; the card says it stopped; a decline request is seen);
  - `cloud_tag_under_fake_cloud`;
  - `assistant_down_message`;
  - `ask_without_hash_never_calls_agentd` (the fake socket records zero requests for `echo # no`).
- [ ] **Step 2:** Run `rig-run.sh … run.sh t_terminal_ask`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun with all `t_terminal*`. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Terminal # asks that suggest and never run`.

