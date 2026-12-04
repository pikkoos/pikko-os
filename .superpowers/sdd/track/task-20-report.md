# Task 20 report: first-run screens and the ask-bar tour

Base: 15e9b22

## Built
- `desktop/ui/src/surfaces/firstrun/`: the page (`index.tsx`, `firstrun.css`) and one file per step in `steps/` (Where, Key, Model, Privacy, BringOver, plus shared `types.ts`). Built by `build.mjs` into `dist/firstrun/` (title "Set up Pikko" added to its table; the host already serves `firstrun`).
- Page: opaque sunrise gradient (so the menu bar and dock do not show through the overlay), a glass card, the counter "{index+1} of {steps.len()}" in Plex Mono, title, step content, error line (role alert), then primary, Skip, Back in that DOM order (Back sits at the left by CSS `order`). The title takes focus on each new screen. Esc is only prevented: no call, no change. The last shown screen's primary reads Finish and calls `first_run_next`; Skip is absent on Model; Back is absent on the first screen. Next/Skip/Back are ignored while one is in flight.
- Where: two radio cards with the Control centre's explanation words (same strings as `control/index.tsx`); arrows move and pick; sends `first_run_set_places`.
- Key: no input element; a slot box placed with `surface_set_native_slot` ("key") and kept lined up on resize; three radio presets "$2/$5/$10 a month" (default 5) sending `first_run_set_cap`; Save key calls `first_run_save_key` and shows its reply text or refusal.
- Model: `model_note` only, Continue, no Skip, no choices.
- Privacy: switch "Use my location for weather" (`first_run_location`), read-only "Time zone: ..." line, "Crash reports stay on this computer."
- Dock (`dock/index.tsx`, `dock.css`): on `tour_hint` shows the chip with a pointer toward the ask bar and a small dismiss button; Enter or click on the chip fills the ask bar with "Make the text bigger" and sends it. The first `agent_card` reply or the dismiss button ends the tour and sends `first_run_tour_done` once. A null chip from the host clears it without echoing. The chip hides while a card or the suggestion chips are shown.

## Left out
- All tests, goldens, rig `t_tour.sh`, CI runs (P36).
- No typecheck/eslint run: `desktop/ui/node_modules` is empty on this checkout and installing would need the network. Reviewed by reading.

## Concerns
- Bring things over: the bridge has no call to start the importer, so the screen only explains it (copy is mine); the brief gave no wording. A founder or later task may want a Start button and a call.
- The sunrise is a CSS gradient, not a wallpaper image (the page has no wallpaper asset; the greeter and lock also draw their own).
- Key step: the native field takes the keyboard when placed, so Tab order from the title to the field depends on the host.
- Types were checked by eye only; expect a possible small fix on the first build.
