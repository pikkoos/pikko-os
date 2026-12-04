### Task 40: Btrfs backend (prepare an update in a snapshot)

**Files:**
- Create: `os/snapup/src/{backend.rs,chroot.rs,entries.rs}`, `os/snapup/src/bin/pikko-snapup.rs`, `os/docker/snapup-tests/{run.sh,t_prepare.sh}`.

**Interfaces:**
- **Consumes:** Tasks 5, 6's `Runner`, 39.
- **Produces:** `pikko-snapup {prepare|list [--json]|status [--json]|confirm|discard|rollback <id>}` (fixed subcommands, root helper via polkit action `org.pikkoos.snapup`). `prepare`: `btrfs subvolume snapshot / /.pikko-roots/<id>`, bind mounts per `CHROOT_BINDS`, runs `unattended-upgrade` **inside** the snapshot so the origin allow-list (Ubuntu security + the `52pikko-auto-updates` drop-in + Mozilla's) is identical to ext4 machines, never `grub-install` or `update-grub`, writes `/boot/grub/pikko-entries.cfg` (versioned kernels, `rootflags` per `ROOT_FLAGS`), sets the try-once variables with `grub-editenv`, writes `status.json`. A failing or killed run deletes the half-built snapshot on the next call and leaves the running root and grub environment untouched.
- [ ] **Step 1: Failing tests** (`os-run.sh --privileged`, or the guest per `DISK_ASSEMBLY`): `prepare_leaves_running_root_untouched` (tree hash of `/` outside `/.pikko-roots`, `/var/lib/pikko`, `/boot/grub`); `killed_prepare_leaves_no_try_variable_and_next_run_cleans_up`; `entries_reference_versioned_kernels_only`; `unattended_upgrade_runs_inside_snapshot_with_pikko_origin` (recorded chroot command); `pikko_updates_off_stops_prepare` (without the drop-in, `prepare` refuses with "Automatic updates are off").
- [ ] **Step 2:** Run `os/docker/os-run.sh --privileged os/docker/snapup-tests/run.sh t_prepare`. Expected: FAIL.
- [ ] **Step 3-4:** Implement; rerun. Expected: PASS.
- [ ] **Step 5: Commit** `os: prepare updates inside a btrfs snapshot with the existing origin rules`.

