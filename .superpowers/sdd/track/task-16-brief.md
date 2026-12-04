### Task 16: Power & battery page

Runs in the rig (UPower, logind, power-profiles-daemon dbusmock) and the UI image.

**Files:** Create `desktop/apps/settings/src/backend/power.rs`, `desktop/shell/src/services/lid.rs`, `desktop/ui/src/apps/settings/pages/Power.tsx`; Modify `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/power.rs`, `desktop/ui/tests/settings-power.spec.ts`, `desktop/docker/settings-tests/t_power.sh`.

**Interfaces:**
- **Consumes:** SP1 T26 (lid and external-head rules), T29 (logind); Task 1 keys (`ScreenOffBattery`, `ScreenOffPower`, `LockAfterOff` are **SP3's** `org.pikkoos.shell idle-*` keys in seconds, ruling 15; `SleepAcMinutes`, `SleepBatteryMinutes`, `LidCloseAction`, `BatterySaverAuto` are SP4's).
- **Produces:**
  - Calls: `PowerInfo` → `{ battery: Option<Battery { percent, state, health_percent: Option<u8> }>, profile: Profile, profiles: Vec<Profile>, windows_entry: bool }`; `PowerSetProfile { profile }` (PPD `org.freedesktop.UPower.PowerProfiles.ActiveProfile`, only values it lists); `PowerRestartIntoWindows` (see ruling 16; asks first in the page; calls logind `SetRebootToBootLoaderEntry("auto-windows")` then `Reboot(true)`). The page's timer rows are `PrefsSet`: "Turn the screen off after" (separately on battery and on power; choices 1, 2, 5, 10, 15, 30 minutes, Never; written as seconds to `ScreenOffBattery`/`ScreenOffPower`), "Lock after the screen is off" (`LockAfterOff`: Right away, 1, 5, 15 minutes, Never), "Sleep after" (`SleepBatteryMinutes`/`SleepAcMinutes`), the lid action and `battery-saver-auto`. A page value that is not one of the choices (set from outside) shows as "Custom: N minutes" and is left alone until the user picks. Battery health = `EnergyFull / EnergyFullDesign` from UPower.
  - `lid::Policy { fn inhibit(lid_action: LidAction, on_ac: bool, external_head: bool) -> bool }`: holds a logind `Inhibit("handle-lid-switch", "Pikko", "Lid action is set to do nothing", "block")` fd while true (action `nothing`, or SP1's external monitor + power rule). `battery_saver_auto` switches PPD to `power-saver` at ≤ 20% on battery and back when plugged in.
- [ ] **Step 1: Failing tests:**
  - `power.rs`: `screen_off_choice_is_written_in_seconds_to_the_sp3_key` (5 minutes on battery → `ScreenOffBattery` 300); `out_of_list_value_shows_as_custom_and_is_kept`; `battery_health_is_full_over_design`; `profile_refused_if_not_listed`; `windows_row_only_when_boot_entry_listed`; `lid_policy_table` (nothing → inhibit; sleep + AC + external → inhibit; sleep + battery → no); `battery_saver_at_20_percent_and_restored_on_ac`.
  - Playwright: `desktop_without_battery_hides_battery_rows` (no battery object: no percent, no health, no battery-saver row; the page still shows sleep and screen-off timers); `restart_into_windows_asks_first`; golden `settings-power`; axe clean.
  - `t_power.sh`: `lid-close-action nothing` → logind mock records an `Inhibit` with `handle-lid-switch`; back to `sleep` releases it; PPD mock `ActiveProfile` changes on `PowerSetProfile`; `PrefsSet ScreenOffBattery 120` shows `gsettings get org.pikkoos.shell idle-screen-off-battery` = `uint32 120` once the schema exists (until SP3 T12 lands the write is refused in plain words and the test runs the refusal branch). **Effect test** (needs SP3 T12): with SP3's `PIKKO_IDLE_TEST` hook unset, the page sets `idle-screen-off-power 3` and `idle-lock-after-off 2`, and SP3's `State().idle` goes `screen_off` and then the lock request is recorded, proving the keys are the ones the idle engine reads.
- [ ] **Step 2:** Run `rig-run.sh cargo test … -p pikko-settings --test power`, `ui-run.sh … settings-power`, `rig-run.sh … run.sh t_power`. Expected: FAIL.
- [ ] **Step 3: Implement.** Screen-off and lock timers are enforced by SP3's idle engine, which reads the same keys (ruling 15); sleep timers are Task 16A.
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Power page with lid policy and power profiles`.

