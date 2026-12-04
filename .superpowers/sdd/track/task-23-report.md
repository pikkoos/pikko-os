# Task 23 report: Notifications & Focus page

Base: d74355e.

## Built
- `syscore/src/notify_rules.rs`: `Rule {banners, sound}`, `Rules` (JSON in `rules-json`, at most 64 KB and 200 apps, unknown field or bad id means defaults for everyone, so an old `on_lock_screen` file is ignored), `rule_for`, `in_quiet_hours` (wraps midnight; equal times mean none), `parse_hhmm`, and the seen-apps file helpers.
- `shell-core/src/notify.rs`: `HoldReason::QuietHours`; `Incoming.critical`; `NotificationStore::set_rules`; banners-off apps go to history only; quiet hours never hold or remove critical notifications (also in the queue); per-app rules never apply to critical ones; `take_sounds()` counts one per banner shown whose rule has sound on (new, queued-then-shown, replaced-and-changed).
- `shell/src/services/notifications.rs`: follows `rules-json`, `quiet-hours/from/to` (re-checked every 30 s); plays the chosen `alert-sound` with `pw-play` and a fixed file per shown banner (test hook `PIKKO_TEST_AUDIO_BIN`); reads the `urgency` hint; resolves an app without a `desktop-entry` hint to an installed app of exactly its name; leaves posted app ids in `$XDG_RUNTIME_DIR/pikko/notify-apps.json`.
- `app-bridge`: `NotifyRulesList`, `NotifyRuleSet {desktop_id, rule}`, `NotifyAlertPreview`; types `NotifyRule`, `NotifyAppView`, `NotifyRulesReply`; id length check. TS gen files written by hand (no test run).
- `apps/settings/src/backend/notifications.rs` (+ lib.rs wiring): list = installed apps that posted this session, pinned apps, and apps that already have a rule; set only for installed ids; preview reuses `Sound::play_alert` with the saved alert.
- UI: `Notifications.tsx`/`notifications.css`, page marked ready; fixed read-only lock-screen line, no switch. Quiet hours and sound use `PrefsSet`.

## Left out
- All tests, goldens, rig script, Playwright (ruling P36). Existing `Incoming` literals got `critical: false` so they compile.
- No separate quiet-hours "Focus" switch (Focus lives in the control centre; the page says so).

## Concerns
- Checked natively: syscore, shell-core (with tests), app-bridge, `tsc`. `pikko-shell` and `pikko-settings` need GTK/pkg-config and were only read, not compiled.
- Apps with no `desktop-entry` and no installed app of that exact name cannot get a rule.
- Banners-off notifications count in `held()` (so the lock count includes them).
- `NotifyAlertPreview` takes no argument and plays the saved sound.
