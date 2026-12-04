# Task 12 report: shell lock manager (base 82e2acc)

## Built
- `services/lockmgr.rs`: `request_lock()` reads logind's `LockedHint` (through `pikko_login`, on the `XDG_SESSION_ID` session path) and the `pikko-lock.service` state, runs `lockview::on_request`, then `SetLockedHint(true)` and `StartUnit`/`ResetFailedUnit`+`StartUnit`. Start-up runs `lockview::reconcile`. The shell never clears the hint. Follows `org.pikkoos.Lock1.Covered` from the lock's own bus name only (sender checked against the name owner; owner gone means not covered). Requests are serialised, and one that arrives meanwhile runs again afterwards.
- `services/lock.rs` is now a thin entry (`lock_now`, `watch_logind`); the swaylock argv, helper, `pikko-lock-stopgap` binary and the shell-core swaylock logic and tests are deleted. `LockedHold` follows `LockedHint` only (banners go to history while locked).
- `services/idle.rs` + `wl/idle.rs`: `ext_idle_notifier_v1` registered for `IdleMachine::screen_off_timeout()`, re-registered on UPower `OnBattery` or setting changes; `ScreenOff`/`ScreenOn` set `zwlr_output_power_v1` on every output; `Lock` calls `request_lock()`. Inhibitors: presenting hold, logind `idle` block inhibitor (checked on each idle event, retried every 30 s), ScreenSaver cookies; Wayland idle inhibitors are honoured by labwc.
- `services/screensaver.rs`: `org.freedesktop.ScreenSaver` at both paths (Inhibit, UnInhibit by the cookie's owner only, GetActive, Lock); a vanished caller drops its cookies; cookie table capped.
- `services/sleepgate.rs`: logind delay inhibitor driven by `SleepGate` (PrepareForSleep, Covered, 250 ms ticks while waiting), released per Task 2's rules, retaken on resume.
- `services/lockinfo.rs`: `org.pikkoos.ShellLock1.HeldCount()`; caller's `/proc/<pid>/exe` must be `/usr/libexec/pikko/pikko-lock` (`PIKKO_LOCKINFO_EXE` under test-hooks), else AccessDenied.
- `systemd.rs`: unit allow-list now `pikko-agentd.service` and `pikko-lock.service`; `start_unit`, `reset_failed_unit`, `unit_active`. `upower.rs`: `OnBattery` watch.
- gschema keys `idle-screen-off-battery` 300, `idle-screen-off-power` 600, `idle-lock-after-off` 60 (0 = never). Test hooks: `ShellTest1.SetHold`, `State().idle`, `PIKKO_IDLE_TEST=<off>,<lock>`.
- `shell/Cargo.toml`: adds `pikko-login`, `pikko-signin-core` (Cargo.lock updated); `swaylock` removed from Depends and the stopgap asset removed. `docker/package-test.sh` updated (no stopgap, no swaylock in Depends or shipped files, new hook names in the hook pattern).

## Left out (P36, no tests)
`t_lockmgr.sh`, `t_idle.sh`, `t_sleep.sh`, `lock_service_mock.py`, `lock-probe/src/bin/idle_inhibit.rs`, running anything. Old rig scripts still mention swaylock/the stopgap (`t_shortcuts.sh`, `t_cmdbar.sh`, `shell.sh`, `rig.Dockerfile`, `t_units.sh` text) and will fail until rewritten. Deleted the swaylock tests in `shell-core/tests/lock.rs`; fixed `shell-core/tests/test_state.rs` for the new `idle` field.

## Concerns
- Not compiled: pikko-shell needs GTK/WebKit libraries (Linux). shell-core compiles (`cargo check -p pikko-shell-core --tests`). The shell code was read carefully but needs a first Linux build; zbus 6 and wayland-protocols API names (`ext::idle_notify::v1`, `output_power_management::v1`) were checked against the vendored sources only.
- `pikko-lock` ships in `pikko-greeter`, which depends on `pikko-desktop`, not the reverse. On a machine with pikko-desktop only, Super+L sets `LockedHint` and then fails to start the unit (logged), leaving the session marked locked with no lock screen. The brief orders the hint first and forbids clearing it, so I kept that; the packaging dependency is the founder's call.
- If the compositor offers no `zwlr_output_power_manager_v1`, the screens stay on but the idle lock still follows the policy (logged once).
- Policy edits in settings re-create the machine; a screen that is off then comes back on.
