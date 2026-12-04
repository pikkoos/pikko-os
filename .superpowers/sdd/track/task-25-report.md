# Task 25 report: Settings Apps page

Base: 9921f51.

Built: bridge calls AppsDefaultsList/AppsDefaultSet/AppsStartupList/AppsStartupSet/AppsPermissions/AppsRevoke (namespace Apps, size checks in decode.rs, hand-written ts types in ui/src/gen/apps since tests are off); backend `desktop/apps/settings/src/backend/apps.rs` (GIO defaults, autostart writer, portal PermissionStore reader/revoker); `ui/src/apps/settings/pages/Apps.tsx` + `apps.css`; Apps page turned on in pages.ts and mounted in index.tsx.

Files: app-bridge/src/{apps,call,decode,lib}.rs; apps/settings/src/{lib.rs,backend/mod.rs,backend/apps.rs}; ui/src/apps/settings/{index.tsx,pages.ts,pages/Apps.tsx,pages/apps.css}; ui/src/gen/apps/*.

Decisions:
- Browser sets both https and http handlers (https read back); the brief named only https.
- Startup: the brief says system entries are read-only yet "off for a system entry writes a Hidden copy". Resolved: the SYSTEM_ALLOW helpers (keyring, at-spi, user-dirs) are listed as locked and refuse a change; any other system-folder entry can be turned off with a Hidden=true user copy. An existing user entry is switched with Hidden=, never deleted (no data loss). Added an "addable" list so a person can add an installed app.
- Revoke works per table (the devices table covers camera, microphone and speakers together), so the page shows one "Take away" per table with the labels joined.

Left out (P36): all tests, the dbusmock template docker/rig/mocks/permission_store.py, t_apps_page.sh, Playwright spec and golden.

Concerns: pikko-settings cannot compile on this Mac (no pkg-config/glib), so backend/apps.rs was read carefully but not compiled; app-bridge checks and `tsc --noEmit` pass. zbus Lookup deserialises `(a{sas}, v)`; worth a first Linux build.
