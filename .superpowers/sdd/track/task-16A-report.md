# Task 16A report: Sleep timer driver

Status: built (no tests, no compile check: the shell crate is Linux-only; P36).

## Built
- SP3 generic idle watch (ruling P38), added beside SP3's single timeout, which is untouched (lock and screen-off behave as before):
  - `wl/mod.rs`: `WlCommand::IdleWatch { id, timeout_ms }` (0 cancels), `WlEvent::Idled { id }`, `WlEvent::Resumed { id }`.
  - `wl/idle.rs`: `watch()` keeps one `ext_idle_notification_v1` per id; a replaced notification's late events are ignored.
  - `services/idle.rs`: public `inhibited()` (presenting, ScreenSaver cookie, last-seen logind block) and `logind_idle_blocked()` made public.
- `services/sleep_timer.rs`: `start`, `on_idled`, `on_resumed`. Registers one watch for `schedule::sleep_after(on_battery, ac, battery)` from `org.pikkoos.power` `sleep-ac-minutes`/`sleep-battery-minutes`; re-registers on a setting or UPower `OnBattery` change; 0 registers nothing. On `Idled`, if not inhibited (including a fresh logind `idle` block check), calls logind `Suspend(true)` once; retries every 30 s while an inhibitor blocks and the user stays idle; `Resumed` cancels. Lock-before-sleep is SP3's `PrepareForSleep` path. Test hook `PIKKO_SLEEP_TEST_S` (test-hooks feature).
- Wired in `services/mod.rs` and `host/mod.rs` (started after the worker, events routed).

## Left out
- `t_sleep_timer.sh` and the RED/GREEN/rerun steps (P36).

## Concerns
- Not compiled (Linux-only crate); read the diff only.
- `logind::suspend` is interactive (polkit may ask), as for the existing sleep action.
