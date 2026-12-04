# Task 14 report: Displays page and the night light schedule

Base: e1fbeb1. Branch sp4-track. No tests written or run (ruling P36). Checked natively:
`cargo check -p pikko-shell-core -p pikko-app-bridge -p pikko-syscore --tests`, `npx tsc --noEmit` in
desktop/ui, and `displays.rs` compiled in a scratch crate outside the repo (pikko-settings and pikko-shell
need GTK/GIO and do not build on macOS, so `night_light.rs`, the host glue and `shellport.rs` were only read).

## Built
- shell-core `outputs.rs`: `heads_to_json` / `heads_from_json` (wire form of `Head`, carries `preferred` and
  `current`, capped at 16 heads and 256 modes, text made plain) and `Screens::reload` (re-reads
  displays.json, refuses a file that is not profiles or has no layout for the screens now, writes nothing).
- `shellctl.rs`: `Heads() -> s` and `ReapplyDisplays()` in the interface XML (constants `HEADS`,
  `REAPPLY_DISPLAYS`; no arguments, not shellctl verbs). Shell: `dbus_shell.rs`, `Host::heads_json`,
  `Host::reapply_displays` (reload, apply via `WlCommand::ApplyLayout`, surfaces follow main, mirrors, card).
- Settings: `ShellPort::heads` / `reapply_displays` (+ `ZbusShell`), `backend/displays.rs`
  (list, set_layout with snapping, make_main, set_mode, set_scale; edits the `Profiles` entry, saves with
  `Profiles::save` which is temp file + rename at 0600, then asks the shell to reapply), wired in `lib.rs`.
- app-bridge: `Displays*` calls (namespace `Display`), `DisplaysReply` / `DisplayHeadView` /
  `DisplayModeView`, `SettingsEvent::Displays { heads, main }`; ts types in `ui/src/gen/apps` written by hand
  to match what ts-rs would generate (no test run to regenerate them).
- Night light: `shell/src/services/night_light.rs` (`Driver`, one-minute timer; `PIKKO_NIGHT_TICK_S` only under
  test-hooks), `syscore::sun::zone_clock` (zone + zone1970.tab -> clock and sun times), `Host::start_night_light_schedule`
  and `set_night_light_scheduled`; `State().night_light {on, kelvin}` recorded in `apply_night_light`.
- UI: `Displays.tsx` + `displays.css`, `pages.ts` ready, shown in `index.tsx`. Arrangement canvas with drag,
  arrows (10 units), Home/End; resolution and scale selects; main display button; night light switch,
  schedule and times (`PrefsSet`).

## Deviations from the brief
- `DisplaysSetScale { head, scale_milli: u32 }` (1500 = 1.5), not `scale: f64`: the bridge rule (P9) is integers
  only in a Call. The page offers 50% to 300% in quarters; the backend rejects anything else.
- Snapping threshold is 8 units (smaller than the 10-unit key step so arrows can leave an alignment). A move is
  refused (`CANT_ARRANGE`) if every spot would overlap or leave a screen unreachable.
- Night light in a scheduled mode acts only when the schedule turns over (first look, setting change, dusk or dawn),
  so a person who switches it off by hand is not overruled a minute later. It stores nothing; manual mode leaves
  `org.pikkoos.shell night-light` alone.
- Updated the existing `shell-core/tests/test_state.rs` literal and key list for the new `night_light` field so it
  still compiles; no new tests.

## Left out (tests and rig, per P36)
`tests/displays.rs`, `settings-displays.spec.ts`, goldens, `t_displays.sh`, RED/GREEN runs.

## Concerns
- Unbuilt on Linux here: `night_light.rs`, `host/mod.rs` additions, `dbus_shell.rs`, `shellport.rs`, `lib.rs` wiring.
  Likely trouble spots if any: `gio::prelude` imports in night_light.rs, the Cloneable `look` closure.
- A plug or unplug is noticed by the page on focus or within 5 s (no D-Bus signal for heads exists).
- If the shell is unreachable after the file is saved, the page says so; the layout applies at next shell start.
- Page is added under Wi-Fi in `index.tsx` since there is no page switcher yet.
- Settings reads/writes `Profiles` for the set the shell reports; a corrupt displays.json is replaced by the next change.
- `.superpowers/sdd/track/task-10-brief.md` shows as modified in the worktree by someone else; not staged.
