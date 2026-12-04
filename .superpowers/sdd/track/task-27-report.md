# Task 27: Generated-app runtime (report)

Base 01dd74f. No tests written or run (ruling P36). `cargo check` passes for pikko-app-bridge, pikko-madeapp and pikko-apps-common; `npx tsc --noEmit` and `node build.mjs` pass in desktop/ui. pikko-app-host is Linux/GTK only and was NOT compiled: it has been read, not built.

## Built
- `desktop/apps/madeapp` (crate `pikko-madeapp`, GTK-free): `runtime.rs` (`DataDir`: keys `^[a-z0-9_-]{1,40}$`, value at most 256 KB, at most 200 keys, `<key>.json` in `data/` only, a link in `data/` is never followed: reads refuse it, listings skip it, writes go to a temp file and rename over it), `module.rs` (`MadeAppModule::new(store)` then `bind(id)`, which checks the id against `Store::list`; `content()` serves `made/<id>/<version>/{index.html,app.css,app.js}` read-only from `versions/<n>/` for the bound id and existing versions only; `handle()` answers the four calls; `notify` needs the manifest's `Notify`, text 1 to 200 chars with control characters turned to spaces, at most one banner per 2 s), icon `data/pikko-made-app.svg` (coral #FF8A66 rounded square, white spark).
- app-bridge: `AppCall::{MadeDataGet, MadeDataSet, MadeDataList, MadeNotify}` (namespace `MadeApp`, already allowed only for `AppId::MadeApp`), `AppCall.ts` updated by hand. `decode` lets a made app (and only a made app, and only for `made_data_set`) send up to `MAX_MADE_MESSAGE_BYTES` (256 KB + 1 KB); every other message stays at 64 KB.
- app-host: `apps/madeapp.rs` wraps the module in `AppBackend` (dynamic resolver, banner through the new `pikko_apps_common::notify::banner`, which calls the shell's `org.freedesktop.Notifications` with the app's name); `AppBackend` grows `start_page()` and `window_title()` (defaults change nothing for other apps); `backend_for(app, made)`; `main` refuses `made <id>` when the id is not in the store (exit 1); the GApplication id is `org.pikkoos.MadeApp.a-<id>` so each made app is its own process, with the program name (window class) kept as `org.pikkoos.MadeApp`.
- ui: `src/apps/madeapp/capability.ts` (`window.pikko.data.get/set/list`, `pikko.notify`, frozen and non-configurable) and a fallback `index.tsx`; `build.mjs` builds them to `dist/apps/made/{index,capability}.*` and serves capability.js at `pikko://app/made/capability.js`.
- How a page loads: the view opens `pikko://app/made/<id>/<current>/index.html`; the module adds `app.css`, `capability.js` and `app.js` tags to it (the scan forbids script tags in generated HTML, so the host adds them). The CSP is the host default (`default-src pikko:; connect-src 'none'`), so there is no network.

## Left out
- All tests, rig scripts (`t_madeapp.sh`, `t_madeapp_mem.sh`), `madeapp.spec.ts`, mock-bridge answers (P36).
- Installing the icon (Task 28).

## Concerns
- `MadeAppModule` does not itself implement `AppBackend` (the trait lives in the `pikko-app` binary crate, which a library cannot depend on); the host's `MadeApp` wrapper does.
- Host crate uncompiled; expect a few type errors on first Linux build. Unverified on Linux: that `glib::set_prgname` gives the Wayland window class `org.pikkoos.MadeApp` while the GApplication id carries the suffix, and that the shell's `hidden(b)` action for made apps addresses the per-app bus name.
- The generator's prompt (core/pikko-agent/src/generate/app.rs) does not yet tell the model about `window.pikko`, so generated apps will not call it until it does.
- Memory targets (80 MB visible, 5 MB hidden) are unmeasured.
