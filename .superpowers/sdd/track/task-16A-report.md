# Task 16A report: Sleep timer driver

Status: BLOCKED. Nothing built.

## Why
The brief consumes SP3 T12's generic idle watch: `WlCommand::IdleWatch { id, timeout_ms }`, `WlEvent::Idled { id }` / `Resumed { id }`, and `idle::Idle::inhibited() -> bool`.
- sp4-track does not contain SP3 (sp3-track is not an ancestor of HEAD; the instructions only name sp5-track as mergeable).
- Even on sp3-track the API does not exist. `git grep IdleWatch` finds only the plan text. SP3 has a single-timeout `WlCommand::IdleTimeout(Option<Duration>)` and `WlEvent::Idle(bool)`, used by its screen-off state machine in `desktop/shell/src/services/idle.rs`, and no public `inhibited()` (only a private `inhibited` field and `inhibit_wanted`).
- Cross-plan request 3 (SP3 T12 generic watch) was therefore never delivered.

The driver needs a second, independent idle watch with its own id. Faking it on the single SP3 timeout would clash with the lock/screen-off timer, so I did not.

## Options for the controller
1. Add the generic `IdleWatch`/`Idled`/`Resumed` and `inhibited()` to SP3 (sp3-track), then merge sp3-track into sp4-track and rerun 16A.
2. Let 16A add that API itself on top of a merged sp3-track (touches SP3 files `wl/idle.rs`, `wl/mod.rs`, `services/idle.rs`).

## Already available for the driver
`syscore::schedule::sleep_after(on_battery, ac_minutes, battery_minutes) -> Option<Duration>`, `PrefKey::SleepAcMinutes`/`SleepBatteryMinutes`, and the UPower `OnBattery` proxy pattern in `services/lid.rs`.

Files: none changed except this report.
