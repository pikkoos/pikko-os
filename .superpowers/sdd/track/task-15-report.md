# Task 15 report: Sound page

Base: adc9461. Branch sp4-track. No tests written or run (ruling P36). Checked natively:
`cargo check -p pikko-app-bridge` and `npx tsc --noEmit` in desktop/ui pass. `pikko-settings` and `pikko-app-host`
need GIO/GTK and do not build on macOS, so `backend/sound.rs`, `backend/sound_sys.rs` and the host glue were only read.

## Built
- app-bridge `sound.rs`: `SoundReply { outputs, inputs, apps, volume, muted }`, `SoundDeviceView`, `SoundAppView`,
  `AlertSound` (message, bell, complete; `file()` is the fixed map to `/usr/share/sounds/freedesktop/stereo/*.oga`).
  Calls `SoundList`, `SoundSetVolume`, `SoundSetOutput`, `SoundSetInput`, `SoundSetAppVolume`, `SoundMicTest`,
  `SoundPlayAlert` (namespace `Sound`); event `SettingsEvent::MicLevel { percent }`. ts types in `ui/src/gen/apps`
  written by hand to match what ts-rs would generate.
- Settings `backend/sound.rs`: `SoundPort` trait, `parse_graph` (pw-dump: `Audio/Sink`, `Audio/Source`,
  `Stream/Output/Audio` with `application.name` cleaned, stream volume from `Props`), `peak_level`, `pcm_of`,
  and `Sound` (list, set volume/output/input/app volume, play alert, mic test). Node ids are accepted only if the
  latest list named them (`NOT_LISTED` otherwise). Volume uses shell-core's `set_volume_args` and `parse_volume`.
- Mic test: fixed argv `pw-record --raw --rate 8000 --channels 1 --format s16 --target <node> -`, target is the input
  in use (or the first) from a fresh look. A 100 ms timer takes the samples that arrived, emits one peak level and
  drops them (nothing kept); stops after 100 ticks, on `on:false`, when the tool ends, or when the window closes
  (`AppBackend::flush` for Settings calls `stop_mic`). A final level 0 is sent on auto-stop.
- `backend/sound_sys.rs`: production port over `gio::Subprocess` from `/usr/bin` (no shell, no stdin, 5 s limit,
  4 MiB output cap). `PIKKO_TEST_AUDIO_BIN` override only under the new `test-hooks` feature of pikko-settings
  (enabled by app-host's `test-hooks`).
- Rig fakes in `desktop/docker/rig/audio/` (where the existing wpctl/pw-dump live): new `pw-record`, `pw-play` (log argv,
  refuse anything but the fixed argv/files); `wpctl` also accepts `set-default 70` and `set-volume 80 N% -l 1.0`;
  `pw-dump` stream has `application.name` and a volume.
- UI: `Sound.tsx` + `sound.css`, `pages.ts` ready, shown in `index.tsx`. Volume slider (step 5), output and input
  selects, per-app sliders, mic meter (`role="meter"`, label "Microphone level"), alert preview buttons, empty state
  "No sound output found.". The page polls `SoundList` every 2 s and on focus, sends a volume only from the
  person's own slider input, and drops a list asked for before the person's last change (no echo).

## Deviations
- Fake tools live in `docker/rig/audio/` (existing home of wpctl and pw-dump), not `rig/fakebin/`.
- No `Sound` event: the page polls `SoundList` every 2 s (stops with the page), so a backend push had no source.
- Calls that change something answer with the fresh `SoundReply` rather than nothing.

## Left out (tests and rig, per P36)
`tests/sound.rs`, `settings-sound.spec.ts`, golden, `t_sound.sh`, RED/GREEN runs.

## Concerns
- Unbuilt on Linux here: `sound.rs`, `sound_sys.rs`, `lib.rs` wiring, `app-host` flush. Likely trouble spots if any:
  gio method names (`stdout_pipe`, `read_bytes_future`, `Priority::DEFAULT`), `glib::timeout_add_local`.
- `flush` also fires when the app is hidden, which stops the mic test then too (intended).
- If `pw-record` dies early the page keeps showing its meter until its own 10 s timer ends; the host stops at once.
- Page added under Displays in `index.tsx`, as before, since there is no page switcher yet.
- `.superpowers/sdd/track/task-10-brief.md` shows modified by someone else; not staged.
