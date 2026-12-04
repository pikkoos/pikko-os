### Task 43: Converted-machine safety and Pikko-only rollback

**Files:**
- Create: `os/snapup/src/pikko_only.rs`, `os/docker/snapup-tests/t_pikko_only.sh`.

**Interfaces:**
- **Consumes:** Task 14's pool (previous two releases), R5, R6.
- **Produces:** `pikko-snapup rollback-pikko <version>`: `apt-get install` of exactly the installed Pikko package names pinned to `=<version>` (fixed list from `dpkg-query`, filtered to names starting `pikko`), after `pikko updates off` is **not** required (it marks the packages held for 7 days instead, my call, so unattended-upgrades doesn't undo the rollback). `Safety` is `PikkoPackagesOnly` on non-btrfs or converted machines; Settings shows: "Updates on this computer can go back for Pikko's own parts only. Ubuntu's parts update as usual."
- [ ] **Step 1: Failing tests** (Docker, local repo with three versions): `rollback_installs_every_pikko_package_at_one_version`; `rollback_never_touches_non_pikko_packages`; `rollback_holds_prevent_immediate_upgrade`; `ext4_machine_reports_pikko_packages_only`; `home_hash_unchanged`.
- [ ] **Step 2-4:** `os/docker/os-run.sh --privileged os/docker/snapup-tests/run.sh t_pikko_only`. FAIL then PASS.
- [ ] **Step 5: Commit** `os: Pikko-packages-only rollback for converted and ext4 machines`.

