# Task 29 report: installer hard cases

Base: d14f975. Branch sp6-track. Status: DONE_WITH_CONCERNS.

## Built
- `os/install/src/guard/` (new): `Guard` trait and `first_pause`; `PowerWatch` (R12 via `power_facts_from` and `power_ok`; no battery never pauses); `Inhibit` (logind lock `sleep:idle:handle-lid-switch`, mode block, taken by a fixed `systemd-inhibit ... sleep infinity`, released on drop); `MediumWatch` plus `stick_policy`, `copy_squashfs_to_ram`, `medium_node`, `disk_of`, `mem_available_mb`; `failure_report`, `save_log_to`, `writable_drives`.
- `stages.rs`: `Engine::with_guards`; guards are asked between stages and at each `Ctx::report` of a stage whose `safe_point()` is true; a `Failed` stage result with a guard now pausing (stick gone, unplugged) becomes `Paused`; `stage_started` made `pub(crate)`.
- Harnesses: `install-guard-harness` (new, fault-injection), `install-disk-harness failure` command.
- `os/docker/qemu.sh`: additive `--stick-disk` (virtio disk behind a PCIe root port, removable with `qemu_usb_remove stick0`).
- Tests: `os/install/tests/guard.rs` (14), `os/docker/install-tests/t_hard.sh` (build + run phases).

## RED / GREEN
- RED: `task-29-red.txt` (tests/guard.rs against base, `unresolved import pikko_install::guard`). Honest note: the implementation was drafted before the RED run, which was taken from the base tree. t_hard.sh had no separate RED run; its first full run (`task-29-run1.txt`) failed on two script bugs (relative `$0` after `cd`, serial pattern with `$` vs CR) and was fixed; run 2 (`task-29-run2.txt`) green but for a stray unbound-variable line in the dbusmock trap; run 3 (`task-29-green.txt`) clean: 33 `ok`, HARD TESTS OK.
- Native: `cargo test -p pikko-install` all green (guard 14, stages 15, others unchanged); clippy clean on pikko-install.

## Commands
`OS_RIG_SUFFIX=-sp6 /Users/arunachalamk/code/pikko-remote-tests/tools/local-slot.sh "sp6 task 29: ..." -- os/docker/os-run.sh --privileged --both os/docker/install-tests/t_hard.sh` (about 2 minutes). Native: `CARGO_TARGET_DIR=<scratch>/target-sp6 cargo test -p pikko-install --test guard`.

## Test mapping
- unplugged_below_50_pauses_at_next_safe_point, no_battery_never_pauses, no_completed_stage_runs_twice: tests/guard.rs (fake power_supply tree, stub stages, a fresh engine per resume from the saved journal), re-run inside t_hard.sh.
- inhibit_blocks_sleep_idle_and_lid: python-dbusmock logind on a private bus records `what=sleep:idle:handle-lid-switch`, mode `block`; lock process alive while held, gone on drop.
- stick_removed_pauses_and_resume_skips_done_stages: QEMU, QMP `device_del` mid-CreatePartitions; guest prints Paused(PutStickBack) (after unit 2 of 12); second boot resumes from the journal: runs.log is `Checks 0, SavePtable 0, CreatePartitions 0, CreatePartitions 2, Format 0`.
- failure_before_bootloader_rolls_back_and_saves_log: loop disk, real sfdisk, copy stage fails, `failure_report` rolls back (table equals saved, C: and recovery sha256 identical, Windows ESP files identical, no ntfs program started), log written next to the journal, words plain (no GPT/ESP/LUKS/subvolume/initramfs/grub/fsck), offers "Save log".

## Concerns
1. The "stick" test does not boot the Task 17 ISO. The rig kernel has no usb-storage (nor virtio_blk in modules, but virtio-blk is built in), so the stick is a virtio disk on a PCIe root port, hot-unplugged by QMP `device_del`, and the guest is the rig's tiny initramfs; the journal disk is ext4, not a vfat ESP. The pause and resume logic is the real engine; the casper boot path is not exercised. Real-ISO run is for Task 17's image / the founder VM run.
2. The brief says "dbusmock UPower plus fake sysfs". `PowerWatch` reads sysfs only (as the brief's Produces says), so only the fake sysfs is used; no UPower mock.
3. Brief says the installer copies squashfs into tmpfs first when RAM allows. Provided as `stick_policy` and `copy_squashfs_to_ram` (unit-tested), but not yet wired into the `CopySystem` constructor: that is the Calamares shim / Task 30-31 call site. Spike A says only `toram` survives a pull; `reattach` does not rescue a session, so pause and Resume is the real recovery and a `toram` session never pauses for the stick.
4. Pause conversion: a stage `Failed` while a guard wants a pause is reported as `Paused` (a failed read from a pulled stick). A real failure on a low battery shows as a pause first and fails again on resume.
5. `failure_report` only rolls back when CreatePartitions was started (else `NothingToUndo`); Bootloader-started and Advanced refuse through Task 26's `rollback`. Saving to another drive is `save_log_to` plus `writable_drives`; the picker UI is Task 30.

## Files
os/install/src/guard/{mod,power,inhibit,medium,failure}.rs, os/install/src/stages.rs, os/install/src/lib.rs, os/install/Cargo.toml, os/install/src/bin/install-guard-harness.rs, os/install/src/bin/install-disk-harness.rs, os/install/tests/guard.rs, os/docker/install-tests/t_hard.sh, os/docker/qemu.sh. Evidence: .superpowers/sdd/track/task-29-{red,run1,run2,green}.txt.

## Cleanup
Scratch target dir and sp6 Docker volumes (pikko-os-target-build-sp6, pikko-os-target-run-sp6) and two dangling rig images removed; 21 GB free.
