# Task 41 report: Music module and UI

Base: bbddebd. Branch sp7-track. No tests, rig, Docker or Playwright were run (ruling P36).

## Built
- `pikko-music` crate (`desktop/apps/music`): `MusicModule` owns the index of `~/Music` (own scan connection, low priority, skipped when the folder is missing so an unplugged drive never empties the index), the engine and queue (via music-core's `Deck`), shuffle (original order restored on off), repeat, volume, seek (clamped inside the song), a play count per song start for "On repeat", and album art read only from embedded tags (front cover preferred, <=16 MB input, decode limits, <=512 px JPEG, small cache). It implements `MixSink` and serves MPRIS plus `org.pikkoos.Music1` on a thread of its own (`serve_bus`); the mix door is the unchanged `Music1Service`.
- app-bridge: `MusicMixes`, `MusicPlayMix`, `MusicSearch` (<=100 chars, checked in decode and again in the module; <=100 results), `MusicPlay`, `MusicPause`, `MusicResume`, `MusicNext`, `MusicPrevious`, `MusicSeek`, `MusicVolume` (<=100), `MusicQueue`, `MusicShuffle`, `MusicRepeat`, `MusicRescan`; enums `MixName`, `Repeat`; namespace mapping. TS bindings were written by hand to match what ts-rs emits (no test run to regenerate): `AppCall.ts`, `MixName.ts`, `Repeat.ts`.
- music-core (additive): `Queue::position`, `Deck::queue`, `Deck::set_queue`.
- app-host: `apps/music.rs` (`MusicApp`, no Invoker, `MusicPlayMix` calls the engine directly, `pikko://app/music/art/<id>` dynamic responses), wired in `backend.rs`, `apps/mod.rs`, Cargo.
- UI: `index.tsx`, `Mixes.tsx`, `NowPlaying.tsx`, `Library.tsx`, `types.ts`, `music.css`, `build.mjs` title. Tag text is drawn as text nodes with `dir="auto"`; mix tiles say "Made on this device"; seek slider is a native range with label "Seek" and spoken value text; tabs are keyboard operable.
- `desktop/apps/music/data/org.pikkoos.Music1.service` (`Exec=pikko-app music`; packaging is Task 28).

## Left out (P36 / not in this task)
- `music.spec.ts`, `t_music.sh`, goldens, axe run, `appmem_gate`, the agentd lock-screen checks, and the commands in steps 2 and 4.
- Packaging of the .service file (Task 28 ships it).

## Checks run
- `cargo check -p pikko-app-bridge`, `cargo check -p pikko-music-core --features bus`, `npx tsc --noEmit` and eslint on `src/apps/music` in desktop/ui: clean.

## Concerns
- `pikko-music` and `pikko-app` need GStreamer and GTK and were NOT compiled here (no pkg-config on this Mac). Expect to fix small compile errors on the first rig build (lofty 0.22 picture API and image 0.25 `ImageReader::limits` are the likeliest spots).
- "Playback continues when hidden" relies on the backend (and so the module) living for the process, which `backend_for` does today; not exercised.
- The web page polls `music_queue` every second while visible; no push events exist for it.
- Album art URL is always offered; a song without a picture answers 404 and the page shows a note glyph.
