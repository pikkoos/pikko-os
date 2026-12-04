# Task 12 report: "Make Pikko your desktop" UI bundle

Base 1b8ab4f. Branch sp6-track.

## Built
- desktop/apps/convert/ui/index.tsx: the six screens in spec 9.6.7 order plus a failure screen. Heading takes focus on every screen. After Convert the page polls Status once a second and reads the helper's Progress lines; no password field exists anywhere (Ubuntu's own prompt asks). Text goes in as JSX text nodes only.
- screens/: Changes (3.2 table, two columns), Checks (Refusal::words() each shown; Next and Convert disabled while any refusal exists or checks have not run), Snapshot, Convert, ProgressScreen, Done ("Restart into Pikko"), Failed (says what was undone from the journal state; Undo if undoing did not finish), Heading.
- convert.css, src/bridge.ts (one `convert` namespace, body `{call:"convert", args:{call:<ConvertCall>}}`), src/gen/ (ConvertCall, ConvertStatus, replies).
- os/convert/src/ui_backend.rs: the Preflight reply gains `snapshots: bool` (root is btrfs), additive; `cargo check -p pikko-convert` passes.

## Left out (and why)
- Tests, goldens, axe, Playwright, eslint run, mock bridge: founder ruling P36.
- ts-rs generation: not done. ConvertCall has no serde/ts-rs derives and JournalState/RemovalOffer live in pikko-os-core; src/gen/ is hand-written mirrors. Task 13 (host wiring) should replace them with the export.
- Build wiring: desktop/ui (SP1 Task 8) is not on sp6-track, so nothing was type-checked and the bundle imports it by relative path (../../../ui/src/apps/_shell, lib/components/Button). build.mjs only builds desktop/ui/src/apps/*; the brief's location desktop/apps/convert/ui needs an entry added there at integration. No `.btn` base style lives in lib, so convert.css defines it.

## Concerns
1. Snapshot screen (3) is future tense before converting ("A snapshot will be taken first") because the snapshot does not exist yet; the brief's exact strings ("A snapshot was taken", "This computer has no snapshots, so undo uses the saved list of changes") are used from ConvertStatus.snapshot (Done) and when the disk cannot snapshot.
2. The wire (`convert` namespace, snake_case call names, Reply {ok, err}) is my choice; Task 13 must match it or change bridge.ts.
3. If the password window is closed, the helper never starts; the page offers "Try again" after 20 s. A stale progress line from an earlier run is ignored until the file is emptied or changes.
4. Nothing was compiled for the TS side.
