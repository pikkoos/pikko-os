### Task 20: First-run UI and the 30-second tour

**Runs in:** Docker (Playwright; rig). **Needs:** Task 19; SP1 Tasks 12, 13.

**Files:**
- Create: `desktop/ui/src/surfaces/firstrun/{index.tsx,steps/*.tsx,firstrun.css}`, `desktop/ui/tests/firstrun.spec.ts`, `desktop/docker/session-tests/t_tour.sh`.
- Modify: `desktop/ui/src/surfaces/dock/*` (draws the chip and a pointer on `Event::TourHint`; clears on the first reply card or dismissal and then calls `FirstRunTourDone`).

**Interfaces:**
- **Consumes:** Task 19's calls, `FirstRunView` and `Event::TourHint`; SP1's `Card`, `Button`, `Chip`.
- **Produces:**
  - One screen per shown step on the sunrise wallpaper with a glass card and a counter in Plex Mono, "{index+1} of {steps.len()}" (so "2 of 4", or "2 of 3" for "This device only"). Titles: "Where may Pikko's AI run?" (two choices, **This device only** and **Device + cloud**, each with the board's own explanation text from `Control.dc.html`); "Add a cloud key (optional)" (the native slot, the three cap presets "$2 a month", "$5 a month", "$10 a month", **Save key**); "On-device model" (the `model_note` words and one **Continue** button; no choices, no progress bar, no Skip); "Privacy" (a switch "Use my location for weather", the read-only time zone line, "Crash reports stay on this computer."); "Bring things over" (hidden without an importer). The last shown screen's primary button reads **Finish**; it calls `FirstRunNext`.
  - Every screen except Model has **Skip**; screens after the first have **Back**. Esc does nothing destructive (it asks nothing and keeps state). Focus order is title, choices, primary, Skip.
  - **The tour is not a screen** (R18): after Finish the overlay is gone and the dock shows the chip **Try: make the text bigger**; Enter on the chip fills the ask bar and sends it; the first reply card (or dismissing the chip) ends the tour.
- [ ] **Step 1: Failing tests:**
  - `firstrun.spec.ts`: `every_step_is_keyboard_only_reachable`; `skip_everything_reaches_finish_and_calls_next_on_the_last_screen`; `counter_follows_hidden_steps` ("2 of 4", "2 of 3" for device only, "2 of 5" with an importer); `key_step_has_no_input_element_only_a_native_slot_rect_call`; `device_only_hides_key_step`; `model_screen_has_no_choices_and_shows_update_words`; `bring_over_absent_without_importer`; `cap_presets_only`; goldens for each screen at 1440x900 (`firstrun-where`, `-key`, `-model`, `-privacy`); axe clean; `reduced_motion_removes_transitions`. The tour golden `firstrun-tour` is of the dock with the chip, in the dock's spec.
  - Rig `t_tour.sh` (fake agentd; `unset PIKKO_NO_FIRST_RUN`): the dock shows the chip after the last screen; sending it yields a Done card "Text is bigger." with **Undo**; the chip is gone afterwards and the state file says `Done`.
- [ ] **Step 2:** Run `ui-run.sh npx playwright test firstrun` and `rig-run.sh … run.sh t_tour`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Rerun with `eslint src` and the full Playwright suite. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: first-run screens and the ask-bar tour`.

