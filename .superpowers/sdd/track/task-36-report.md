# Task 36 report: OnlyOffice handoff

Base: 8433fdc. No tests written or run (ruling P36); `cargo check -p pikko-office -p pikko-app-bridge` and `npx tsc --noEmit` in desktop/ui pass. app-host is Linux-only (glib) and was not compiled; its three edits are the same pattern as the neighbouring `*Export` arms.

## Built
- `desktop/apps/office/src/onlyoffice.rs`: pure `handoff_argv(app_id, dir, file)` (fixed `run --user org.onlyoffice.desktopeditors <file>`; empty when the file is not directly in the handoff dir, has `..`, or the app id differs), `handoff_dir`, `supported_on` (x86_64 only), `store_argv` (`store --detail flatpak:org.onlyoffice.desktopeditors`), and `Handoff` (check / open / install). Open: arch check, installed check through `pikko-appsrc-helper installed`, export via `pikko-export` to `$XDG_RUNTIME_DIR/pikko/office-handoff/` (0700, numbered names, never overwrites), then `flatpak run` detached. Not installed: nothing exported, reply `not_installed` with the brief's install text. Install only launches the store detail page; the install itself stays the store's normal path.
- `AppCall::{Docs,Sheets,Slides}EditInOnlyOffice { step }` with `HandoffStep { check, open, install }` (bridge, namespaces, ts types by hand to match ts-rs output), module methods `edit_in_onlyoffice`, host dispatch arms.
- UI: shared `desktop/ui/src/apps/office/OnlyOffice.tsx` (+css) used by the Docs, Sheets and Slides top bars. Hidden where unavailable; click shows "This opens a copy ..." with Open a copy / Cancel; saves first; install prompt "Heavy editing uses OnlyOffice. It's about 400 MB. Install it?" with Install / Not now.

## Left out / differences
- Tests, RED/GREEN steps and CI runs skipped (P36): onlyoffice.rs tests, onlyoffice.spec.ts.
- Brief says modify `Toolbar.tsx` of each app; only Docs has one and its export buttons live in `index.tsx`, so the button sits beside Export in each app's `index.tsx`.
- Brief says "one variant each" and a hidden button on arm64; I used one variant with a `step` field (check/open/install) so the page can learn availability and launch the store without a path or program.
- `handoff_argv` returns `Vec<String>` per the brief; an outside file yields an empty vec (callers refuse).
- `uname -m` is read as `std::env::consts::ARCH`.

## Concerns
- Install/`flatpak`/`pikko-app` programs are fixed absolute paths (/usr/bin/...) assumed from packaging.
- Handoff copies stay in the runtime dir until logout (not synced back, v1).
