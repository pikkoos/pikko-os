### Task 22: Native prompt card and the polkit agent in the shell

Covers 9.2.15 (polkit) and removes SP1's `lxpolkit` stopgap. **Runs in:** Docker rig. **Needs:** Tasks 4B, 5, 12; SP1 Tasks 17, 23.

**Files:**
- Create: `desktop/shell/src/native/prompt.rs` (replaces the body of SP1 Task 17's `secret_prompt.rs`, which keeps its `ask(title, network_name)` signature as a thin wrapper), `desktop/shell/src/services/polkit_ui.rs`, `desktop/shell-core/src/{prompts.rs,callername.rs}`, `desktop/docker/session-tests/t_polkit.sh`.
- Modify: `desktop/shell/src/dbus_shell.rs` (property `SystemPromptOpen`), `desktop/shell/src/main.rs` (start the agent on the system bus), `desktop/session/data/units/pikko-session.target` (drop the stopgap), delete `desktop/session/data/units/pikko-polkit-stopgap.service`, `[package.metadata.deb]` (remove `lxpolkit`), `desktop/docker/package-test.sh`.
- Test: `desktop/shell-core/tests/{prompts.rs,callername.rs}`.

**Interfaces:**
- **Consumes:** `pikko_polkit::{serve, AgentOptions, PromptUi, PromptRequest, PromptAnswer, HelperRunner, RealHelper}` (Task 5); `pikko_login::session::{own_session, locked_hint_stream}` (Task 4B: the shell passes `AgentOptions { session_id: own_session().id, allowed_caller_uid: 0 }`); SP1's `AppEntry`, `native::secret_prompt`; `LockedHint` watcher (Task 12).
- **Produces:**
  - `native::prompt::PromptSpec { kind: PromptKind, title: String, body: String, app_name: Option<String>, note: Option<String>, confirm_label: String, cancel_label: String, want_password: bool, password_label: String }`, `pub enum PromptKind { WifiPassword, SystemChange, KeyringUnlock, KeyringConfirm }`, `pub enum PromptResult { Password(secrecy::SecretString), Confirmed, Cancelled }`, `pub async fn show(spec: PromptSpec) -> PromptResult`. One native GTK card (420 px glass, tokens, 2 px sky focus ring) on an overlay layer surface, namespace `pikko-prompt`, keyboard Exclusive, Esc cancels, entry cleared after reading, accessible names on every control. The shell always draws it on the focused output.
  - `prompts::PromptRegistry`: `fn open(&mut self, kind: PromptKind) -> u64`, `fn close(&mut self, id: u64)`, `fn any_open(&self) -> bool`; `org.pikkoos.Shell1` gains property `SystemPromptOpen: b` with `PropertiesChanged` (SP2's computer control consumes it).
  - `callername::caller_name(cgroup: &str, exe: &str, apps: &[AppEntry]) -> Option<String>`: `app-<id>-<n>.scope`, `app-gnome-<id>-<pid>.scope` and `app-flatpak-<id>-<n>.scope` map through `apps`; otherwise the executable's file name; `None` shows "An app".
  - `polkit_ui` implements `PromptUi`: title "An app wants to make a system change", body = polkit's message, `app_name` from the caller pid's cgroup and exe, password label "Password for {user}", retry note under the field, buttons **Allow** and **Not now**. While `LockedHint` is true the agent answers `Cancel` at once (no prompt can show above the lock).
  - Test-hooks only: `PIKKO_POLKIT_FIXTURE=1` selects the fixture helper (passphrase file) instead of `RealHelper`, and `PIKKO_POLKIT_CALLER_UID=<uid>` replaces the allowed caller uid `0` (the rig's mock Authority is not root).
- [ ] **Step 1: Failing tests:**
  - `prompts.rs`: `registry_tracks_open_and_close`; `two_open_then_one_closed_is_still_open`.
  - `callername.rs`: `systemd_app_scope`, `gnome_scope`, `flatpak_scope`, `exe_fallback`, `unknown_is_none`, `control_chars_stripped_and_capped_at_64`.
  - Rig `t_polkit.sh` (mock Authority, `polkit_begin.py`, fixture helper):
    - `agent_registers_with_the_own_session_id` (the mock Authority recorded `session-id` equal to `XDG_SESSION_ID`);
    - `prompt_shows_message_app_name_and_native_field` (AT-SPI `password text` named "Password for …"; the DOM dump has no `password` input);
    - `right_passphrase_completes_begin_authentication`; `not_now_returns_cancelled`; `esc_cancels`;
    - `wrong_password_shows_note_and_clears_field`;
    - `system_prompt_open_follows_the_card` (property true then false);
    - `polkit_request_while_locked_is_cancelled_at_once`;
    - `shell_exit_with_prompt_open_cancels_request` (the agent's bus name vanishes and the pending call fails; a restarted shell re-registers within 3 s);
    - `second_request_queues_behind_first`; `no_lxpolkit_started`;
    - `wifi_prompt_still_works_after_the_refactor` (SP1's `t_wifi.sh` passes unchanged).
  - `package-test.sh`: `lxpolkit` is not in Depends; `pikko-polkit-stopgap.service` is not shipped.
- [ ] **Step 2:** Run `cargo test … -p pikko-shell-core` and `rig-run.sh … run.sh t_polkit t_wifi`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Rerun, plus the full `run.sh` and the package test. Expected: PASS, and `DESKTOP PACKAGE TEST OK`.
- [ ] **Step 5: Commit** `desktop: native prompt card and Pikko's polkit agent, replacing lxpolkit`.

