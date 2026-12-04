### Task 18A: Session override merge (`pikko-session` composes labwc's `-C` directory)

Added by the 30 Nov check (gap 4). **This task alone owns the merge**; Tasks 19 and 24 only call it. Runs in the rig.

**Facts found in SP1 T6:** `pikko-session` execs `labwc -C /usr/share/pikko/labwc -s /usr/libexec/pikko/pikko-session-start`, so labwc already runs with `-C`, but with the package directory, and the directory must exist **before** labwc starts. `pikko-session-start` runs after labwc is up, so it is the wrong place (the first draft put it there). SP2's `pikko-labwc` is a drop-in (`Provides/Conflicts/Replaces: labwc`, SP2 R22; same command line, same `-C`), so nothing about this merge changes when it is installed; the test runs under both builds.

**Files:** Modify `desktop/session/src/bin/pikko-session.rs` (after SP1 T6 has merged), `desktop/session/Cargo.toml` (depends on `pikko-syscore`); Test `desktop/docker/settings-tests/t_override_merge.sh`.

**Interfaces:**
- **Consumes:** Task 3 `labwc_cfg::compose_dir`; SP1 T6 (`pikko-session`, `/usr/share/pikko/labwc/{rc.xml,menu.xml,environment}`), T14 (the keybinds in `rc.xml`).
- **Produces:** before exec, `pikko-session` calls `compose_dir(/usr/share/pikko/labwc, ~/.config/pikko, $XDG_RUNTIME_DIR/pikko/labwc, …)` from the stored prefs (`shortcuts.json`, `rc.override.xml`, GSettings pointer, touchpad, magnifier, cursor and sticky values read with fixed `gsettings` argv) and execs `labwc -C $XDG_RUNTIME_DIR/pikko/labwc …`. If composing fails for any reason it logs one line and execs with `-C /usr/share/pikko/labwc` (the session always starts). The directory constant lives in one place (`pikko_session::LABWC_CONFIG_DIR`). Settings re-runs the same `compose_dir` and `labwc --reconfigure` after each change (Tasks 19, 24); the package directory is never written.
- [ ] **Step 1: Failing rig test** `t_override_merge.sh`: with no user files the composed `rc.xml` equals the package one except for the generated sections; with a `shortcuts.json` remapping `OpenTerminal` and an `rc.override.xml` setting touchpad speed, the labwc started by `pikko-session` (test-hooks, no systemd) has the new keybind active (`rig_key`) and `labwc --reconfigure` keeps it; a corrupt override leaves labwc running on the package defaults with one log line; the package directory's checksum is unchanged; the run is repeated with `RIG_LABWC` set to SP2's pikko-labwc test build when it exists (the test skips that half with a printed note before SP2 T5 has merged).
- [ ] **Step 2:** Run `rig-run.sh desktop/docker/settings-tests/run.sh t_override_merge`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun plus SP1's `t_seccontext`, `t_theme`. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: pikko-session composes labwc's config directory from the package and the user's overrides`.

