### Task 20: Sticky keys in `pikko-labwc` (patch P6)

Runs in the rig against SP2's pikko-labwc build harness (approved by the controller, 30 Nov).

**Files:** Create `os/pikko-labwc/patches/0009-sticky-keys.patch`; Modify `os/pikko-labwc/patches/series` (append after `0008-orca-keyboard-monitor.patch` from Task 20A; SP2's own `0006` and `0007` are numbered by SP2 and apply in `series` order, which lists SP4's patches last until SP2's M5 reorders them, Cross-plan request 5); Test `desktop/docker/cc-tests/t_sticky.sh` (SP2's `cc-tests` runner, so `os/pikko-labwc/build-run.sh --test-hooks && rig-run.sh desktop/docker/cc-tests/run.sh sticky`).

**Interfaces:**
- **Consumes:** **SP2 T5** (`os/pikko-labwc/build-run.sh`, `build.sh`, `patches/series`, `cc-tests/run.sh`, `RIG_LABWC`, the `pikko-labwc_0.9.3-1pikko1_<arch>.deb` packaging) and **SP2 T8** (patch P2 `0003`/`0004` edits the same key-event code in labwc's `keyboard.c`, so this patch is written against it); Task 3 (`labwc_cfg::apply_sticky`); Task 18A (the composed config carries the element); Task 19 row.
- **Produces:** labwc config element `<keyboard><stickyKeys>yes|no</stickyKeys>` (default no): a modifier press latches until the next non-modifier key; two modifiers pressed together release it (matching GNOME's `stickykeys-two-key-off`). It treats every keyboard source (physical, virtual keyboard, wvkbd) the same, so the on-screen keyboard works with it. The compositor advertises the feature by `+stickykeys` in `labwc --version` (the pikko-labwc `.deb` version string is unchanged), which Task 19's row checks. The patch is offered upstream first (spec 6.3).
- [ ] **Step 1: Failing test** `t_sticky.sh` (pikko-labwc test build, a GTK entry from `testapp.py`): with stickyKeys on, `rig_key Shift_L` then `rig_type a` yields `A` once and the next `a` yields `a` (`one_modifier_latches_for_one_key`); Shift and Ctrl pressed together release the latch (`two_modifiers_release_the_latch`); with it off, `rig_key Shift_L` then `a` yields `a`; the setting reloads on `labwc --reconfigure` and a latched modifier is cleared by it (`reconfigure_clears_the_latch`); `labwc --version` contains `+stickykeys`.
- [ ] **Step 2:** Run it. Expected: FAIL.
- [ ] **Step 3: Implement** the patch in labwc's keyboard code; add `+stickykeys` to the version string.
- [ ] **Step 4:** Rerun plus SP2's ordinary-client and SP1 suites on the new build and `t_orca_keymon` (Task 20A). Expected: PASS.
- [ ] **Step 5: Commit** `pikko-labwc: sticky keys (P6)`.

