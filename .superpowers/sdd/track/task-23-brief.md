### Task 23: Notifications & Focus page, per-app control, quiet hours and alert sound

Runs on macOS (store logic) and in the rig.

**Files:** Create `desktop/syscore/src/notify_rules.rs`, `desktop/apps/settings/src/backend/notifications.rs`, `desktop/ui/src/apps/settings/pages/Notifications.tsx`; Modify SP1 `desktop/shell-core/src/notify.rs` (`HoldReason::QuietHours`; `NotificationStore::set_rules(Rules)`), `desktop/shell/src/services/notifications.rs` (alert sound), `app-bridge`, `pages.ts`; Test `desktop/syscore/tests/notify_rules.rs`, `desktop/shell-core/tests/notify.rs` (extend), `desktop/ui/tests/settings-notify.spec.ts`, `desktop/docker/settings-tests/t_notify_rules.sh`.

**Interfaces:**
- **Consumes:** SP1 T19 store and holds, T20 banners; Task 1 keys.
- **Produces:**
  - `notify_rules::Rules` (JSON in `rules-json`, ≤ 64 KB, ≤ 200 apps): `Rule { banners: bool, sound: bool }` per desktop id, default both true (gap 10: there is **no** lock-screen switch, global or per app; ruling 21: the lock screen shows only a count, which SP3 owns); `fn rule_for(&self, desktop_id: Option<&str>) -> Rule`; `fn in_quiet_hours(from: NaiveTime, to: NaiveTime, now: NaiveTime) -> bool`.
  - Store behaviour: an app with `banners: false` goes to history only; quiet hours act as a `HoldReason::QuietHours` hold; urgency `critical` notifications are never held by quiet hours or per-app rules (they still show).
  - The page ends with a fixed read-only line: "The lock screen shows only how many notifications are waiting, never what they say." (no switch).
  - Calls: `NotifyRulesList` (installed apps that have posted this session plus pinned apps, names cleaned), `NotifyRuleSet { desktop_id, rule }` (only ids from `AppInfo::all()`), plus `PrefsSet` for quiet hours and `AlertSound`; `NotifyAlertPreview` reuses Task 15's alert player. The shell plays the alert (`pw-play`, fixed map) for each shown banner whose rule has `sound` and which is not held.
- [ ] **Step 1: Failing tests:** `rules_default_banners_and_sound_on`; `rule_for_unknown_app_uses_default`; `old_rules_file_with_on_lock_screen_field_is_ignored_with_defaults` (unknown field); `quiet_hours_wrap_midnight`; `rules_file_over_64kb_or_unknown_field_ignored_with_defaults`; store: `banners_off_app_goes_to_history_only`; `quiet_hours_hold_banners_but_not_critical`; `sound_played_once_per_shown_banner`. Playwright: `per_app_switches_have_names_with_app_name`; `lock_screen_line_is_text_and_has_no_switch`; golden `settings-notify`; axe clean. Rig: `notify-send -a Files` with Files banners off → `State().banners == 0` and history has it; quiet hours on (window containing now) → `held` rises; the fake `pw-play` logs `message.oga` exactly once for an allowed banner and never for a held one.
- [ ] **Step 2:** Run `cargo test … -p pikko-syscore -p pikko-shell-core`, `rig-run.sh cargo test … -p pikko-settings --test notifications`, `ui-run.sh … settings-notify`, `rig-run.sh … run.sh t_notify_rules`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Notifications page with per-app control, quiet hours and alert sound`.

