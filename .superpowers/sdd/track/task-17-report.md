# Task 17 report: Appearance page

Base: 9206a40. Branch sp4-track. No tests written or run (ruling P36). Checked natively: `cargo check -p pikko-syscore
-p pikko-app-bridge` and `npx tsc --noEmit` in desktop/ui pass; the Linux-only crates (`pikko-settings`, `pikko-app-host`,
`pikko-shell`) were only read and run through rustfmt. `Cargo.lock` was edited by hand (settings gains `gdk-pixbuf`, already in
the lock); `cargo metadata --offline --locked` accepts it.

## Built
- syscore `wallpaper.rs`: `is_photo_name` (64 hex + `.jpg`), `list_photos`, limits (40 MP, 3840 px, 100 photos).
- app-bridge: calls `WallpaperPickPhoto`, `WallpaperList`, `WallpaperRemovePhoto { name }`, `ThemeExport`, `ThemeImport` (namespace
  `Wallpaper`); ts `AppCall.ts` updated by hand.
- Settings `backend/appearance.rs`: `Appearance` with photo copy (header size check before decode, 40 MP refusal, embedded
  orientation applied, alpha flattened on white, scaled to <= 3840 wide, re-encoded as a new JPEG = a copy, named by SHA-256,
  written to a temp name then renamed, dir 0700, decode off the main loop), `list`, `remove_photo` (also sets mode back to
  bundled when the removed photo was showing), `thumbnail`, `export_theme`, `import_theme` (`themepack::parse`, applied through
  `Prefs::set`, all or none with roll-back). `Prefs::set` now refuses a `WallpaperPhoto` that is not a host-issued name.
- app-host `settings.rs`: native dialogs through `pick` (image chooser, save dialog, open dialog; new `pick::save_file`, also under
  `PIKKO_TEST_PICK`), theme file read capped at 16 KB; `dynamic()` serves `settings/wallpaper/bundled/<name>.svg` and 320 px
  thumbnails of kept photos (host-issued names only, small in-memory cache).
- Shell `services/clock.rs`: `Clock` trait, `SystemClock`, `system_clock()` (test-hooks: `PIKKO_NOW` RFC 3339 freezes it),
  `zone_view()` (zone time plus sunrise/sunset). `services/scheme.rs`: `Driver` writes `color-scheme` (`prefer-dark`/`default`)
  at start, each minute and on `scheme-mode` change, writes only when different, `follow` writes nothing. `services/wallpaper_photos.rs`:
  folder, list, plain-file-only path, cover render of a photo at screen size.
- `native/wallpaper.rs`: choice goes through `wallpaper::resolve` (mode, photo, slideshow list, minutes, clock, sun); per-output bundled
  entry still wins; re-resolves on appearance key changes and every minute (`PIKKO_WALLPAPER_TICK_S` under test-hooks); only the
  current picture is kept; a missing/unreadable photo shows the bundled picture. Shell picker picking for all screens sets mode to bundled.
- `native/icons.rs` + host: `desktop-icons` off detaches the icons; a settings watch puts them back.
- UI `Appearance.tsx`/`appearance.css`: light/dark/auto/leave, accent radio group (10 swatches, arrow keys), text-size slider in 8
  steps, wallpaper mode with only the relevant controls, photo list with remove, slideshow minutes, desktop icons switch, theme
  save/use, lock clock row behind `LOCK_OPTIONS = false` in `pages.ts`. Page marked ready.

## Left out (P36)
`tests/appearance.rs`, `settings-appearance.spec.ts` and goldens, `t_appearance.sh`, RED/GREEN runs.

## Concerns
- Nothing here was compiled on Linux: gdk-pixbuf, gio and gtk4 calls (`spawn_blocking`, `GdkCairoContextExt::set_source_pixbuf`,
  `compute_checksum_for_data`) are written from the crate sources and need a first Linux build.
- The slideshow uses every photo in the folder (no separate list key exists); order is by name.
- Under a frozen `PIKKO_NOW` the slideshow never advances (it reads the same clock); a rig must advance the clock itself.
- A photo that failed to draw is not retried until a setting changes or the screen changes.
- Cursor size and the other theme-pack fields have no controls on this page (cursor size is Accessibility's, Task 19).
