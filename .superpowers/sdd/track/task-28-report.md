# Task 28 report: bootloader stage and pikko-bootctl

Base: 01f014d (sp6-track). Status: DONE_WITH_CONCERNS (see Concerns).

## Built
- `os/install/src/boot/{mod,efi,grub}.rs`: stage `Bootloader` (3 resumable units: grub-install files, menu + ESP stub + grubenv, firmware entry), `register_on`, `verify_boot`, `EspGuard`.
  - Unit 1 runs `grub-install --target=x86_64-efi --efi-directory=<t>/boot/efi --boot-directory=<t>/boot --bootloader-id=pikko --uefi-secure-boot --no-nvram --no-floppy` from the live system against the mounted target (no chroot, never `--removable`, never touches NVRAM). `EspGuard` snapshots everything on the ESP outside `/EFI/pikko*` first; a pre-existing file that changed is put back if it is under `/EFI/BOOT` (<=16 MB), otherwise the stage fails (Windows' files).
  - Unit 2 writes `/boot/grub/grub.cfg` (Spike C GRUBENV try-once logic, `next_entry` handling for grub-reboot, entries Pikko OS / Windows (`chainloader /EFI/Microsoft/Boot/bootmgfw.efi`, found on the ESP, ESP by UUID, no os-prober) / Pikko recovery (`systemd.unit=pikko-recovery.target`) / "previous version" fallback shown only when `prev_good_root` is set), the 2-line ESP stub, and `good_root=@` in grubenv if absent.
  - Unit 3: `efibootmgr --create` once (idempotent on resume), `--bootorder` only to put ours first with every old number kept, then `check_only_additions` (every old entry identical, old order kept) and, in Beside mode, Windows loader + Windows NVRAM entry still present. No `-B`, `-b`, `--delete`, `--active`, `--bootnext` anywhere in the stage.
- `os/bootctl` (`pikko-bootctl`): `restart-into-windows [--no-reboot]` (efibootmgr --bootnext <Windows entry>, verified by re-reading; `grub-reboot windows` fallback; then `systemctl reboot`), `status [--json]`. Exact argv forms only, anything else exits 2 and starts nothing. Needs root for restart (pkexec), status only reads.
- `os/packaging/pikko-os/org.pikkoos.bootctl.policy` (exec.path /usr/bin/pikko-bootctl, auth_admin_keep for the active session), and two lines appended to `os/packaging/pikko-system/install.list` (binary + policy).
- `os/install/src/bin/install-boot-harness.rs` (fault-injection feature): files / menu / firmware / run / verify-boot.
- `os/docker/install-tests/t_boot.sh` (build + run phases, `--both`).
- Small edits: `lib.rs` (`pub mod boot`, `Bootloader` re-export), `system/mod.rs` (`pub(crate) use configure::{Mount, parse_mounts}`), workspace member and `install/Cargo.toml` bin entry, Cargo.lock.

## Tests
Rust, native (CARGO_TARGET_DIR in scratchpad, deleted): `cargo test -p pikko-install -p pikko-bootctl` all green: install `boot` 22 tests, bootctl 7, existing suites unchanged (14, 9, 16, 15, 16, 2 plus the ignored NTFS probe test). `cargo fmt --all --check` clean, clippy clean (all targets, fault-injection).
QEMU/real tools: `t_boot.sh` ends `BOOT TESTS OK` (log: task-28-green.txt). Brief test names:
- windows_boot_manager_never_removed: real efibootmgr on OVMF vars, 4 entries before (OVMF default, Other OS, Windows Boot Manager, ...) -> exactly one added ("Pikko OS", first in BootOrder), every old `Boot####` line identical, old order kept, second run adds nothing, no deleting/editing efibootmgr form in the argv log, ESP: Windows folder sha identical, only additions under /EFI/pikko and /EFI/BOOT, a pre-existing /EFI/BOOT/BOOTX64.EFI untouched, verify-boot OK.
- restart_into_windows_sets_bootnext_once: boot 2 reached through our firmware entry, shim, GRUB and our grub.cfg (BootCurrent = our entry); status next=none -> restart-into-windows --no-reboot -> next=windows; boot 3 prints WINDOWS STUB BOOTED; boot 4 status next=none and no second Windows start.
- menu_lists_pikko_windows_recovery: grep of the real grub.cfg + `grub-script-check` passes; four entries; no os-prober/update-grub in the argv log.
- bootctl_rejects_unknown_subcommands: real binary, 7 bad forms exit 2, spy efibootmgr/grub-reboot/systemctl never started; also in the guest.

## RED / GREEN evidence
- task-28-red.txt: `cargo test --test boot` against a clean archive of base 01f014d plus the new test file: compile error (`Bootloader`, `boot` module do not exist). Honest note: I drafted the implementation before running the tests, so this RED was taken afterwards from the base tree.
- task-28-red-t_boot-run1.txt: first t_boot run, real RED on 4 checks (fallback files written under /EFI/BOOT by grub-install, grubenv already existed so good_root was never set, entry count, ESP additions). Led to `EspGuard`, the good_root fix and a pre-existing-fallback scenario.
- task-28-red-t_boot-run2.txt: run 2 build phase green, boot 1 failed (my initramfs builder turned /bin/busybox into a self-link, kernel error -40); test-script bug, fixed.
- task-28-green.txt: run 3, `BOOT TESTS OK`.

## Commands
`os/docker/os-run.sh --privileged --both os/docker/install-tests/t_boot.sh` through local-slot.sh (OS_RIG_SUFFIX=-sp6), about 3 minutes for the whole run on this Mac.

## Concerns
1. `pikko-install verify-boot`: there is no `pikko-install` binary yet (only harness bins), so it exists as `pikko_install::boot::verify_boot` and as `install-boot-harness verify-boot`; Task 29/30's CLI must call it.
2. grub-install (Ubuntu, `--uefi-secure-boot`) adds `/EFI/BOOT/fbx64.efi` and `mmx64.efi` as well as `/EFI/pikko/*`. Additions only; existing files there are preserved (tested). Founder may want to know the shared fallback folder gets two new files on a Windows ESP.
3. The target's own kernel hooks (`zz-update-grub`, if grub-efi packages are installed in the image) could overwrite `/boot/grub/grub.cfg` on a kernel upgrade; the image/Configure side (Tasks 17/39/40) must keep update-grub off. Not done here. Entries for snapshot roots (`/roots/<name>/vmlinuz`) follow Spike C but Task 40 writes those files.
4. Packaging: binary and policy are listed in pikko-system's install.list; `efibootmgr` is not added as a Depends (control.in has only `@SHLIBS@`); the ISO already ships it. t_packages was not rerun.
5. The test guest has no vfat driver, so the Windows folder was copied into the initramfs for `verify-boot` in the guest; the ESP-file side is checked on the real mounted ESP in the build phase.
6. `.superpowers` is git-ignored; report and logs added with `git add -f` like earlier tasks.
7. Docker volumes pikko-os-target-{build,run}-sp6 are the track's shared rig caches from earlier tasks, left in place; the test's own work dir inside them and os/target/work/boot-tests were deleted; no dangling images.
