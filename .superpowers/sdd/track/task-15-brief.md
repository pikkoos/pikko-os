### Task 15: Sound page

Runs in the rig (a PipeWire-less fake for `wpctl`/`pw-dump`) and the UI image.

**Files:** Create `desktop/apps/settings/src/backend/sound.rs`, `desktop/ui/src/apps/settings/pages/Sound.tsx`, `desktop/docker/rig/fakebin/{wpctl,pw-dump,pw-record,pw-play}` (scripts printing canned output and logging argv); Modify `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/sound.rs`, `desktop/ui/tests/settings-sound.spec.ts`, `desktop/docker/settings-tests/t_sound.sh`.

**Interfaces:**
- **Consumes:** SP1 T18 `services::sound` (fixed `wpctl` argv, `pw-dump` JSON, ids only from the listed nodes).
- **Produces:**
  - Calls: `SoundList` (outputs `Audio/Sink`, inputs `Audio/Source`, per-app `Stream/Output/Audio` with the app's `application.name` cleaned), `SoundSetVolume { percent }`, `SoundSetOutput { node }`, `SoundSetInput { node }`, `SoundSetAppVolume { node, percent }` (ids only from the last list), `SoundMicTest { on: bool }`, `SoundPlayAlert { which: AlertSound }`. Events `Sound { … }`, `MicLevel { percent: u8 }`.
  - Mic test runs fixed argv `pw-record --raw --rate 8000 --channels 1 --format s16 --target <node> -` (flags verified in `pw-cat --help`); the host computes `peak_level(pcm: &[i16]) -> u8` and emits a level every 100 ms, never keeps audio, and stops after 10 s, on `on:false`, or when the page closes. Alert preview runs `pw-play <file>` from the fixed map `message` → `/usr/share/sounds/freedesktop/stereo/message.oga`, `bell` → `bell.oga`, `complete` → `complete.oga`.
- [ ] **Step 1: Failing tests:**
  - `sound.rs`: `peak_level_of_silence_is_0_and_full_scale_is_100`; `set_app_volume_refuses_unlisted_node`; `mic_test_auto_stops_after_10s`; `per_app_name_is_cleaned`; `no_sinks_shows_empty_state_data`.
  - Playwright: `volume_slider_arrow_keys_step_5_percent`; `no_sound_output_shows_plain_empty_state` ("No sound output found."); `mic_meter_has_role_meter_and_label`; golden `settings-sound`; axe clean.
  - `t_sound.sh`: `agentd_volume_change_updates_slider_without_echo` (the fake `wpctl get-volume` changes under the page; the page's slider follows within 2 s and the page issues no `wpctl set-volume` for that change); `SoundSetOutput` logs `wpctl set-default <id>` only for listed ids; mic test logs the exact `pw-record` argv and emits `MicLevel` events (`app_event_count mic_level` rises while on and stops within 1 s of `on:false`).
- [ ] **Step 2:** Run the three. Expected: FAIL.
- [ ] **Step 3: Implement.** Watching uses `pw-dump` polling every 2 s while the page is open (no `pipewire-rs`, per spec 16).
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Sound page with per-app volume and mic test`.

