# Task 39: Photos module and UI

Base: b2f3793.

## Built
- `desktop/apps/photos` (crate `pikko-photos`): `PhotosModule` with a background low-priority scan thread
  (resumes at each start, only new or changed files are looked at, cancelable, progress for the
  "Looking through N photos..." line), groups by month or place, paged lists (limit 200), thumbnail cache with
  one low-priority worker, viewer image (long edge 2,400), edit preview, save-a-copy through `save_copy`,
  path re-resolution under `~/Pictures` on every use. No network, no agentd.
- `desktop/app-host/src/apps/photos.rs`: `PhotosApp` behind `AppBackend`; serves `photos/thumb|view|preview/<id>`
  through `dynamic()`; delete goes to the freedesktop Bin through GIO (`trash_future`), never removes, no approval;
  wired in `backend.rs`, `mod.rs`, `Cargo.toml`.
- `desktop/app-bridge`: additive `AppCall` Photos variants, `PhotoGroupBy`, `PhotoCrop`, `PhotoEdits`, list limit check
  (<= 200); TS bindings in `ui/src/gen/apps` written by hand (ts-rs export is a test, not run).
- `desktop/apps/photos-core` (additive): `Index::get`, `edits::view_jpeg`, `PlaceIndex::empty`, `month_group`,
  `place_key`, `place_title` (groups() now uses them).
- UI `desktop/ui/src/apps/photos/{index,Library,Viewer,Editor}.tsx`, `types.ts`, `photos.css`; `build.mjs` names the app.
  Virtualised grid, arrows/zoom/info/rotate/edit/delete in the viewer, editor with rotate, crop, brightness, contrast,
  saturation, Auto, Save a copy, 300 ms debounced preview, static "Edits happen on this device".

## Checks
`cargo check -p pikko-app-bridge -p pikko-photos-core -p pikko-photos` and `tsc --noEmit` + eslint on the app pass.
`pikko-app-host` does not build on macOS (no pkg-config/GTK), so `photos.rs` was only read carefully, not compiled.

## Left out (P36)
`photos.spec.ts`, `t_photos.sh`, `t_photos_big.sh`, goldens, axe, RED/GREEN and rig runs.

## Deviations and concerns
- The bridge forbids floats, so edits cross as `PhotoEdits` (crop in hundredths of a percent) instead of `EditStack`;
  the host converts.
- Extra calls beyond the brief: `PhotosScanCancel` (the Cancel button); scan state rides on `PhotosGroups`/`PhotosList`
  replies (a list with limit 0 is the cheap poll).
- Viewer Rotate opens the editor with one quarter turn applied (no unsaved view-only rotation).
- `photos-core` `heic` feature is not enabled for the app host, so HEIC photos are not listed until the package
  build enables it (libheif-dev in the build image). Founder/packaging call.
- Group keys are `month:<title>` / `place:<title>`; two places with the same name, region and different country share a title.
- Dynamic thumbnail fallback decodes one image on the window thread when the worker has not got to it yet.
- `Cargo.lock` changed (new member, libc on Linux).
