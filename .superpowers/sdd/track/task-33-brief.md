### Task 33: Screen-share picker and the sharing dot

Runs in the rig (a probe calls the chooser like xdpw does) and on macOS (pure parse).

**Files:** Create `desktop/shell/src/bin/pikko-share-picker.rs` (native GTK4 + gtk4-layer-shell, no WebKit), `desktop/session/data/xdpw/Pikko` (installed at `/etc/xdg/xdg-desktop-portal-wlr/Pikko`), `desktop/shell-core/src/sharing.rs`; Modify SP1 portal config if needed, the menu-bar dot source; Test `desktop/shell-core/tests/sharing.rs`, `desktop/docker/settings-tests/t_picker.sh`.

**Interfaces:**
- **Consumes:** SP1 T6 portal drop-in (`xdg-desktop-portal-wlr` runs on the trusted socket); SP2 R12 and T20 (`pw-dump` polling for shared `Video/Source` nodes, the dot) **only for the dot wiring**: `sharing::is_shared` and the picker themselves need nothing from SP2, and if SP2 T20 has not merged this task builds `is_shared` as the single implementation and SP2 T20 is told to use it (Cross-plan request 6).
- **Produces:**
  - xdpw config `[screencast] chooser_type=dmenu` and `chooser_cmd=/usr/libexec/pikko/pikko-share-picker`. **Step 1 of the task reads `man xdg-desktop-portal-wlr` (5) and the packaged 0.8.1 source behaviour in the rig and records the real stdin and stdout format** (lines like `Monitor: <name>`); the picker follows that, and the test pins it.
  - `pikko-share-picker`: reads the list on stdin, shows a native card "An app wants to see your screen" with one button per monitor and **Cancel** (monitors only; labwc has no window capture, ruling 6), prints the chosen line on stdout and exits; no choice prints nothing and exits 1. Exits itself after 60 s. At rest it does not exist.
  - `sharing::is_shared(pw_dump: &str) -> bool` (a `Video/Source` node that is not Pikko's own; shared with SP2's helper as the single implementation if SP2 T20 already added one, in which case this task only adds the recording and picker uses); the dot reason `Shared`.
- [ ] **Step 1: Failing tests:** `sharing.rs`: `video_source_node_means_shared`; `pikko_own_nodes_are_ignored`; `no_nodes_is_not_shared`. `t_picker.sh`: the probe feeds two `Monitor:` lines; the card lists both (AT-SPI); choosing the second prints exactly that line; Cancel exits 1 with empty stdout; the picker process lists no WebKit library (`ldd`); the card is on the trusted socket and an app-socket client cannot create one (needs SP2 T9's ordinary-client harness; until it exists this one assertion is skipped with a printed note).
- [ ] **Step 2:** Run `cargo test … -p pikko-shell-core --test sharing` and `rig-run.sh … run.sh t_picker`. Expected: FAIL.
- [ ] **Step 3: Implement.** Real portal sharing and the dot are VM checks (Task 34).
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Pikko-styled screen-share picker`.

