# Task 21 report: hardware check screen and app wiring

Base fd0303f. Branch sp6-track.

## Built
- `os/hwcheck/src/ui_backend.rs`: `HwCall { Run, RunSleepTest, SaveResults }`, `UiBackend` (keeps the last results), `HwReply { Results(json rows), Text(String) }`, `SAVE_NAME`. `SaveResults` returns the text of the last check (never anything from the page); with no check yet it says to check first. `verdict_label` made `pub(crate)`.
- app-bridge: `AppId::HwCheck` (org.pikkoos.HwCheck), `AppNs::HwCheck`, `AppCall::HwCheck { call: HwCall }` (wire `{call:"hw_check", args:{call:"run"|"run_sleep_test"|"save_results"}}`), `allowed(HwCheck, ns)` is `App | HwCheck` only. TS gen files (AppId, AppNs, AppCall, new HwCall) edited by hand in ts-rs format.
- app-host: `apps/hwcheck.rs` (checks run on a worker thread). Save results: the host opens its own native Save window (gtk4 FileDialog, modal over the app window, offered name pikko-hardware-check.txt); the person picks the place; the host writes with `replace_contents` (temp file then rename, no partial file). Page gets `{saved: bool}` only; closing the window gives `saved:false`. `pikko-app hwcheck` in cli, title "Hardware check", 760x680. Cargo dep on `os/hwcheck`; desktop/Cargo.lock updated by `cargo metadata`.
- UI `desktop/apps/hwcheck/ui` (index.tsx, hwcheck.css, src/bridge.ts, src/replies.ts): runs the check on open; 15 rows each with a mark, a verdict word ("Works", "Works after a fix", "Won't work yet") and the plain words; "Check again"; "Test sleep and wake" asks first inline (focus on "Not now"); "Save results"; the note "Results stay on this computer." The page sends no path, URL or text. Built by `desktop/ui/build.mjs` into dist/apps/hwcheck (list, TITLES, inputs hash, tsconfig and shell.sh hash list updated). `npm run typecheck` and `node build.mjs` pass.
- Autostart: Task 19's `pikko-live-hwcheck.service` already runs `pikko-app hwcheck` once on the first live login; nothing to change. Added `os/live/pikko-hwcheck.desktop` (and install.list line, README note) so it can be opened again.

## Left out (and why)
- Playwright tests, golden, Steps 1, 2, 4: founder ruling P36.
- ts-rs run: gen files edited by hand.

## Concerns
1. Not compiled: app-host is Linux-only (GTK). `cargo check` passes for pikko-hwcheck (plus clippy) and pikko-app-bridge; the GTK code was read against gtk4 0.11.5 / gio 0.22 sources (`FileDialog::builder().initial_name`, `save_future`, `DialogError::Dismissed`, `replace_contents_future`).
2. Sleep test: `rtcwake` needs root or rtc permission in the live session; if it is refused the row says it could not be tested (Task 20 behaviour).
3. The launcher is shipped by pikko-live; `pikko-app` comes from pikko-apps, which pikko-os already depends on, but pikko-live itself does not depend on it (the image installs both).
