### Task 22: Text viewer

Runs on macOS (decoder) and in the Docker rig.

**Files:**
- Create: `desktop/apps-core/src/viewer.rs`, `desktop/app-host/src/apps/viewer.rs`, `desktop/ui/src/apps/viewer/*`.
- Modify: `app-bridge/src/call.rs` (`ViewerInfo`, `ViewerText { offset: u64 }`), `desktop/apps/data/org.pikkoos.Viewer.desktop` (`Exec=pikko-app viewer %U`, `MimeType=text/plain;application/pdf;`, `StartupWMClass=org.pikkoos.Viewer`).
- Test: `desktop/apps-core/tests/viewer.rs`, `desktop/ui/tests/viewer.spec.ts`, `desktop/docker/app-tests/t_viewer.sh`.

**Interfaces:**
- **Consumes:** Tasks 3, 4, 9 (`files::display_name`, which `sanitize_text` shares). `chardetng` 1.0.0 and `encoding_rs` 0.8.44 (apps-core).
- **Produces:**
  - `viewer::decode(bytes: &[u8]) -> Decoded { text: String, encoding: &'static str, lossy: bool, binary: bool }`: a BOM first (UTF-8, UTF-16 LE/BE), then UTF-8 if valid, else `chardetng` guess. A NUL byte in the first 8 KB makes it `binary`.
  - `pub const TEXT_CHUNK: usize = 2 * 1024 * 1024`: the host reads and returns at most one 2 MB window at a time (`ViewerText { offset }`), splitting on a character boundary; a file over 200 MB is refused with "That file is too big to view here."
  - **Boundary (ruling 19):** the file arrives only as a launch argument (a path or `file://` URI from the default-handler launch of any app, or from Files' Open). The Viewer is **not** limited to `Roots`. The host canonicalises once, refuses anything under `/proc`, `/sys` or `/dev`, checks it is a regular file, opens it read-only, and issues a token. The page can never name a path and has no call that takes one. A directory, device, socket or missing file shows a plain message; a permission error shows "I can't open that file."
  - Files refuses a link that leads outside home and drives before it ever launches the Viewer (Task 10), so that rule is untouched.
  - The page: a read-only monospace view (IBM Plex Mono, wrapped), a "Showing the first 2 MB. Show more" bar, find in page (Ctrl+F, in the page's own text), zoom, the name and encoding in the title, "Open with…" is not offered (Files has it). No highlighting.
  - Tamil, emoji and RTL text display correctly; control characters show as U+FFFD (reuse `files::display_name`'s rule via a shared `sanitize_text` function in `apps-core`).
- [ ] **Step 1: Failing tests:**
  - `viewer.rs`: `utf8_passes`; `utf16le_bom_decodes`; `latin1_guess_is_lossy_false_but_marked_guessed` (a `Windows-1252` fixture decodes to the right text and `encoding == "windows-1252"`); `nul_means_binary`; `chunk_never_splits_a_character` (offsets over a Tamil file); `control_chars_replaced`.
  - Playwright `viewer.spec.ts`: `binary shows the plain message`; `show more requests the next chunk`; `markup in a file stays text`; golden `viewer-text`; axe clean.
  - Rig `t_viewer.sh`: `pikko-app viewer /tmp/fixture.txt` shows the text in the AT-SPI dump; `pikko-app viewer /etc/shadow` shows "I can't open that file." (permission) without crashing; a 50 MB file shows the first chunk within 1 s; `pikko-app viewer /dev/zero`, `/proc/self/environ` and a directory are refused; a file under `/tmp` (outside home) opens, because the boundary is "launched by the user", not `Roots`; a 201 MB sparse file shows "That file is too big to view here."; `CallAs` with a made-up token fails.
- [ ] **Step 2:** Run `cargo test … -p pikko-apps-core --test viewer`, `ui-run.sh … viewer`, `rig-run.sh … run.sh t_viewer`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: text viewer with encoding detection and chunked reading`.

