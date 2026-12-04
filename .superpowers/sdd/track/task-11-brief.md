### Task 11: Files drives, USB and network folders (native password prompt)

Runs in the Docker rig (fakes) and, for real drives, at Task 14.

**Files:**
- Create: `desktop/app-host/src/apps/files/{drives.rs,network.rs,passwd.rs}`.
- Modify: `app-bridge/src/call.rs` (`FilesDrives`, `FilesMount { token }`, `FilesEject { token }`, `FilesConnect { address: String }`), `app-bridge/tests/decode.rs` (the one `address` exception), `desktop/app-host/Cargo.toml` (`trybuild` dev-dependency).
- Test: `desktop/app-host/tests/{drives.rs,network.rs}`, `desktop/docker/app-tests/t_files_net.sh`.

**Interfaces:**
- **Consumes:** Task 10; `Roots::with_drives`.
- **Produces:**
  - `trait DriveSource { fn drives(&self) -> Vec<Drive>; fn mount(&self, id: &str) -> Result<PathBuf, String>; fn eject(&self, id: &str) -> Result<(), String>; }`, `Drive { id: String, label: String, mount_point: Option<PathBuf>, removable: bool }`. The production adapter wraps `gio::VolumeMonitor` (udisks2 underneath, through gvfs). Tests use a fake, because there is no udisks2 in Docker. Only mount points under `/media/$USER` and `/run/media/$USER` become `Roots` drives. The list refreshes on the monitor's `mount-added`/`mount-removed`.
  - `network::parse_address(s: &str) -> Result<Url, NetError>`: only `smb`, `sftp`, `davs`; a host is required; no userinfo with a password (`smb://user:pw@host` → refused with "Don't put your password in the address. I'll ask for it safely."); 300 characters at most.
  - `passwd::NativePrompt` implements `trait SecretPrompt { fn ask(&self, message: &str, user: Option<&str>, remember_allowed: bool) -> Option<Secret> }`. The production version is a modal GTK4 window with a `gtk::PasswordEntry` above the web view, connected to `GMountOperation::ask-password`, which replies straight to `MountOperation::set_password`. `Secret` has no `Debug`/`Display`/`Serialize` and zeroes on drop.
  - Remote locations are GVfs URIs. The root check applies to local paths only; a remote mount is allowed because the user asked for it, and its tokens are `TokenTarget::Uri`.
  - The unplug case: `drive_removed` calls `TokenTable::retain` on every window's table to drop that drive's tokens (and clears a clipboard or drag that points into it), and an operation in progress fails with "The drive was removed. Nothing was half-copied." after deleting the `.pikko-part` file.
- [ ] **Step 1: Failing tests:**
  - `drives.rs`: `only_media_mounts_become_roots`; `eject_refused_while_copying` ("Something is still being copied."); `drive_removed_mid_copy_leaves_no_partial` (a fake source drops the mount during `FilesPaste`; the destination has no `*.pikko-part` and no truncated file under its final name).
  - `network.rs`: `parse_accepts_smb_sftp_davs`; `parse_refuses_ftp_file_and_http`; `password_in_address_refused`; `secret_never_serialises` (a compile-fail test with `trybuild`: `Secret` is not `Serialize`).
  - Rig `t_files_net.sh` (`with-bus.sh`): `FilesConnect` to `sftp://127.0.0.1:2/` (nothing listens) gives a plain "I couldn't reach that." and no dialog hang. **Mechanism for the prompt test:** production builds its `GMountOperation` in `make_mount_operation(prompt)`, which connects the real `ask-password` signal. With `PIKKO_TEST_FAKE_MOUNT=1` (`test-hooks` only) `FilesConnect` skips gvfs, builds that same operation, and emits `ask-password` on it by hand (`emit_by_name`), then waits for the operation's `reply` signal. The native window appears: the AT-SPI dump holds a node with role `password text` that is not inside the web view's subtree. The test types a string into that field through `rig_type`; the `reply` is seen with `Handled` and `set_password` was called (a counter in the test hook, never the value), and the test-hook bridge log (which records every envelope and reply) never contains the typed string.
- [ ] **Step 2:** Run `rig-run.sh cargo test -p pikko-app-host --test drives --test network` and `rig-run.sh … run.sh t_files_net`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Files drives, USB eject and network folders with a native password prompt`.

