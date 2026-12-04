### Task 25: Draft recovery at sign-in

Runs in the Docker rig. A dbusmock notification daemon stands in until SP1 Task 19 is merged; the same test then runs against the real one.

**Files:**
- Create: `desktop/app-host/src/bin/pikko-drafts.rs` (a tiny binary, so no GTK: `pikko-drafts --scan`), `desktop/session/data/units/pikko-drafts.service`.
- Modify: `desktop/app-host/Cargo.toml` (`[package.metadata.deb]` ships the binary and the unit), `desktop/docker/apps-package-test.sh`.
- Test: `desktop/docker/app-tests/t_drafts.sh`.

**Interfaces:**
- **Consumes:** Task 2 (`scan_orphans`, `pid_alive`, `pending_recoveries`), Task 6, SP1 Task 6 (`pikko-session.target`), SP1 Task 19 (`org.freedesktop.Notifications`).
- **Produces:**
  - `pikko-drafts.service`: a user `Type=oneshot` unit, `WantedBy=pikko-session.target`, `ExecStart=/usr/bin/pikko-drafts --scan`. Fixed arguments; `--scan` is the only one.
  - `pikko-drafts --scan`: runs `scan_orphans` over `~/.local/state/pikko/drafts`, then `notes::pending_recoveries` against the notes folder, so the count is exactly what Notes' start-up will recover (ruling 23). With none it exits silently. With some it posts one notification, title "I kept your unsaved work", body "{n} unsaved note(s) from last time. Open Notes to see them." (counts only, never any note text), with the action **Open Notes** (the Notes desktop id through the notification action handler SP1 Task 19 provides). It does not open any app.
  - Recovery itself is Task 6's start-up path, so opening Notes applies the draft; the notification never applies anything on its own. Wording is cause-neutral (ruling 14).
  - Wiring one line into `pikko-apps` packaging: the unit goes to `/usr/lib/systemd/user/` with a `pikko-session.target.wants` symlink, with no maintainer script.
- [ ] **Step 1: Failing rig tests** (`t_drafts.sh`):
  - `sigkill_then_login_notifies_once_and_notes_recovers`: start Notes, type, `kill -9` it before the 2 s commit; run `systemctl --user start pikko-drafts.service` (or the binary under test-hooks); the dbusmock log holds exactly one `Notify` call whose body has "1 unsaved note" and none of the typed text; opening Notes shows the recovery message; a second run of the scanner posts nothing;
  - `live_owner_draft_is_not_reported` (Notes still running with a pending draft);
  - `new_note_typed_then_killed_is_counted_and_recovered` (`NotesNew`, type, `kill -9`: one `Notify`, and opening Notes recovers it);
  - `draft_equal_to_committed_body_is_not_counted`;
  - `no_drafts_is_silent` (zero `Notify` calls);
  - `drafts_dir_with_junk_is_ignored` (a non-JSON file and a 2 MB file are skipped without a crash).
  - Package test: the unit validates with `systemd-analyze verify --user`.
- [ ] **Step 2:** Run `rig-run.sh … run.sh t_drafts`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun with the package test. Expected: PASS, `APPS PACKAGE TEST OK`.
- [ ] **Step 5: Commit** `desktop: recover unsaved Notes drafts and tell the user once at sign-in`.

