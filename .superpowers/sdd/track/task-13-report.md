# Task 13 report: convert in pikko-app, "Go back to the Ubuntu desktop" in pikko-safe

Base c76efcf. Code commit 65f5b55. Branch sp6-track.

## Built
- app-bridge: `AppId::Convert`, `AppNs::Convert`, `AppCall::Convert { call: ConvertCall }` (wire `{call:"convert", args:{call:"<snake_case>"}}`, matching Task 12's bridge.ts), a fixed `ConvertCall` enum mirroring pikko_convert's. `allowed(Convert, ns)` is `App | Convert` only, so the convert bundle is refused for Files, Agent, Notes, Calc and Viewer calls in decode, before any backend.
- app-host: `apps/convert.rs`, backend over `pikko_convert::ui_backend::UiBackend` (real runner, launcher, journal, progress path), run on a worker thread (`gio::spawn_blocking`). `pikko-app convert` in cli, window title "Make Pikko your desktop", 720x560. Cargo deps on `os/convert` and `os/core`; desktop/Cargo.lock updated by `cargo metadata`.
- UI: gen TS (AppCall, AppId, AppNs, new ConvertCall) edited by hand in ts-rs format; the hand mirror ConvertCall.ts under the convert bundle removed and bridge.ts imports the shared one. build.mjs builds `desktop/apps/convert/ui` into dist/apps/convert (nodePaths so preact resolves) and includes it in the inputs hash (same list in docker/session-tests/shell.sh); tsconfig includes it. `npm run typecheck` and `node build.mjs` pass.
- pikko-safe: `Choice::GoBack` ("Go back to the Ubuntu desktop", last in Tab order), shown only when `pikko-convert --status --json` (fixed argv, read once at start, async) says `can_undo: true` (`can_undo_from` in shell-core; anything else is no). Press runs `pkexec /usr/libexec/pikko/pikko-convert-helper undo` as a fixed argv via gio::Subprocess; pkexec exit 126/127 (prompt closed or refused) is silent, other failure says `NOT_GONE_BACK`. Other card behavior unchanged.
- pikko-convert.desktop: Keywords, StartupWMClass=org.pikkoos.Convert (Exec stays the CLI, which runs `pikko-app convert`); README, cli.rs and pikko-safe.service comments.

## Left out (and why)
- t_safe_back.sh, `convert_bundle_cannot_call_other_namespaces`, Steps 1, 2, 4 (run): founder ruling P36. The permission itself is `allowed()`.
- ts-rs run: gen files edited by hand; ConvertStatus/replies mirrors stay hand-written (their types live in pikko-os-core, no ts-rs).
- t_safe.sh still says "exactly three buttons" (true without a journal); untouched.

## Concerns
1. Not compiled: app-host and pikko-safe are Linux-only (GTK). Checked: app-bridge, shell-core, os/convert cargo check; TS typecheck and build. GTK/gio code read against gio 0.22 sources.
2. Polkit prompt in the safe desktop: no authentication agent exists in this repo. pkexec needs a graphical agent in the session that runs independently of pikko-shell, or the button shows nothing. Founder/SP1 decision.
3. `pikko-convert` has no dependency on `pikko-apps` (which carries `pikko-app convert`); under GNOME the entry prints the existing "app is not installed" message until pikko-apps is installed. Recommends/Depends (pulls pikko-desktop) is a packaging decision.
4. `pkexec` and `pikko-convert` are found through PATH (as rig fakes expect); the helper path is absolute.
