# Task 19 report: Terminal danger warnings, paste guard, broadcast typing

Base d15f804. Branch sp5-track. Status: DONE_WITH_CONCERNS (nothing compiled or run: P36; vte4/gtk4 do not build on this Mac).

## Built
- danger_bar.rs: native DangerBar under each pane (title, plain text, optional held-paste text, buttons). First button is Cancel and holds focus; Escape = Cancel. Keeps a plain BarInfo for the test hooks.
- paste.rs: `paste_warning` classifies a paste line by line (split on LF and CR).
- broadcast.rs: banner widget and key-to-bytes mapping for mirrored keys.
- pane.rs: capture-phase key controller (Enter guard, Ctrl+Shift+V / Shift+Insert paste guard, broadcast mirroring) and a middle-click paste gesture.
  - Enter guard: Return, keypad Enter, Ctrl+J, Ctrl+M, only with integration active and phase AtPrompt. Swallows, feeds the line-report keys, waits 500 ms for `line` (resolved in marks_ui.rs on_shell_event). No warning: feeds Return through `feed_child`. Warning: bar with Cancel / Run anyway / safer button (Ctrl+E, Ctrl+U, replacement text, never Return; control bytes stripped). Timeout: feeds Return and counts `guard_timeouts`. Line cut at 2900 bytes on a char edge before classify. Extra Returns while waiting or while the bar is up are dropped.
  - Paste guard: clipboard/primary read as text; no warning goes straight to `Pane::paste`; a warning holds it behind the bar (Paste anyway / Cancel). Applies even without integration.
- tab.rs / window.rs: Ctrl+Shift+B toggles broadcast; banner across the tab and a "[Broadcast]" tab label. Mirrored keys go to the other panes; Return runs each pane's own guard.
- app.rs: `guard_timeouts` counter. test_hooks.rs: State fills `guard_timeouts`, `bar` (focused pane), plus `bars` and `broadcast`; new `ForceAtPrompt(pane)` method.
- Footer note for non-integrated panes now also says the Enter danger check is off.

## Left out
- Steps 1, 2, 4 (t_terminal_danger.sh, rig runs): P36.

## Concerns
1. Never compiled; a first Linux build may need small API fixes.
2. Middle click is left to the program while the shell is known to be running one (so mouse-using apps keep it); at that moment a middle-click paste is unguarded. Without integration it is always intercepted, which stops mouse-reporting apps getting middle click.
3. Drag-and-drop text and VTE menu "Paste" are not guarded.
4. Typing during the 500 ms wait is not part of the checked line (nudge, ruling 11).
5. Broadcast mirrors text, Backspace, Tab, Esc, arrows, Home/End/Delete and Ctrl+letter only.
6. With broadcast and a warning in several panes, each shows its own bar; focus ends on the last one shown.
