### Task 24: App menus over `org.pikkoos.AppMenu`

Runs on macOS (logic and peer-to-peer D-Bus) and in the Docker rig. Modifies the SP1 menu bar after SP1 Task 12.

**Files:**
- Create: `desktop/appmenu/{Cargo.toml,src/lib.rs,src/client.rs,src/server.rs}` (crate `pikko-appmenu`, zbus only), `desktop/apps-core/src/appmenu.rs`, `desktop/apps/data/menus/*.json` (one model per app).
- Modify: `desktop/shell/src/surfaces/menubar.rs`, `desktop/ui/src/surfaces/menubar/*`, `desktop/bridge/src/{call.rs,event.rs}` (`ShellAppMenuActivate { item: String }`, event `AppMenu { app_id: String, groups: Vec<MenuGroup> }`), `desktop/app-host/src/app.rs`, `desktop/terminal/src/app.rs`.
- Test: `desktop/apps-core/tests/appmenu.rs`, `desktop/appmenu/tests/{p2p.rs,exe_check.rs}`, `desktop/ui/tests/menubar-apps.spec.ts`, `desktop/docker/app-tests/t_appmenu.sh`.

**Interfaces:**
- **Consumes:** SP1 Tasks 7 and 8 (bridge, menu bar surface), Task 12 (menu bar), Tasks 5, 6, 12, 17 here.
- **Produces:**
  - Model (`pikko_apps_core::appmenu`): `MenuGroup { label: String, items: Vec<MenuItem> }`, `MenuItem { id: String, label: String, shortcut: Option<String>, enabled: bool, checked: Option<bool>, separator: bool }`. `pub fn validate(groups: &[MenuGroup]) -> Result<(), MenuError>`: at most 8 groups and 40 items each, ids at most 64 characters of `[a-z0-9_.-]`, labels at most 60 characters with no control characters, total JSON at most 32 KB.
  - D-Bus (ruling 15): the shell owns `org.pikkoos.AppMenu1` at `/org/pikkoos/AppMenu1` with `Publish(app_id: s, groups_json: s)`, `Withdraw(app_id: s)`. Apps export `org.pikkoos.AppMenuClient1` at `/org/pikkoos/AppMenuClient1` with `Activate(item_id: s)`.
  - `server::AppMenuServer<C: CallerCheck>`; `trait CallerCheck { fn allow(&self, sender: &str) -> bool }`, implemented by `ExeCheck { allowed: Vec<PathBuf> }`: `GetConnectionCredentials` gives the pid, and the resolved `/proc/<pid>/exe` must equal an allowed path. `ExeCheck::production()` is exactly `/usr/bin/pikko-app` and `/usr/bin/pikko-terminal`. In a `test-hooks` shell `ExeCheck::for_rig()` adds `$PIKKO_TEST_APPS_DIR/pikko-app` and `$PIKKO_TEST_APPS_DIR/pikko-terminal` to that list, so the rig runs the same comparison on the same code path with a longer list, and the rogue client (`/usr/bin/python3`) is refused by the real check (ruling 21). The server refuses a `Publish` whose `app_id` is not one of the five fixed ids, holds one menu per app, drops it on `Withdraw` or when the sender leaves the bus, and calls `Activate` only on the stored sender.
  - `client::AppMenuClient::publish(&self, groups: &[MenuGroup])`, `on_activate(cb)`, withdrawing on drop.
  - Menu bar: shows the front app's groups next to its name when the front toplevel's `app_id` matches a published menu; keyboard: Super+M enters the menu bar (SP1), arrows move through groups and items, Enter activates, Esc returns focus to the app window. Item activation is `ShellAppMenuActivate { item }`, an SP1 `Call` in the existing `Shell` namespace, which `Surface::MenuBar` already allows. It lives in SP1's `pikko-bridge`, not in `pikko-app-bridge`; Cross-plan request 1 asks SP1 Task 12 to add it and the `AppMenu` event, and if it has not, this task adds them as a small additive edit after SP1 Task 12 merges.
  - Menu models: **Calculator** (View: Standard, Scientific, Convert; Edit: Copy result, Clear history), **Notes** (File: New note, Delete note; Edit: Undo, Cut, Copy, Paste; Note: Pin, Summarise), **Files** (File: New window, New folder, Close window; Edit: Cut, Copy, Paste, Rename, Move to Bin, Select all; View: Grid, List, Show hidden files, Preview; Go: Home, Recent, Bin, Up), **Viewer** (File: Close; View: Zoom in, Zoom out, Fit width), **Terminal** (File: New tab, New window, Close; Edit: Copy, Paste, Find; View: Split right, Split down, Zoom; Terminal: Copy last output, Broadcast typing). Every menu item maps to an action the app already has, and shortcuts shown match the keys.
- [ ] **Step 1: Failing tests:**
  - `appmenu.rs`: `valid_menu_passes`; `rejects_long_id_control_char_and_oversize`; `rejects_nine_groups`.
  - `exe_check.rs`: `production_list_is_exactly_two_paths`; `exe_check_compares_the_resolved_exe` (a symlink to an allowed binary passes, a copy elsewhere fails); `for_rig_adds_only_the_two_test_paths`.
  - `p2p.rs` (zbus peer-to-peer, no bus daemon): `publish_then_activate_reaches_only_the_publisher`; `publish_with_unknown_app_id_refused`; `caller_check_false_refuses`; `sender_leaving_drops_menu`; `activate_unknown_item_is_ignored_by_the_client`.
  - Playwright `menubar-apps.spec.ts`: `app menu appears for front app`; `arrow keys and Enter send shell_app_menu_activate`; `labels with markup render as text`; golden `menubar-files`; axe clean.
  - Rig `t_appmenu.sh`: start the shell with a Files window focused: the AT-SPI dump of the menu bar has "File", "Edit", "View", "Go"; activating **New folder** from the menu bar creates a folder (via the Files test hook); focusing a Firefox-like `testapp.py` (no menu) hides the groups; killing Files drops its menu within 1 s; a rogue `python3 dbus` client calling `Publish` is refused. The shell and the apps run from `target/` with `PIKKO_TEST_APPS_DIR` set (ruling 21).
- [ ] **Step 2:** Run `cargo test … -p pikko-apps-core -p pikko-appmenu`, `ui-run.sh … menubar-apps`, `rig-run.sh … run.sh t_appmenu`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun, plus SP1's `t_menubar.sh` and `menubar.spec.ts`. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: built-in apps publish their menus to the menu bar`.

