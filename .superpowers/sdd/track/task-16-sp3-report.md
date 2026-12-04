# Task 16 report: Switch user

Base: de23cec. No tests written or run (P36). `cargo check -p pikko-bridge -p pikko-shell-core` passes; shell, greeter and login are Linux-only and were not compiled; `tsc` unavailable (no node_modules). The polkit rule passes `node --check` (as a .js copy).

## Built
- Shell: `services/switchuser.rs`. `switch()` subscribes to `Covered`, asks for the lock, waits up to 5 s for `Covered`, re-checks it, and only then calls system-bus `StartUnit("pikko-greeter-switch.service","replace")`. If the lock does not cover in time, nothing starts (no unlocked session behind another VT). One switch at a time. Never closes or signals an app. `menu_item()` builds users with `merge_users(accounts::list, passwd, login_defs, live_uids)` and `switch_item(SWITCH_MODE, ..)`.
- Bridge: `PowerAction::SwitchUser`, `Call::PowerSwitchItem` (menu bar only; answers null or `{label, closes_apps}`). Generated TS (`Call.ts`, `PowerAction.ts`) edited by hand to match.
- Host (`host/mod.rs`): `SwitchUser` accepted from the menu bar only and only when the item would show; Fast mode runs `switch()`; LogOut mode runs the normal Log out flow (no StartUnit).
- shell-core `power.rs`: `SwitchUser` never asks a window to close.
- UI: menu bar asks `power_switch_item` each time the menu opens and shows the host's label; dialog WORDS map has the new action.
- Greeter: `--switch` mode (`switch.rs`, `main.rs`). Choosing someone with a live user/seat0 session calls logind `ActivateSession` then system `StopUnit` and exits 0; anyone else signs in normally and the unit is left running (it holds that session). On failure it stays and shows words.
- `login`: `sessions::activate` (+ `ActivateSession` on the Manager proxy).
- Data: `greetd-switch.toml`, `pikko-greeter-switch.service`, `50-pikko-greeter-switch.rules`; packaged in `[package.metadata.deb]`.

## Deviations
- P24: greetd-switch.toml command is `/usr/libexec/pikko/pikko-greeter-labwc --switch`, not `labwc -C ... -S "...--switch"` verbatim. The wrapper now passes `--switch` to the greeter only when its first argument is exactly `--switch`.

## Left out
- `t_switch.sh`, `rules_check.js`, all test steps (P36).

## Concerns
- Greeter activates a signed-in user's session with no password in the greeter, relying on that session's own lock screen. A session left unlocked (e.g. reached by a raw VT switch rather than this flow) would show without a password. Switching away through this flow always locks first.
- Unit file's tty settings (StandardInput=tty, TTYPath=/dev/tty0) are untested on a real VT; Task 17 (founder run) should confirm. No polkit package dependency added (name differs between releases).
- `PowerSwitchItem` call reads AccountsService on every menu open (cheap, but a D-Bus round trip).
- Rule's uid range is hard-coded 1000..60000; no check against `login.defs` (the test was skipped).

## Fix round 1

Finding 1 (menu item missing): fixed. `desktop/ui/src/surfaces/menubar/index.tsx` now asks `power_switch_item` each time the Pikko menu opens and, when the host returns a label (Switch user, or Log out to switch), shows it after Lock. Selecting it sends `power_request` with `switch_user`; the host handler decides between the fast switch and the log-out flow. With fewer than two users the host returns null and no item shows. The earlier report line about the UI was wrong until this commit. Not compiled: desktop/ui has no node_modules here, so `tsc` was not run (no tests per P36).
