### Task 42: Scheduling, modes, metered and `updates.rs` integration

**Files:**
- Create: `os/snapup/src/{schedule.rs,modes.rs}`, `os/snapup/data/{pikko-snapup.timer,pikko-snapup.service,pikko-snapup-restart.timer,pikko-snapup-restart.service}`.
- Modify: `core/pikko-agent/src/updates.rs` (new `snapup_status()` reading `status.json`), `core/pikko-cli` (`pikko updates status` adds a safety line), and the CLI `pikko-snapup tonight [--can]` that SP1's restart toast will call (Cross-plan request 1; this task does not edit SP1's toast).
- Test: `os/snapup/tests/schedule.rs`, `core/pikko-agent/tests/updates_snapup.rs`.

**Interfaces:**
- **Consumes:** existing `apt_state`, `apt_set` and `APT_DROPIN` in `updates.rs`; Task 39-41; SP1 Task 29.
- **Produces:**
  - `pub enum Mode { Automatic, TellMeFirst, Manual }` in `/etc/pikko/snapup.toml` with `window_start_hour = 1`, `window_end_hour = 5`; `pub fn due(now_local: NaiveTime, mode: Mode, win: Window, facts: &RunFacts) -> Decision { Run, Skip(Why) }` where `RunFacts { on_power: bool, metered: bool, idle: bool, apt_busy: bool }` (`on_power` is Task 7's `power::on_power`: no battery counts as power). Big downloads skip on metered connections (NetworkManager `Metered` over D-Bus) unless allowed. "Tonight" restart runs `pikko-snapup-restart.service` only when logind `IdleHint` is true and `on_power`, otherwise tries the next night; **never forced**. `pikko-snapup tonight` (polkit action `org.pikkoos.snapup`, no password for the active session) records the choice; `tonight --can` exits 0 only when updates are on and the mode is not Manual, which is how SP1's toast decides to show "Tonight at 1 AM".
  - `pikko-snapup.timer` carries `ConditionPathExists=/etc/apt/apt.conf.d/52pikko-auto-updates`, so the existing `sudo pikko updates off` also stops snapshot updates and `on` restores them (no second switch).
  - Firmware: `pikko-snapup firmware-apply` refuses on battery with the warning "Plug in the charger and don't turn the computer off."
  - `updates.rs::snapup_status(path) -> Option<UpdateStatus>`; `pikko updates status` prints "Safety: full-system snapshots" or "Safety: Pikko packages only".
- [ ] **Step 1: Failing tests:** `runs_only_inside_window`; `metered_skips_big_download`; `tonight_restart_needs_idle_and_ac_and_never_forces`; `manual_mode_warns_after_14_days_of_security_updates`; `timer_has_condition_on_the_pikko_dropin`; `updates_off_then_on_roundtrip_still_works` (existing `apt_set` tests stay green); `status_line_names_the_safety_kind`; `tonight_can_exits_0_only_when_updates_on_and_not_manual`; `no_battery_counts_as_power_for_tonight_and_firmware`; rig `t_toast_tonight.sh` (the toast shows **Tonight at 1 AM**, **Now**, **Remind me** and choosing Tonight records the schedule) prints a skip reason until SP1 Task 29 implements Cross-plan request 1.
- [ ] **Step 2:** Run `cargo test --manifest-path os/Cargo.toml -p pikko-snapup schedule`, `cargo test --manifest-path core/Cargo.toml -p pikko-agent updates_snapup`, `cargo test … --workspace` (existing tests untouched), and the rig test. Expected: FAIL.
- [ ] **Step 3-4:** Implement; rerun, plus `cargo clippy --manifest-path core/Cargo.toml --workspace --all-targets -- -D warnings`. Expected: PASS.
- [ ] **Step 5: Commit** `os: update scheduling, modes and metered rules on top of the existing auto-update machinery`.

