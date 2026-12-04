### Task 17: Appearance page

Runs in the rig and the UI image.

**Files:** Create `desktop/apps/settings/src/backend/appearance.rs`, `desktop/shell/src/services/{scheme.rs,wallpaper_photos.rs,clock.rs}`, `desktop/ui/src/apps/settings/pages/Appearance.tsx`; Modify SP1 `desktop/shell/src/native/wallpaper.rs` (resolve through `wallpaper::resolve`), `desktop/shell/src/native/icons.rs` (honour `desktop-icons`), `app-bridge`, `pages.ts` (`lock-options` stays off, ruling 18); Test `desktop/apps/settings/tests/appearance.rs`, `desktop/ui/tests/settings-appearance.spec.ts`, `desktop/docker/settings-tests/t_appearance.sh`.

**Interfaces:**
- **Consumes:** Task 2 (`resolve`, `scheme_for`, `ThemePack`), Task 1 keys (`BundledWallpaper` is SP1's `org.pikkoos.shell wallpaper`, validated against `BUNDLED_WALLPAPERS`), Task 9 `pick::pick_file`, SP1 T10 (`Wallpapers::attach`, GSettings `wallpaper`), T14 (colour scheme), T27 (icons).
- **Produces:**
  - `clock::Clock` (trait `now() -> DateTime<Local>`; production = system time; under test-hooks `PIKKO_NOW=<RFC3339>` freezes it): the single time source for `scheme::Driver` and the wallpaper resolver, so Task 17's tests can fake noon and midnight.
  - Calls: `WallpaperPickPhoto` (the host opens a native `gtk::FileDialog` through Task 9's `pick_file`, filtered to images; the file is decoded with gdk-pixbuf, refused over 40 megapixels, scaled to ≤ 3840 px wide and **copied** to `~/.local/share/pikko/wallpapers/<sha256>.jpg`; returns the file name), `WallpaperList` (photos in that folder, host-issued names), `WallpaperRemovePhoto { name }`, `ThemeExport` (native save dialog), `ThemeImport` (native open dialog; parsed with `themepack::parse`, applied through `to_prefs`, which includes `BundledWallpaper` and `WallpaperMode = bundled`); everything else is `PrefsSet`, including the bundled wallpaper (`PrefsSet BundledWallpaper`, closed to the four names). The **lock-screen clock style** row (`LockClockStyle`) is built but hidden by the `lock-options` flag until SP3 reads the key (Cross-plan request 1); there are no other lock-screen options (ruling 21).
  - `scheme::Driver` in the shell writes `org.gnome.desktop.interface color-scheme` (`prefer-dark` or `default`) from `scheme_for(SchemeMode, …)` each minute and on change; `Follow` writes nothing (conversions keep the user's own value).
  - The wallpaper surface re-resolves on `wallpaper-mode`/`slideshow-minutes` change and each minute; per-output `wallpaper-per-output` still wins for bundled names. Memory: only the current image is held, rendered once per output size (SP1 rule).
- [ ] **Step 1: Failing tests:**
  - `appearance.rs`: `photo_over_40_megapixels_refused`; `photo_is_copied_not_linked_and_named_by_hash`; `import_pack_applies_only_validated_prefs`; `import_pack_sets_bundled_wallpaper_key_and_mode`; `remove_photo_falls_back_to_bundled`; `lock_clock_row_hidden_while_flag_off`.
  - Playwright: `accent_swatches_are_a_radio_group`; `text_size_slider_steps`; `wallpaper_modes_show_only_relevant_controls`; goldens `settings-appearance`, `settings-appearance-photo`; axe clean.
  - `t_appearance.sh`: `scheme-mode dark` writes `color-scheme prefer-dark`; `follow` leaves a pre-set `prefer-light` untouched; `wallpaper-mode time-of-day` at a faked clock (`PIKKO_NOW=…`, Task 17's `Clock`) shows the `night` pixel (ΔE ≤ 3 against the SP1 reference) and at noon the `sunrise` one; `slideshow` with two photos rotates after `slideshow-minutes` (test tick); `desktop-icons false` removes the icons from the AT-SPI dump; after switching away from a 4000×3000 photo the shell's PSS returns within 5 MB of before.
- [ ] **Step 2:** Run `rig-run.sh cargo test … -p pikko-settings --test appearance`, `ui-run.sh … settings-appearance`, `rig-run.sh … run.sh t_appearance`. Expected: FAIL. (The photo and theme dialogs use `PIKKO_TEST_PICK` in the rig; the real dialogs are checked at Task 21.)
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Appearance page, scheme driver and wallpaper modes`.

