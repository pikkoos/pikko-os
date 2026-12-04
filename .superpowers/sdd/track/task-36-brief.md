### Task 36: Storage & Bin and Security pages

Runs in the rig and the UI image. Nothing here mounts anything (the rig container has no `CAP_SYS_ADMIN`): disk numbers come through `trait FsStat { fn stat(&self, path: &Path) -> (u64 /*free*/, u64 /*total*/) }` (production `rustix::fs::statvfs`; fake in tests; under test-hooks `PIKKO_FREE_BYTES`/`PIKKO_TOTAL_BYTES`), drives through a gio volume-monitor fake, and `/proc` and `/sys` files through `PIKKO_SYSFS_ROOT` fixtures.

**Files:** Create `desktop/apps/settings/src/backend/{storage.rs,security.rs}`, `desktop/ui/src/apps/settings/pages/{Storage,Security}.tsx`; Modify `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/{storage,security}.rs`, `desktop/ui/tests/settings-storage.spec.ts`, `desktop/docker/settings-tests/t_storage.sh`.

**Interfaces:**
- **Consumes:** Task 4 (`secure_boot`, `firewall_enabled`, `root_encryption`), Task 6 `DISK_COPY`, SP1 T28 (`bin.rs`: items, the 30-day rule, empty confirm copy).
- **Produces:**
  - Storage (namespace `Storage`): `StorageInfo` → `{ used, total, plain_words: "You are using 112 of 256 GB.", drives }` (statvfs through `rustix`; drives from `gio::VolumeMonitor`); `StorageFreeUp` calls `ShellPort::canned_ask(CannedAsk::FreeUpSpace)` (Task 9), which reaches the dock through `Shell1.CannedAsk` and `Event::DockCannedAsk` (Task 8A) and runs "free up space" through agentd as an ordinary ask (asks first, Undo); Bin options: `BinInfo { items, size, auto_delete_days: 30 }`, **Empty Bin** with SP1's exact copy "Delete {n} items forever? Snapshots don't cover the bin, so this can't be undone." (in-page confirm, then SP1's `BinEmptyConfirm`). "Remove the old Ubuntu desktop (frees ~1.5 GB)" appears only on a converted machine 30 days after `/var/lib/pikko/conversion.json`'s first entry and always asks first; the action is SP6's (`ConversionPort`, hidden until then).
  - Security (`Sys` namespace): read-only rows "Firewall: on/off/unknown", "Disk encryption: on/off/can't tell", "Secure Boot: on/off/not supported" with plain explanations; no toggles (ruling 17).
- [ ] **Step 1: Failing tests:** `storage.rs`: `plain_words_rounding`; `old_desktop_row_hidden_without_conversion_journal`; `empty_bin_uses_exact_copy`; `security.rs`: `unknown_states_say_cant_tell`; `free_up_calls_canned_ask_through_shell_port`; Playwright: `storage_bar_has_text_alternative`, `security_rows_have_no_switches`, golden `settings-storage`, axe clean; `t_storage.sh`: a fake full disk (fixture) makes the page offer **Free up space**, which raises the dock's canned ask event; encryption fixture with LVM-on-LUKS shows "on".
- [ ] **Step 2:** Run `rig-run.sh cargo test … -p pikko-settings --test storage --test security`, `ui-run.sh … settings-storage`, `rig-run.sh … run.sh t_storage`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Storage & Bin and Security pages`.

