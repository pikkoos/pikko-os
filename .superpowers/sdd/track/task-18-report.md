# Task 18 report: Terminal shell integration

Base e9e451b. Branch sp5-track. Status: DONE_WITH_CONCERNS (nothing compiled or run: P36, and vte4/gtk4 do not build on this Mac).

## Built
- Data (moved with git mv from desktop/terminal/data to desktop/apps/data/terminal/): bashrc, zdotdir/.zshenv, zdotdir/.zshrc (rewritten), new integration.bash and integration.zsh.
  - Both shells copy PIKKO_TERMINAL_FIFO / PIKKO_TERMINAL_NONCE into non-exported variables and unset them before the person's own rc files run (bashrc top, .zshenv top; the integration files do it again if needed). The Terminal also strips both from an inherited environment.
  - Events (lowercase wire kinds from Task 15): prompt, done {exit, millis}, cwd, command {len} (bash DEBUG trap chained with any trap the person had; zsh preexec), line {base64 first 2900 bytes, truncated}. Writes go only to a real FIFO (`-p` test), so a missing path is never created as a file.
  - Typed-line report: ESC [ 27001 ~ bound with `bind -x` (bash) and a ZLE widget (zsh, emacs/viins/vicmd); it changes nothing. A truncated UTF-8 tail is dropped so the text stays valid.
  - OSC 7 kept for new-tab folders.
- desktop/terminal/src/integration.rs: per-pane FIFO `$XDG_RUNTIME_DIR/pikko/term-<nonce>.fifo` (dir 0700, owner-checked, fifo 0600, 128-bit nonce from /dev/urandom), held O_RDWR|O_CLOEXEC, read through a GIO FileInputStream, lines over 4 KB dropped, every line through `parse_line` (wrong nonce ignored). Removed when the pane's shell exits or the pane drops. No VTE shell signals are used (ruling 12).
- desktop/terminal/src/marks_ui.rs: queued Prompt/Command/Done events get the cursor row on the next screen change (Prompt: after 30 ms of quiet so a multi-line prompt marks its last line; Command/Done: next change or 15 ms), converted with vadjustment (upper - page_size + row), fed to PromptMarks plus a per-command record. Gutter (84 px, drawn with cairo) shows a red dot and the exit code for failures and a duration for commands over 1 s. Ctrl+Shift+Up/Down jump (window.rs). Copy last output: footer button and Ctrl+Shift+Y, text from the Command row to the Done row, trailing newlines trimmed. Long-command notice (>= 10 s, window not active) via gio::Notification (fdo Notifications): title "<first word> finished", body "Exit code N", no command text; the first word is read off the screen at the prompt row. Footer note "Prompt marks aren't available for this shell." once per pane for other shells (hides after 6 s).
- pane.rs: root is now body (gutter + terminal) plus footer; spawn opens the channel and passes the two variables; cwd prefers the shell's reported folder. test_hooks.rs: State fills marks, commands_run, last_line (focused pane) and integration (true after a real prompt); extra method Integration() returns per-command exit/millis and the truncated flag (State has no field for them). PIKKO_NOTIFY_AFTER_S read only under test-hooks.
- Packaging: app-host/Cargo.toml deb assets now from apps/data/terminal plus the two integration files; apps-package-test.sh checks them and treats PIKKO_NOTIFY_AFTER_S as a hook string; docker/app-tests/terminal.sh copies the new data path. Cargo: libc 0.2 added to pikko-terminal (Cargo.lock edited by hand).

## Left out
- Step 1/2/4 (rig tests t_terminal_integration.sh, running t_terminal, t_terminal_mem, memory gate): P36. The test file was not written.

## Concerns
1. Never compiled (pikko-terminal needs libvte/gtk4, Linux only). APIs were checked against the vte4 0.10 / gtk4 0.11 / gio 0.22 sources in the cargo registry, but a first Linux build may need small fixes.
2. When the 10 000-line scrollback is full, lines scroll out silently and VTE gives no signal, so older marks drift (on_scrolled_out is never called). Jumps may then land on the wrong line. No data loss.
3. Row capture is timing-based (screen change or 15 ms), as the brief says "next contents-changed"; for a command with heavy output the Command row can be a few lines late, and Copy last output could then miss the first lines.
4. glib has no unix-fd source in 0.22 and gio-unix is not vendored, so the FIFO is read via GFile read (opening cannot block because the Terminal holds a writer).
5. Brief said the DEBUG trap writes Command{text_len}: in bash it is the length of the simple command, not of the whole typed line (zsh gives the whole line).
6. The gutter is drawn, not exposed to screen readers; the exit code is also in the notification and text, but a gutter accessible description is not done.

## Fix round 1

- integration.bash: `__pikko_armed=0` now set at the top of `__pikko_precmd` (after `local ec=$?`).
- Also: the DEBUG trap fires on the `__pikko_precmd` call itself before the function body can disarm, so the trap now passes `$BASH_COMMAND` and `__pikko_debug` ignores a command equal to `__pikko_precmd`. Without this the spurious `command` event would still fire.
- Checked with `bash -n` only (no tests, per P36).
