### Task 19: First-run host in the shell

Covers 9.1.4 (shell side; R2, R8, R15, R18). **Runs in:** Docker rig. **Needs:** Tasks 3, 9, 18; SP1 Tasks 8, 13, 17.

**Files:**
- Create: `desktop/shell/src/surfaces/firstrun.rs`, `desktop/shell/src/services/{firstrun_store.rs,timezone.rs}`.
- Modify: `desktop/bridge/src/{surface.rs,call.rs,event.rs}`, the gschema (`org.pikkoos.shell location-for-weather`, string `'unset'|'yes'|'no'`, default `'unset'`), `desktop/shell/src/main.rs` (the gate), `desktop/shell-core/src/test_state.rs`.
- Test: `desktop/docker/session-tests/t_firstrun.sh`.

**Interfaces:**
- **Consumes:** `pikko_signin_core::firstrun::*` (Task 3); `AgentClient::call` with `Request::{SetDeviceOnly, SetCloudKey, SetCloudCap}` (SP1 Task 2 and 5, Task 18); `PasswordField` and `NativeSlots` (Task 9); SP1 `Shell1`, the dock event, the native wallpaper surface (SP1 Task 10); the `timedated` mock for tests.
- **Produces:**
  - `firstrun_store::{load() -> FirstRunState, save(&FirstRunState) -> io::Result<()>}` at `$XDG_STATE_HOME/pikko/first-run.json`, written atomically (temp file + rename) after every step change and phase change.
  - **The gate** (R18): on shell start, `load()`, then:
    - `overlay_wanted()` (phase `Steps`): open the overlay on every output (R15). Main output: a layer overlay surface, keyboard Exclusive, namespace `pikko-first-run`, holding the page and the native key slot. Other outputs: a native wallpaper cover, namespace `pikko-first-run-cover`, no web view, no keyboard. Output hotplug re-runs this.
    - `tour_wanted()` (phase `Tour`): no overlay; emit the dock chip (`Event::TourHint`, below).
    - otherwise: nothing.
    - Under `test-hooks`, `PIKKO_NO_FIRST_RUN=1` suppresses the whole gate. `rig.env` sets it by default (Task 0) so SP1's session tests never meet the overlay; `t_firstrun.sh` and `t_tour.sh` `unset` it. It exists in no release build.
  - Bridge (namespace `FirstRun`): `FirstRunNext`, `FirstRunBack`, `FirstRunSkip`, `FirstRunSetPlaces { places: AiPlaces }`, `FirstRunSetCap { usd: u32 }` (only 2, 5, 10 are accepted; default 5), `FirstRunSaveKey` (**no arguments**: the host reads the native field and sends `Request::SetCloudKey`), `FirstRunLocation { on: bool }`, `FirstRunTourDone`. There is no separate Finish call: Next or Skip on the last screen enters the tour. `Event::FirstRun(FirstRunView)` with `FirstRunView { step: FirstRunStep, steps: Vec<FirstRunStep>, index: u32, places: Option<AiPlaces>, key_saved: bool, cap_usd: Option<u32>, model_note: String, location: Option<bool>, time_zone: String, importer: bool, error: Option<String> }`, and `Event::TourHint { chip: Option<String> }` (the dock shows the chip and a pointer; `None` clears it; Task 20 draws it).
  - Behaviour: `SetPlaces` sends `SetDeviceOnly { on: places == DeviceOnly }`, and `DeviceOnly` skips the Key step. `SaveKey` takes the key from the native field, clears the field, sends `SetCloudKey`, then `SetCloudCap`; the reply's words are shown; the key is never stored, logged or evented. `Skip`, `Back` and leaving the step clear the field. `Model` is information only: `model_note` is "The on-device model arrives in an update. Pikko works without it." and no agentd request is made. `Privacy`: writes only the GSettings key; the time zone is read from `org.freedesktop.timedate1` and shown read-only, and the note "Crash reports stay on this computer." is part of the view. `BringOver` exists only when `/usr/libexec/pikko/pikko-import` exists. When the state enters `Tour` the overlay and its cover surfaces are freed and `Event::TourHint { chip: Some("Try: make the text bigger") }` is sent; `FirstRunTourDone` (a first reply card or Skip on the chip) sets `Done`, saves, and sends `TourHint { chip: None }`.
- [ ] **Step 1: Failing rig tests** (`t_firstrun.sh`, agentd `--fake-system` with a recording wrapper, `rig_mock_start timedated`, `FirstRunNext` etc. through `CallAs FirstRun`; the script starts with `unset PIKKO_NO_FIRST_RUN`):
  - `fresh_user_sees_first_run_on_every_output` (`rig_up --outputs 2`: the page surface is on HEADLESS-1, a cover is on HEADLESS-2, a pixel on HEADLESS-2 is wallpaper and not the menu bar, `web_process_pids` has length 1);
  - `output_added_during_first_run_is_covered_at_once` (`rig_output_add HEADLESS-2`; wallpaper on it within 1 s); `main_output_unplug_moves_the_page`;
  - `done_user_never_sees_it`; `default_rig_env_suppresses_the_overlay` (with `PIKKO_NO_FIRST_RUN=1` there is no `pikko-first-run` surface);
  - `shell_killed_mid_step_resumes_at_same_step` (kill -9 at `Key`; restart; the view's step is `Key`);
  - `shell_killed_during_tour_resumes_the_tour_without_overlay` (state phase `Tour`: no overlay surface, the chip event is sent again);
  - `state_file_never_contains_the_key` (a random key typed into the native field, saved and skipped in two runs: absent from the state file, the whole state dir, the shell log and every `State()` and event dump);
  - `key_goes_through_agentd_only` (agentd saw `SetCloudKey`; `DomInputTypes` has no `password`; no bridge call carried it);
  - `skip_after_typing_stores_nothing` (agentd never saw `SetCloudKey`; the field is empty);
  - `back_clears_the_field`; `device_only_skips_the_key_step`;
  - `only_preset_caps_are_accepted` (7 is refused; 2, 5, 10 work);
  - `model_screen_is_information_only` (the view carries the update note; agentd saw no request during the step);
  - `bring_over_hidden_without_importer`; `location_choice_only_touches_gsettings`;
  - `last_screen_next_enters_tour_frees_the_view_and_is_not_done` (state phase `Tour`, `has_view=false`, one `TourHint` with the chip); `tour_done_sets_done_and_clears_the_chip`;
  - `first_run_view_opens_no_sockets` (`ss -tnp`).
- [ ] **Step 2:** Run `desktop/docker/rig-run.sh desktop/docker/session-tests/run.sh t_firstrun`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Rerun with the whole `run.sh` (SP1's tests, which must not see the overlay) and SP1's memory gate. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: first-run flow in the shell with resumable state, a native key field and an overlay on every output`.

