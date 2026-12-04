# Task 20 report: Terminal `#` asks (suggest only, never run)

Base 69f00ff. Branch sp5-track. Status: DONE_WITH_CONCERNS (nothing compiled or run: P36; vte4/gtk4 do not build on this Mac).

## Built
- `desktop/terminal/src/ask.rs`: `Outcome` and `suggest_blocking(question)`. Sends only `Request::SuggestCommand { text }` through `AgentClient::call` on a short-lived current-thread tokio runtime (run via `gio::spawn_blocking`, so the GTK loop never waits). `Suggestion` -> parts + place; `Refused`/`Error` -> agentd's message; `NeedsApproval` -> `Request::Decline { id }` then "stopped"; `Done` -> "stopped"; anything else -> a plain unreadable-answer message; agentd down -> "Pikko's assistant isn't running.". A `test-hooks` build honours `$PIKKO_AGENTD_SOCKET`.
- `desktop/terminal/src/suggest_card.rs`: native `SuggestCard` under each pane. Working state; command in mono; "`bit` means `meaning`" lines; where-tag only from `place`; a `classify` warning shown inside the card; buttons **Put at my prompt** and **Close** (Escape closes). Re-runs `validate_suggestion` at show time and again at the click; a refusal shows `SuggestionRefusal::words()` with the command made readable (line breaks and control characters drawn as marks) and no put button. No run action exists.
- `pane.rs`: in `guard_line`, `parse_ask(line)` is checked before `classify`. On a `#` line the Return is fed (shell treats it as a comment), then the card asks. Put at my prompt feeds Ctrl+E, Ctrl+U and the command text only (validated once more in `put_at_prompt`), never a Return. A newer ask or a closed card drops an older answer. With broadcast on, only the pane being typed in asks.
- `test_hooks.rs`: `State.card` (focused pane) with state, tag, command, parts, warning, message, buttons.
- `Cargo.toml`: pikko-shell-core, pikko-ipc, tokio (rt, net, io-util, time, sync); Cargo.lock updated by `cargo metadata --offline`.

## Left out
- Step 1, 2, 4 (t_terminal_ask.sh, rig runs): P36.
- Where-tag in the working state: `AgentClient::call` does not report `Working` lines, so the working card has no tag until the answer. Adding a progress callback to shell-core was judged out of scope.

## Concerns
1. Never compiled; a first Linux build may need small API fixes (gio::spawn_blocking, label/accessible calls).
2. `#` asks need shell integration (the line comes from the `line` event); panes without it treat `# ...` as a plain comment and never call agentd. A `#` line over 500 characters is not an ask.
3. `Done` from agentd (a change already made) shows only the "stopped" words, as the brief says; no undo offered.
4. The detached request cannot be cancelled when the card is closed; its answer is dropped.
