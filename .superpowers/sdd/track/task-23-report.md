# Task 23 report: keyring prompter

Base: d5c047e. No tests written or run (P36); no compile check possible (Linux-only crates, no glib/gcr on this Mac). Everything below was checked by reading the diff and the glib 0.22 / gio 0.22 sources.

## Built
- `desktop/keyring-prompter` (new crate, Linux only): hand-declared FFI to libgcr-base-3 (`src/ffi.rs`), a `GcrPrompt` implemented in Rust with glib subclass + `ParamSpecOverride` (`src/prompt.rs`), and `register`, `KeyringUi`, `KeyringRequest`, `KeyringHandle`, `KeyringError` (`src/lib.rs`). Route: pure Rust, no C shim.
- Names: `org.gnome.keyring.SystemPrompter` (single) and `PrivatePrompter` (multiple), each on its own session-bus connection (gcr exports at one fixed object path, so two prompters cannot share a connection). Names are requested with DO_NOT_QUEUE; if taken, one log line and a retry every 30 s. Dropping the handle unregisters and releases the names.
- `desktop/shell/src/services/keyring_ui.rs`: the `KeyringUi` over the native card. Channel to a main-loop task (as polkit_ui). One card at a time, texts made plain and capped, warning shown as the card's note, choice label as a check box, `password_new` as two fields with "The two passwords don't match." until equal. While `LockedHint` is true (and until it is first read) every request is answered "no" at once, and open or waiting cards are withdrawn when the lock engages.
- `native/prompt.rs`: `PromptSpec` gained `confirm_password` and `choice_label`; `PromptResult` gained `Answered { password, chosen }` (only for cards with a check box). Wi-Fi and polkit callers updated with the defaults; their behaviour is unchanged.
- `main.rs` starts it; shell Cargo.toml depends on the crate and on `libgcr-base-3-1`; workspace member and Cargo.lock updated.

## Security
- Password reaches libgcr only as a C string owned by the prompt, zeroed on close, on the next request and on finalize; never logged. NUL in a password counts as cancel.
- Cancel, close, abort, failure or no registered UI all answer "no" (NULL password / CANCEL); nothing defaults to yes.
- Nothing shows over the lock (see above). The stock `gcr-prompter` is untouched.

## Left out
- Step 1/2/4 tests: `t_keyring.sh`, `keyring_client.py` and all rig runs (P36).
- GCancellable passed to the async vfuncs is not watched; cancellation comes through gcr's `prompt_close`, which gcr calls when a request ends.
- `password-strength` is always 0 (Pikko does not rate passwords).

## Concerns
- Never compiled. Most likely trouble spots: the `Interface<..> @requires glib::Object` wrapper and `IsImplementable` impl in prompt.rs, and the exact `GcrPromptInterface` field order in ffi.rs (taken from gcr 3.41 headers from memory: password_async, password_finish, confirm_async, confirm_finish, close). Worth a compile and one real keyring unlock on the first Linux build.
- Two-connection design rests on gcr registering at a fixed path; if one connection serves both names in practice, the second connection is harmless.
- Brief deviation: `KeyringRequest` has one extra field, `choice_chosen: Arc<AtomicBool>`, because the specified `password()` return value cannot carry the check box state gcr reads back as `choice-chosen`.
- Cards queue across the two prompters (the card is one window), so a private-prompter request waits behind a system one.
