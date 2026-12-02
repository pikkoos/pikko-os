### Task 29: Installer hard cases

**Files:**
- Create: `os/install/src/guard/{power.rs,inhibit.rs,medium.rs,failure.rs}`, `os/docker/install-tests/t_hard.sh`.

**Interfaces:**
- **Consumes:** Tasks 3 (`STICK_PULL`), 7 (`power_ok`), 25, 26.
- **Produces:** `PowerWatch` (reads `/sys/class/power_supply` through Task 7's `power_facts_from`; at the next `safe_point()` returns `Paused(PlugIn)` when `!power_ok`, that is on a real battery, unplugged, at 50% or less; **a machine with no battery never pauses**, R12), `Inhibit` (logind `Inhibit("sleep:idle:handle-lid-switch", …, "block")` held for the whole run), `MediumWatch` (the live medium's block device; returns `Paused(PutStickBack)`; per `STICK_PULL`, the installer copies `filesystem.squashfs` into tmpfs first when free RAM allows, else relies on "reattach"), `failure_report()` (rolls back with Task 26's function where allowed, then saves the log to the ESP and offers "Save log" to any writable drive; **ruling:** the live USB is read-only, so "saves a log to the USB stick" means the ESP plus a user-picked drive).
- [ ] **Step 1: Failing tests:** `unplugged_below_50_pauses_at_next_safe_point` (dbusmock UPower plus fake sysfs); `no_battery_never_pauses`; `inhibit_blocks_sleep_idle_and_lid` (dbusmock logind records the `what` string); `stick_removed_pauses_and_resume_skips_done_stages` (QEMU `qemu_usb_remove`, then re-boot the ISO and resume from the ESP journal); `failure_before_bootloader_rolls_back_and_saves_log`; `no_completed_stage_runs_twice` (journal-based; replaces the removed `no_resize_runs_twice`).
- [ ] **Step 2:** Run `os/docker/os-run.sh --privileged --both os/docker/install-tests/t_hard.sh`. Expected: FAIL.
- [ ] **Step 3-4:** Implement; rerun. Expected: PASS.
- [ ] **Step 5: Commit** `os: installer hard cases (power, sleep, stick, failure)`.

