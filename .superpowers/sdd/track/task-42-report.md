# Task 42 report

Base: f875405. No tests written or run (P36). `cargo check -p pikko-snapup` (os) and `-p pikko-agent -p pikko-cli` (core) pass.

## Built
- `os/snapup/src/modes.rs`: `Mode`, `Config` (/etc/pikko/snapup.toml, window 1-5), `tonight_can`, `manual_warning` (14 days), tonight choice file.
- `os/snapup/src/schedule.rs`: `Window`, `RunFacts`, `Decision`/`Why`, `due()`, `restart_tonight_ok` (idle and on power, never forced), `firmware_ok` (plug-in warning), NetworkManager metered mapping.
- `pikko-snapup` verbs: `run`, `restart-tonight`, `tonight [--can]`, `firmware-apply` (D-Bus facts read via busctl).
- Units in `os/snapup/data/`: `pikko-snapup.{timer,service}` (ConditionPathExists on `52pikko-auto-updates`), `pikko-snapup-restart.{timer,service}`; `org.pikkoos.snapup.policy`.
- `core/pikko-agent/src/updates.rs`: `snapup_status(path)`; `pikko updates status` prints "Safety: full-system snapshots" or "Safety: Pikko packages only" (+14-day security warning).

## Left out
- All tests, rig `t_toast_tonight.sh`, clippy runs (P36). SP1's toast untouched (as the brief says).

## Deviations / concerns
- `snapup_status` returns `SnapupStatus`, not `UpdateStatus`: the agent already has an unrelated `UpdateStatus` and cannot depend on the os workspace. It reads the same JSON.
- Polkit: a passwordless action on the whole `pikko-snapup` binary would let the active session run prepare/rollback/discard without a password. So `org.pikkoos.snapup` stays auth_admin and "tonight" uses a separate action `org.pikkoos.snapup.tonight` that runs the tiny helper `/usr/libexec/pikko-snapup-tonight` (only records the choice). Packaging must install the helper there and the policy file (no packaging list mentions snapup yet).
- `Window` carries `allow_metered` because `due()`'s signature has no other slot for "unless allowed".
- Tell-me-first and Automatic both prepare in the window; neither restarts without the person's "tonight"/restart choice.
- Unknown idle state counts as not idle; unknown metered counts as not metered.
- Added deps: chrono (clock), toml.
