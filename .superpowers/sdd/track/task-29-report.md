# Task 29 report: App store module and UI

Base: 457330e (sp7-track).

## Built
- `pikko-app-bridge`: ten `Store*` calls (`StoreRefresh`, `StoreSearch`, `StoreDetail`, `StoreInstall`, `StoreRemove`, `StoreInstalled`, `StoreWebAppAdd { name, site }`, `StoreWebAppRemove`, `StoreMadeApps`, `StoreMadeRemove`) in namespace `Store`, typed `Source`, size limits in `decode::check_store` (query 100 chars, id 200, site 2 KB). `ui/src/gen/apps/AppCall.ts` updated by hand. New dependency on the pure crate `pikko-appsrc`.
- New crate `desktop/apps/store` (`pikko-store`, GTK-free, checked natively): `StoreModule` runs `pikko-appsrc-helper` (fixed argv, 16 MB output cap, timeouts, killed on drop), merges with `merge`, returns at most 30 rows with `Entry { source, source_label, id, name, summary, icon, verified, size_text }`, "Also in" alternatives, made apps and pinned websites as local rows. Detail via helper `plan` (strong permissions first, "needs the Snap service"). `AppRef::parse` runs before anything else (a bad id sends nothing to agentd). Install and remove go through the `Invoker` (`apps.install`, `apps.uninstall`, `apps.remove_made`): event connection opened first, `approval::present` to the dock, decline if the dock can't show it, one question at a time, a background task waits for `ApprovalSettled` (45 min cap, then declines) and pushes a `settled` event ("Installed.", "Not installed.", agentd's plain message) with the re-read installed list. Icons: files from the helper's cache are checked as PNG/JPEG (1 MB cap) and served as `pikko://app/store/icon/<token>`, otherwise the generic icon. Websites: Task 14's `validate/write/list/remove` with plain-word errors, no approval. Offline and "The Snap Store can't be reached right now." lines come from the helper's `source_error` lines.
- `pikko-app-host`: `apps/store.rs` wraps the module as an `AppBackend` (own 1-thread tokio runtime, events pumped to the window, icons via `dynamic`); `backend_for` wires `AppId::Store`; `app_ready` carries `launch.detail` for `--detail`. `test-hooks` of the host enables the store's `PIKKO_APPSRC_HELPER` override (never in packages).
- UI `desktop/ui/src/apps/store/{index,Browse,Detail,Installed,WebApp}.tsx`, `types.ts`, `store.css`; `build.mjs` title. Tabs Discover, Installed, Made for you, Websites. Install button disables on first click (ref set before the call), "Waiting for your OK in the dock", declined/failed words from the host, keyboard-only flow with native buttons, all text as JSX text.

## Checks
`cargo check -p pikko-app-bridge -p pikko-store`, `npx tsc --noEmit`, `npx eslint src/apps/store` all clean. app-host (GTK) not compiled on this Mac; reviewed by reading.

## Left out
- All tests, goldens, the rig script `t_store.sh`, Playwright spec (ruling P36).
- "Edit in OnlyOffice" prompts (Task 36).
- Discover shows suggestion chips until the first search (the helper refuses an empty query), not a featured list.

## Concerns
- agentd does not read `PIKKO_APPSRC_HELPER`, so a rig test must fake the helper path for the store only.
- `Settled::Approved` re-reads installed by running the helper `installed`, which can take a few seconds; the notice shows first only after that finishes.
- Snap icons: only files the helper already cached are shown; nothing is fetched by the page.
