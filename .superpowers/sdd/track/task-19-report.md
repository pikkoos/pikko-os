# Task 19 report: Accessibility page, Orca and on-screen keyboard

Base: 3b68619. No tests written or run (ruling P36). `cargo check` for
pikko-app-bridge and pikko-syscore passes; `npx tsc --noEmit` in desktop/ui
passes. pikko-settings and pikko-shell cannot be checked on this Mac (no
pkg-config/GTK; pikko-session is Linux-only), so those diffs were read, not compiled.

## Built
- `desktop/ui/src/apps/settings/pages/Accessibility.tsx` (+ `accessibility.css`),
  page enabled in `pages.ts`, mounted in `index.tsx`. Rows: Screen reader,
  Magnifier (1.5 to 8, step 0.5, Super+Plus/Minus hint), High contrast, Bigger
  text, Bigger pointer (with the "Apps change now..." sentence), Reduce motion,
  Sticky keys (only when `access_info` says the compositor has it), On-screen
  keyboard. All are `usePref` switches/sliders. Captions omitted (no voice yet).
- `app-bridge`: `AppCall::AccessInfo` (namespace Prefs) and `AccessReply
  { sticky_keys }`; generated TS (`AccessReply.ts`, `AppCall.ts`) edited by hand.
- `apps/settings/src/backend/access.rs`: after a `PrefsSet` of magnifier step,
  pointer size or sticky keys: writes the magnifier into
  `~/.config/pikko/rc.override.xml` (keeps other content; a malformed file is
  left alone), calls `pikko_session::compose::compose_user_config` (the single
  `compose_dir` caller, into `$XDG_RUNTIME_DIR/pikko/labwc`), then runs
  `labwc --reconfigure`. `AccessInfo` reads `labwc --version` for `+stickykeys`.
  Test hook `PIKKO_TEST_LABWC_BIN`. `pikko-settings` now depends on `pikko-session`.
- `shell/src/services/orca.rs`: runs `orca` (fixed argv) in transient scope
  `pikko-orca.scope` while `screen-reader-enabled`; stop via StopUnit. Apps'
  restricted socket only, never the real one. `systemd.rs` gained `scope_fixed`
  and `stop_scope` with an allow-list of that one name.
- `shell/src/services/osk.rs`: runs `wvkbd-mobintl -L 300` on the shell's own
  (trusted) `WAYLAND_DISPLAY` while `screen-keyboard-enabled` and no CC session;
  `CcActive`, `NeverActive`, and `FileCcActive` (test-hooks, `PIKKO_CC_ACTIVE_FILE`).
  Re-checked every 2 s, so a CC session starting stops it. Hooks
  `PIKKO_TEST_ORCA_BIN`, `PIKKO_TEST_OSK_BIN`. Both started from `main.rs`.
- `syscore::labwc_cfg::is_well_formed` (small helper).
- Packaging: `recommends` += `orca, speech-dispatcher, espeak-ng` (and `wvkbd`,
  which the keyboard needs); `rig.Dockerfile` installs `wvkbd`.

## Left out
- All tests, goldens, rig script `t_access.sh`, Playwright spec (P36).
- A separate cursor "environment override" file: `compose_dir` reads none; the
  cursor lines come from the stored `cursor-size` through compose, so only the
  pref and the compose are needed.
- The "sentence dropped if VM run shows live pointer" branch (Task 21 skipped):
  the sentence always shows.

## Concerns
- Not compiled for Linux crates; a Linux build should confirm access.rs, orca.rs, osk.rs.
- The cursor-size change reaches the desktop pointer only at next sign-in (labwc reads its environment at start).
- Orca "Basic" vs keyboard-monitor behaviour depends on Task 20A.
- CC guard wiring (`NeverActive` to the real bar state) is the listed follow-up.
- Sticky keys row stays hidden until the pikko-labwc build with Task 20 is installed.
