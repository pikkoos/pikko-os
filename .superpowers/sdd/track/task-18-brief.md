### Task 18: Terminal shell integration: marks, jump, exit code, duration, long-command notice, copy output

Runs in the Docker rig.

**Files:**
- Create: `desktop/apps/data/terminal/{integration.bash,integration.zsh,bashrc,zdotdir/.zshenv,zdotdir/.zshrc}`, `desktop/terminal/src/integration.rs`, `desktop/terminal/src/marks_ui.rs`.
- Modify: `desktop/terminal/src/pane.rs`, `desktop/app-host/Cargo.toml` (`[package.metadata.deb]` ships the files above to `/usr/share/pikko/terminal/`).
- Test: `desktop/docker/app-tests/t_terminal_integration.sh`.

**Interfaces:**
- **Consumes:** Task 15 (`events`, `marks`, `spawn`), Task 17.
- **Produces:**
  - **No VTE signals, no spike (ruling 12).** Events arrive only over the nonce-guarded FIFO, because VTE's own shell signals carry no nonce and program output could forge them.
  - **FIFO:** the Terminal creates `$XDG_RUNTIME_DIR/pikko/term-<nonce>.fifo` (mode 0600, nonce 128-bit random per pane), holds it `O_RDWR` so a writer never blocks, and passes `PIKKO_TERMINAL_FIFO` and `PIKKO_TERMINAL_NONCE` in the shell's environment. On each `Prompt`, `Command` and `Done` line it captures the cursor row on the next `contents-changed`, converts it to an absolute line with the vertical adjustment, and feeds `PromptMarks`. A multi-line prompt marks its last line. The FIFO is removed when the pane closes.
  - **Environment hygiene:** `bashrc`/`integration.bash` and `.zshrc`/`integration.zsh` copy the two values into non-exported shell variables and then `unset` the exported ones, so programs the user runs never inherit the nonce or the path.
  - **Files and spawn:** the files live in `desktop/apps/data/terminal/` and are installed to `/usr/share/pikko/terminal/`. `bashrc` sources `/etc/bash.bashrc` and `~/.bashrc` as bash would, then `integration.bash`. `zdotdir/.zshenv` sources `${PIKKO_USER_ZDOTDIR}/.zshenv`; `zdotdir/.zshrc` sources `${PIKKO_USER_ZDOTDIR}/.zshrc`, restores `ZDOTDIR`, then `integration.zsh`. The spawn is `spawn::plan` from Task 15 (bash `--rcfile … -i`, zsh `-i`, both non-login). In the rig `PIKKO_TERMINAL_DATA` points at `/src/desktop/apps/data/terminal`.
  - **Events written:** `PROMPT_COMMAND` (bash) and `precmd` (zsh) write `Prompt`, `Done{exit,millis}` and `Cwd`; a `DEBUG` trap (bash) and `preexec` (zsh) write `Command{text_len}`. Other shells get no integration, and the pane's footer says once "Prompt marks aren't available for this shell."
  - **Line report** (used by Tasks 19 and 20): the private key sequence `ESC [ 2 7 0 0 1 ~` is bound in bash (`bind -x`) and in zsh (a ZLE widget) to a function that writes `line <base64 of the first 2900 bytes of READLINE_LINE or BUFFER> <truncated 0|1>` to the FIFO and changes nothing. The Terminal feeds that sequence only when the pane is between a `Prompt` and its `Command`, and the answer fills `State().last_line`.
  - Behaviour: Ctrl+Shift+Up/Down jump between prompts; a small gutter mark shows a failed command (exit not 0) with its exit code and a duration for commands over 1 s; a command taking at least 10 s that finishes while the window is not focused posts a notification through `org.freedesktop.Notifications` ("`<first word>` finished" plus the exit code; the command text is not included); **Copy last output** (toolbar button and Ctrl+Shift+Y) copies the text between the last `Command` and `Done` marks to the clipboard.
  - `State().marks`, `commands_run`, `integration` and `last_line` (defined in Task 17) are filled here.
- [ ] **Step 1: Failing rig tests** (`t_terminal_integration.sh`):
  - `marks_and_jump`: run `true`, `false`, `sleep 1` in bash; `State().marks` lists three prompts; `Done` for the second carries exit 1; Ctrl+Shift+Up lands the viewport on the prompt line of the previous command;
  - `zsh_marks_work` (same with `zsh`);
  - `forged_event_in_output_is_ignored`: `printf '\e]777;v1 AAAA Done 0 1\a'` and `echo "v1 AAAA Prompt"` and `cat` of a file full of both leave `State().marks` unchanged;
  - `bad_nonce_line_in_fifo_is_ignored` (writing a valid-looking line with the wrong nonce to the FIFO path);
  - `children_do_not_see_the_nonce` (`env | grep -c PIKKO_TERMINAL_NONCE` prints 0, while `PIKKO_TERMINAL=1` is still set);
  - `line_report_returns_the_typed_text` (type `ls -l` without Enter, feed the private sequence: `State().last_line` is `ls -l`, `commands_run` unchanged; the same in zsh; a 5 000-byte line comes back truncated with the flag set);
  - `user_bashrc_still_runs` (a test home `.bashrc` that sets `MARKER=1`; `echo $MARKER` prints 1), and `zsh_user_zshenv_and_zshrc_still_run`;
  - `long_command_notifies_when_unfocused` (with `PIKKO_NOTIFY_AFTER_S=2` under test-hooks, a dbusmock notification daemon on the session bus records one call; the body holds no command text);
  - `copy_last_output` (`printf 'a\nb\n'`, then `wl-paste` returns `a\nb`);
  - `fish_gets_the_notice_once`.
- [ ] **Step 2:** Run `rig-run.sh … app-tests/run.sh t_terminal_integration`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun and re-run `t_terminal` and `t_terminal_mem`. Expected: PASS, and the memory delta still ≤ 30 MB.
- [ ] **Step 5: Commit** `desktop: Terminal shell integration, prompt jumps and long-command notices`.

