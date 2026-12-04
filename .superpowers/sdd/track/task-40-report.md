# Task 40 report: btrfs backend (prepare an update in a snapshot)

Built (os/snapup): `src/backend.rs` (prepare, cleanup of half-built runs, list, status, confirm, discard, rollback, grub-editenv try-once variables), `src/chroot.rs` (update run in a private mount namespace; grub-install and update-grub replaced by logging no-ops; staging /boot; unattended-upgrade run inside the snapshot with the snapshot's own origin rules), `src/entries.rs` (pikko-entries.cfg, versioned kernels only, rootflags per ROOT_FLAGS), `src/bin/pikko-snapup.rs` (moved from main.rs; verbs prepare|list|status|confirm|discard|rollback plus the existing boot-report verbs), small changes to lib.rs, state.rs, status.rs, retention.rs, Cargo.toml, tests/core.rs, plus os/docker/snapup-tests/{run.sh,t_prepare.sh} and tests/{backend,entries}.rs written earlier in the run.

Order of a prepare: marker, snapshot, staged kernel folder, update, rename into place, history and menu file, marker removed, next_root set last. A kill leaves the running root and grub environment untouched; the next call deletes the half-built snapshot. With the 52pikko-auto-updates drop-in missing, prepare refuses with "Automatic updates are off...".

Left out (P36, no tests): tests and rig runs were not run; the test files from the earlier run are kept as written. Only `cargo check -p pikko-snapup --all-targets` was run (passes).

Concerns: nothing has been exercised on a real btrfs root; it needs the founder's rig run later. The polkit action file org.pikkoos.snapup is assumed to be covered by an earlier task (not verified here).

## Fix round 1

- prepare (stale next_root branch): the stale replace now runs only when `next_root` is a prepared update (new helper `is_prepared_update`: SnapKind::Update, newest snapshot, newer than the running root). Any other `next_root` (a rollback target, or `@`) returns `AlreadyPrepared` and is left alone, so nothing is deleted and `@` no longer errors.
- discard: always unsets `next_root`/`tries`, but deletes the snapshot files and drops the `snaps.json` row only for a prepared update. A rollback target keeps its saved files; `@` no longer errors.
- Checked with `cargo check -p pikko-snapup` only (no tests, per P36).
