### Task 25: Apps page: default apps, startup apps, app permissions

Runs in the rig (a PermissionStore mock) and the UI image.

**Files:** Create `desktop/apps/settings/src/backend/apps.rs`, `desktop/docker/rig/mocks/permission_store.py` (dbusmock template), `desktop/ui/src/apps/settings/pages/Apps.tsx`; Modify `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/apps.rs`, `desktop/ui/tests/settings-apps.spec.ts`, `desktop/docker/settings-tests/t_apps_page.sh`.

**Interfaces:**
- **Consumes:** SP1 T6 `autostart` rules, `appmatch`; GIO.
- **Produces:**
  - Defaults: `AppsDefaultsList` (browser `x-scheme-handler/https`, mail `x-scheme-handler/mailto`, music `audio/mpeg`, PDF `application/pdf`, text `text/plain`, folders `inode/directory`; candidates from `AppInfo::all_for_type`), `AppsDefaultSet { kind, desktop_id }` through `AppInfo::set_as_default_for_type`.
  - Startup: `AppsStartupList` (user entries in `~/.config/autostart` plus allow-listed system ones, read-only for the latter), `AppsStartupSet { desktop_id, on }` (writes or removes a user autostart `.desktop` copy with `Hidden=true` when switching off a system one; only ids from `AppInfo::all()`).
  - Permissions: `AppsPermissions` reads `org.freedesktop.impl.portal.PermissionStore` tables `devices`, `location`, `notifications`, `screenshot` and lists per-app grants with plain labels ("Camera", "Location", …); `AppsRevoke { app_id, table }` deletes the grant (never grants). "Made apps" is hidden until agentd phase 2. The page installs nothing; the App Store (Ubuntu archive, Snap Store and Flathub in one search; snapd only on the first Snap install) is SP7's.
- [ ] **Step 1: Failing tests:** `default_set_only_for_listed_candidates`; `startup_off_for_system_entry_writes_hidden_user_copy`; `startup_rejects_unknown_id`; `permissions_list_names_cleaned`; `revoke_removes_only_that_table_entry`; Playwright `default_pickers_are_labelled_selects`, golden `settings-apps`, axe clean; rig: `AppsDefaultSet` changes `gio mime inode/directory` output; revoke changes the mock store.
- [ ] **Step 2:** Run `rig-run.sh cargo test … -p pikko-settings --test apps`, `ui-run.sh … settings-apps`, `rig-run.sh … run.sh t_apps_page`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Apps page`.

