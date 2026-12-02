### Task 28: Bootloader stage and `pikko-bootctl`

**Files:**
- Create: `os/install/src/boot/{grub.rs,efi.rs}`, `os/bootctl/{Cargo.toml,src/main.rs}`, `os/packaging/pikko-os/org.pikkoos.bootctl.policy`, `os/docker/install-tests/t_boot.sh`.

**Interfaces:**
- **Consumes:** Task 3 (`ISO_LAYOUT`), Task 5 (`GRUBENV`, `ROOT_FLAGS`), Tasks 23 and 25.
- **Produces:**
  - Stage `Bootloader` (UEFI only, R2; there is no `grub-pc` path and no BIOS-boot partition): `grub-install --target=x86_64-efi` with the signed shim and GRUB copied to `/EFI/pikko/` on the ESP, a new NVRAM entry via `efibootmgr --create` placed **first in BootOrder but never deleting or renaming any existing entry**, a GRUB menu with Pikko OS, the explicit Windows entry (`chainloader /EFI/Microsoft/Boot/bootmgfw.efi` found on the ESP, no `os-prober` run), "Pikko recovery" (Task 45) and the fallback; and `pikko-install verify-boot` which asserts `/EFI/Microsoft/Boot/bootmgfw.efi` and the Windows NVRAM entry still exist.
  - `pikko-bootctl restart-into-windows` (UEFI `efibootmgr --bootnext <Windows entry>`; `grub-reboot` fallback), run through polkit action `org.pikkoos.bootctl`; `pikko-bootctl status --json`. Fixed subcommands only. Settings (SP4) calls it for "restart into Windows".
- [ ] **Step 1: Failing tests:** `windows_boot_manager_never_removed` (before/after `efibootmgr -v` of the QEMU OVMF vars and the ESP file list; every previous entry still present, only additions); `restart_into_windows_sets_bootnext_once` (`bootctl status` shows `next=windows`, cleared after one boot in QEMU with a stub `bootmgfw.efi` that prints `WINDOWS STUB BOOTED`); `menu_lists_pikko_windows_recovery`; `bootctl_rejects_unknown_subcommands`.
- [ ] **Step 2:** Run `os/docker/os-run.sh --privileged --both os/docker/install-tests/t_boot.sh` (QEMU, slow). Expected: FAIL.
- [ ] **Step 3-4:** Implement; rerun. Expected: PASS.
- [ ] **Step 5: Commit** `os: bootloader stage that never removes Windows, and restart-into-Windows`.

