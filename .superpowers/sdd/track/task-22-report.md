# Task 22 report: native prompt card and Pikko's polkit agent

Base: 29a12c8. No tests written or run (P36); only `cargo check -p pikko-shell-core` was run (passes). `pikko-shell` is Linux/GTK-only and was not compiled, so the shell-side code is unchecked.

## Built
- `shell-core/src/prompts.rs`: `PromptKind`, `PromptRegistry` (open/close/any_open).
- `shell-core/src/callername.rs`: `caller_name(cgroup, exe, apps)`; systemd, gnome and flatpak app scopes map through `apps`, else the exe file name; control chars stripped, 64-char cap; `None` means "An app".
- `shell/src/native/prompt.rs`: `PromptSpec`, `PromptResult`, `show()`; one 420 px card on an overlay layer surface, namespace `pikko-prompt`, keyboard Exclusive, Esc cancels, entry cleared after reading, accessible names, confirm-only mode without a field, note label with alert role. `secret_prompt::ask` is now a thin wrapper (same signature).
- `shell/src/services/polkit_ui.rs`: `ShellPromptUi` (`PromptUi`) plus a loop that registers the agent for the own session on the system bus (allowed caller uid 0) and re-registers when polkitd changes owner or the bus returns. Title, "Password for {user}", Allow / Not now, retry note, app name from the caller pid. While `LockedHint` is true (and until the first value is read) asks are answered Cancel; an open card is withdrawn when the lock engages.
- `dbus_shell.rs` / `shellctl.rs`: property `SystemPromptOpen` with `PropertiesChanged`, driven by the registry.
- `main.rs` starts the agent; stopgap unit deleted and dropped from the target, `[package.metadata.deb]` and `Depends` (`lxpolkit` removed); `package-test.sh` and `t_units.sh` updated for it.

## Left out
- All tests, `t_polkit.sh`, rig and package runs (P36).
- `PIKKO_POLKIT_FIXTURE=1` fixture helper: test-only, no rig to use it. `PIKKO_POLKIT_CALLER_UID` is implemented under the `test-hooks` feature.

## Concerns
- Shell side never compiled (Linux-only): expect possible small type errors on the first Linux build.
- Password label uses the shell user's name, not the polkit identity's (they are equal unless polkit picks another admin).
- `PromptResult::Password` is copied through `GString`/`String` before the `SecretString`; the GTK-side copies are not zeroed (as before for Wi-Fi).
- The Wi-Fi wrapper converts the secret back to `GString` for `nm_agent`.
- Namespace changed from `pikko-secret-prompt` to `pikko-prompt` for all cards; any rig/labwc rule keyed on the old name would need updating (none found in the repo).
- `PromptUi::close` is a no-op: each ask withdraws its own card when dropped, which avoids a late close taking down the next queued request's card.
