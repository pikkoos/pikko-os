### Task 23: Keyring prompter (replaces `gcr-prompter` while Pikko runs)

Covers 9.2.15 (keyring unlock). Evidence: `gnome-keyring` 50.0-1 depends on `gcr` 3.41.2-6, which ships `/usr/libexec/gcr-prompter` and the D-Bus services `org.gnome.keyring.SystemPrompter` and `org.gnome.keyring.PrivatePrompter`; `gcr4` ships no prompter. gnome-keyring asks that prompter over D-Bus; the password returns through gcr's own secret exchange, which `GcrSystemPrompter` in `libgcr-base-3-1` implements. We therefore implement only the `GcrPrompt` interface and let libgcr speak the protocol. No Rust crate binds gcr 3 (crates.io search, 29 Nov 2026), so this is hand-written FFI. **Runs in:** Docker rig (session bus, `gir1.2-gcr-3` Python client). **Needs:** Task 22.

**Files:**
- Create: `desktop/keyring-prompter/{Cargo.toml,src/lib.rs,src/ffi.rs,src/prompt.rs}` (optional `build.rs` + `src/shim.c` only if the fallback in Step 3 is needed); `desktop/docker/rig/keyring_client.py`; `desktop/shell/src/services/keyring_ui.rs`; `desktop/docker/session-tests/t_keyring.sh`.
- Modify: `desktop/shell/src/main.rs`, `[package.metadata.deb]` (Depends `libgcr-base-3-1`); the rig packages `libgcr-base-3-dev` and `gir1.2-gcr-3` came with Task 0.

**Interfaces:**
- **Consumes:** `native::prompt::{show, PromptSpec, PromptKind, PromptResult}` and `PromptRegistry` (Task 22); the lock watcher.
- **Produces:**
  - `pub struct KeyringRequest { pub title: String, pub message: String, pub description: String, pub warning: String, pub choice_label: String, pub password_new: bool, pub continue_label: String, pub cancel_label: String }`.
  - `#[async_trait] pub trait KeyringUi: Send + Sync { async fn password(&self, r: &KeyringRequest) -> Option<secrecy::SecretString>; async fn confirm(&self, r: &KeyringRequest) -> bool; fn close(&self); }`.
  - `pub fn register(ui: Arc<dyn KeyringUi>) -> Result<KeyringHandle, KeyringError>`: owns `org.gnome.keyring.SystemPrompter` (single-prompt mode) and `org.gnome.keyring.PrivatePrompter` (multiple) on the session bus. If a name is taken (the stock prompter was activated first), it logs once and retries every 30 s. `KeyringHandle::drop` unregisters.
  - `keyring_ui` maps to `PromptSpec { kind: KeyringUnlock | KeyringConfirm, … }`: the title and message are gcr's text shown as plain text; `password_new` shows two native fields and "The two passwords don't match." until equal; choice labels are shown as a native check box; while `LockedHint` is true every request is dismissed at once.
  - The stock `gcr-prompter` stays installed and is never started while Pikko owns the names, so going back to GNOME works unchanged.
- [ ] **Step 1: Failing rig tests** (`t_keyring.sh`, `keyring_client.py` using `Gcr.SystemPrompt.open` against the session bus):
  - `prompter_names_are_owned_by_the_shell` (both names, `gcr-prompter` not running);
  - `password_prompt_shows_native_card_with_title_message_and_description`;
  - `typed_password_reaches_the_client_through_the_secret_exchange` (the client prints it; a fresh random value is absent from the shell log, state and DOM);
  - `cancel_returns_no_password_to_the_client`;
  - `confirm_prompt_uses_continue_and_cancel_labels`;
  - `new_password_requires_matching_entries`;
  - `locked_session_dismisses_at_once`;
  - `second_system_prompt_waits_for_the_first`;
  - `shell_exit_cancels_the_open_prompt`;
  - `name_taken_by_stock_prompter_is_logged_and_retried` (start `/usr/libexec/gcr-prompter` first);
  - `system_prompt_open_follows_the_card`.
- [ ] **Step 2:** Run `desktop/docker/rig-run.sh desktop/docker/session-tests/run.sh t_keyring`. Expected: FAIL.
- [ ] **Step 3: Implement, spike first.** Implement `GcrPrompt` with `glib::subclass` over hand-declared `extern "C"` items from `libgcr-base-3` (`gcr_system_prompter_new`, `gcr_system_prompter_register`, `gcr_system_prompter_unregister`, the `GcrPrompt` interface). If the interface cannot be implemented from Rust within the spike, write the same few functions in a small C file built by `build.rs` with the `cc` crate behind the same Rust API (`KeyringUi`, `register`). Either way the tests above are the contract. Record which route in the commit body.
- [ ] **Step 4:** Rerun with the full `run.sh`. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: keyring prompt in Pikko's own card, replacing gcr-prompter in the session`.

