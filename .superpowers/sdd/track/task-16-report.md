# Task 16 report: Power & battery page

Base: 01a48b6. Branch sp4-track. No tests written or run (ruling P36). Checked natively: `cargo check -p pikko-app-bridge`
and `npx tsc --noEmit` in desktop/ui pass. `pikko-settings` and `pikko-shell` need GIO/GTK and do not build on macOS, so
`backend/power*.rs`, `services/lid.rs` and the host glue were only read (and run through rustfmt).

## Built
- app-bridge `power.rs`: `Profile` (wire names `power-saver`, `balanced`, `performance`), `BatteryState`, `Battery`,
  `PowerReply`. Calls `PowerInfo`, `PowerSetProfile { profile }`, `PowerRestartIntoWindows` (namespace `Power`). ts types
  in `ui/src/gen/apps` written by hand to match ts-rs.
- Settings `backend/power.rs`: `PowerPort` trait, `battery_health` (full over design, rounded, none when unknown),
  `battery_view`, `known_profiles`, `has_windows_entry`, and `Power` (info, set_profile, restart_into_windows).
  A profile is switched only if power-profiles-daemon lists it now (fresh read); Windows restart is refused unless logind's
  `BootLoaderEntries` lists `auto-windows`. Missing daemon, battery or boot entries hide their rows, they do not fail the page.
- `backend/power_sys.rs`: production port over zbus (UPower DisplayDevice, `org.freedesktop.UPower.PowerProfiles`, logind
  `SetRebootToBootLoaderEntry` then `Reboot(true)`). If `Reboot` fails the boot entry is cleared again so the next ordinary
  start does not go into Windows.
- Shell `services/lid.rs`: `LidAction`, `lid::Policy::inhibit` (nothing, or sleep + on power + external head), `BatterySaver`
  (pure: power-saver at <= 20% on battery, restores the previous profile when plugged in or the setting goes off, leaves a
  profile the person chose alone), and `Lid` which holds logind `Inhibit("handle-lid-switch","Pikko","Lid action is set to
  do nothing","block")` as an fd exactly while the policy says so, follows `org.pikkoos.power` keys and UPower (`OnBattery`,
  percent), and switches PPD. Started from `Host::start_lid_watch`; `heads_changed` feeds it "external head present".
  No schema, no daemon: nothing is held or switched.
- UI `Power.tsx`, `power.css`, `powerChoices.ts`; `pages.ts` ready, shown in `index.tsx`. Timers through `usePref`:
  screen off (1, 2, 5, 10, 15, 30 min, Never; seconds into the SP3 keys), lock after off (Right away, 1, 5, 15 min, Never),
  sleep, lid action, battery saver. Out-of-list values show as "Custom: N minutes" and are kept until the person picks.
  Restart into Windows asks first inline (alertdialog, focus on Cancel, Escape cancels). Without a battery: no percent,
  health, battery-saver or lid row, and the timers are single rows (screen off, lock, sleep still shown).

## Deviations
- `PowerReply.profile` is `Option<Profile>` (brief: `Profile`): without power-profiles-daemon there is no profile to name.
- "Right away" is stored as 1 second: the SP3 key uses 0 for never, so 0 cannot also mean right away.
- Sleep choices (5, 10, 15, 30, 60, 120 min, Never) are mine; the brief gave none.
- The lid row is shown only when a battery exists (a desktop has no lid; no lid-present call exists on the bridge).
- Battery saver and the lid inhibitor run in the shell (`lid.rs`), not in Settings, so they work with Settings closed.
- No `tests/power.rs` names (`battery_saver_*` etc.) exist; `BatterySaver` and `Policy` are pure for that later.

## Left out (tests and rig, per P36)
`tests/power.rs`, `settings-power.spec.ts`, golden, `t_power.sh`, RED/GREEN runs, rig dbusmock fakes.

## Concerns
- Restart into Windows calls logind directly (as the brief says), so it does not go through the shell's Restart flow that
  asks apps to close first; the page tells the person to save work first. Unsaved data could be lost if they ignore it.
  Routing it through the shell flow would be safer; a founder call.
- The UI writes screen-off and lock keys that SP3 T12 creates; until then the page shows "Not available yet" and the
  host's plain refusal.
- SP1 T26's lid and external-head code is not on this branch; `external_head` is "any non-internal head connected".
