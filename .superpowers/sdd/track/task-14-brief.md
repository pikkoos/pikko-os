### Task 14: Displays page

Runs in the rig (headless outputs) and the UI image.

**Files:** Create `desktop/apps/settings/src/backend/displays.rs`, `desktop/shell/src/services/night_light.rs`, `desktop/ui/src/apps/settings/pages/Displays.tsx`; Modify `desktop/shell/src/dbus_shell.rs` (`Heads() -> s`, `ReapplyDisplays()`), `desktop/apps/settings/src/ports.rs` (`ShellPort::heads`, `reapply_displays`), `desktop/shell-core/src/test_state.rs` (`night_light: {on, kelvin}`), `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/displays.rs`, `desktop/ui/tests/settings-displays.spec.ts`, `desktop/docker/settings-tests/t_displays.sh`.

**Interfaces:**
- **Consumes:** SP1 T25 (`Head`, `Profiles`, `Plan`, `suggest_scale` in GTK-free `pikko-shell-core::outputs`, `~/.config/pikko/displays.json`, `DisplaysMakeMain` logic), T18 gamma, Task 2 `night_light_on`, Task 9 `ShellPort`.
- **Produces:**
  - Settings never talks to Wayland. `Profiles`, `Head` and `plan()` live in `pikko-shell-core`, which `pikko-settings` links directly (gap 9; no GTK or layer-shell involved). It reads heads from `ShellPort::heads()` (`Shell1.Heads()`, JSON of SP1's `Head`, the only way to learn what is plugged in), edits the matching `Profiles` entry and writes `displays.json` itself (write to a temp file, then rename; the shell is the only other reader), then calls `ShellPort::reapply_displays()` (`Shell1.ReapplyDisplays()`). The shell re-reads the file, validates with `plan()` (a bad file is ignored and logged) and applies through `zwlr_output_manager_v1` test-then-apply. Shell1 trust is as in Global Constraints: same-user, no free-form arguments, `ReapplyDisplays` takes none.
  - Calls: `DisplaysList`, `DisplaysSetLayout { head: String, x: i32, y: i32 }` (drag result; positions snap so screens touch and never overlap), `DisplaysMakeMain { head }`, `DisplaysSetMode { head, mode_id }`, `DisplaysSetScale { head, scale: f64 }` (0.5–3.0 in quarters), `DisplaysNightSchedule` is `PrefsSet` of Task 1's keys. Event `Displays { heads, main }`.
  - `night_light::Driver` runs a one-minute timer in the shell: `night_light_on(…)` from the prefs and sun times (zone from `/etc/timezone`, coordinates from tzdata's `zone1970.tab`) → toggles the gamma ramp of SP1 T18. It stores nothing but `org.pikkoos.shell night-light` when mode is `manual`.
- [ ] **Step 1: Failing tests:**
  - `displays.rs`: `profiles_write_is_atomic_and_read_back_by_shell_core`; `layout_snaps_and_never_overlaps`; `make_main_sets_flag_on_one_head_only`; `scale_must_be_quarter_steps_in_range`; `single_monitor_hides_arrangement_and_main_rows`.
  - Playwright: drag a monitor tile right → `displays_set_layout` with snapped coordinates; keyboard arrows move a selected tile by 10 px steps; golden `settings-displays` (two monitors) and `settings-displays-one`; axe clean.
  - `t_displays.sh`: with `rig_output_add`, the page's list has two heads; `DisplaysSetScale 1.5` on HEADLESS-2 changes `wlr-randr` scale; `DisplaysMakeMain HEADLESS-2` moves the dock (SP1 `State().surfaces`); `night-light-schedule custom` with a window containing "now" makes `State().night_light` `{on: true, kelvin: 4500}` within 70 s (`PIKKO_NIGHT_TICK_S=2` under test-hooks) and a window not containing it makes it `{on: false}`. The headless output has no usable gamma ramp, so the rig asserts the shell's recorded night-light state, which is set at the same call that programs the gamma ramp (SP1 T18's code path); the screen visibly warming is the founder run's check (Task 21).
- [ ] **Step 2:** Run `rig-run.sh cargo test … -p pikko-settings --test displays`, `ui-run.sh … settings-displays`, `rig-run.sh … run.sh t_displays`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Displays page and the night light schedule`.

