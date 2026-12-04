# Task 26 report: SP7 apps on SP5's host

Base: c0274a9 (before the sp5-track merge, commit 49bc891).

## Built
- Merged sp5-track into sp7-track (merge commit, conflicts resolved keeping both sides: agentd/service wiring, ipc requests and tests, tiers, tools, Cargo members, rig Dockerfile; SP5's colliding task-5/6/7/13 reports kept as `sp5-task-N-report.md`). Two merge-fallout compile errors fixed (`Outcome::Done.result` in tools/files.rs and tests/suggest.rs).
- `pikko_ipc::INVOCABLE` (moved from pikko-agent; `pikko_agent::service::INVOCABLE` re-exports it) so apps can check their lists.
- app-bridge: `AppId::{Store, Docs, Sheets, Slides, Photos, Music, MadeApp, Camera}` with `app_id()`, `AppNs` of the same names, and `allowed` rows of `App` plus own namespace only (no `Agent`). `TokenTarget` moved here from app-host (re-exported there) so the common crate can use it. ts bindings AppId.ts/AppNs.ts updated by hand.
- app-host: command line grows `store [--detail <source>:<id>]` (AppRef::parse), `docs|sheets|slides|photos|music [FILE_OR_URI...]`, `made <id>` (id `^[a-z0-9-]{3,40}$`); everything else still exits 2. `Launch` carries `detail` and `made`. Window titles for the new apps. `AppCtx` implements `PathCtx`.
- New crate `desktop/apps/common` (pikko-apps-common): `invoker` (fixed lists, check against own list and INVOCABLE before any write, `InvokeReply`, typed arg builders that resolve tokens to paths), `approval` (`present` via `Shell1.ShowApproval`, `open_events` before Invoke, `wait_settled`), `dialogs` (Chooser trait, `GtkChooser` behind feature `gtk`, open/save return tokens), `tokens` (`resolve_path`, save targets, roots and symlink checks), `chunks` (Assembler with all limits).
- Shell: `Shell1.ShowApproval(json: s)` (SP1 Task 13 landed without it): strict parse in shell-core `parse_show_approval` (16 KB, unknown fields refused, line caps), `Host::show_pushed_approval` queues it on the dock like an agentd-pushed approval; Approve then goes from the shell's connection.
- Desktop entries for AppStore, Docs, Sheets, Slides, Photos, Music, MadeApp (template, NoDisplay), Camera; `pikko-mime.xml`; deb assets for all but Camera.

## Left out
- All tests and the rig script (ruling P36).
- Camera's desktop entry is not in the pikko-apps deb (its binary is Task 43's).
- The dock card's text for "Install Test App" etc. is whatever agentd sends; no UI changes were needed in `ui/src/surfaces/dock`.

## Concerns
- Nothing GTK-based (app-host, shell, `gtk` feature of the common crate) could be compiled on this Mac; those diffs were reviewed by reading. Checked natively: core workspace `cargo check --workspace --tests`, desktop `pikko-app-bridge`, `pikko-apps-common`, `pikko-shell-core`.
- `Assembler::begin` returns a `Result` (the brief's tests need refusals).
- The made-app template's `Exec=pikko-app made "<id>"` is quoted so desktop-file-validate should accept it; not validated here (tool missing).
- `ShowApproval` can be called by any process on the session bus; it only queues a card, and Approve can answer only an id agentd actually holds.
