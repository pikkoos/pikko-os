# Task 39 report: Updates & recovery page

Base: 69bfdcf.

Built
- `UpdatesPort` trait, `UpdateMode`, `UnavailablePort` (real SP4 port: the plain sentence, every write refused in plain words) in `desktop/apps/settings/src/backend/updates.rs`. The backend validates the window (whole hours, start at least 1 hour before end, same day) and only rolls back an id that the port's own history lists with `can_go_back`.
- Bridge: `UpdatesInfo`, `UpdatesSetMode`, `UpdatesSetWindow`, `UpdatesRollback` calls (namespace Sys) and reply types in `desktop/app-bridge/src/updates.rs`; ts-rs files written by hand in `ui/src/gen/apps/` to match.
- Page `desktop/ui/src/apps/settings/pages/Updates.tsx`: unavailable shows only the sentence; available shows mode choice, 1-5 AM window steppers (clamped so start stays at least 1 hour before end), waiting list with "What's new", history with "Go back to before this update" and the in-page confirm with the exact sentence, safety kind from the port, safe steps, major upgrade card. "Go back to the Ubuntu desktop" is not shown (SP6). Page switched on in `pages.ts`, mounted in `index.tsx`.
- `chrono` added to pikko-settings (Cargo.toml, Cargo.lock).

Left out
- All tests, goldens, rig script (ruling P36).
- Default window 1-5 AM is what a port should report; the page shows whatever the port reports.

Checks
- `cargo check -p pikko-app-bridge` and `npx tsc --noEmit` pass. pikko-settings can't build on macOS (no pkg-config/gio); diff read by eye.

Concerns
- The Gen TS files were hand-written, not exported by ts-rs; regenerate on Linux to confirm they match.
- Window is whole hours on the wire; a port with minute-level windows would lose the minutes in the page.
