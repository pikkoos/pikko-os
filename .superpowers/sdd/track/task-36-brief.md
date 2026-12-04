### Task 36: OnlyOffice handoff

Spec 7.8: "heavy office editing: OnlyOffice (Flatpak)". Not preinstalled: about 416 MB plus runtime, x86_64 only (my call; arm64 not verified).

**Files:**
- Create: `desktop/apps/office/src/onlyoffice.rs`; modify `desktop/ui/src/apps/{docs,sheets,slides}/Toolbar.tsx`.
- Test: `desktop/apps/office/tests/onlyoffice.rs`, `desktop/ui/tests/onlyoffice.spec.ts`.

**Interfaces:**
- **Consumes:** Tasks 12 (`pikko-appsrc-helper installed`), 29 (the store opens on a detail page), 33-35 (the three toolbars), 26.
- **Produces:**
  - `AppCall` (namespaces `Docs`/`Sheets`/`Slides`): `…EditInOnlyOffice` (one variant each). The module exports the current document to a temp copy (docx, xlsx or pptx, via `pikko-export`) in `$XDG_RUNTIME_DIR/pikko/office-handoff/`, then runs fixed argv `flatpak run --user org.onlyoffice.desktopeditors <that file>`. If not installed: the UI says "Heavy editing uses OnlyOffice. It's about 400 MB. Install it?" and **Install** launches `pikko-app store --detail flatpak:org.onlyoffice.desktopeditors`, which opens the App store on that app's page, where the normal install runs through `apps.install` and the dock approval (the Docs, Sheets and Slides modules have no install right of their own, Task 26's lists). Not offered where `uname -m` isn't `x86_64`: "OnlyOffice isn't available on this computer."
  - `pub fn handoff_argv(app_id: &str, file: &Path) -> Vec<String>` is pure and tested; the file must lie in the handoff directory.
  - The handoff copy is **not** synced back (v1); the UI says "This opens a copy" in the confirmation text.
- [ ] **Step 1: Failing tests:** `handoff_argv_is_fixed_and_file_in_handoff_dir`; `file_outside_handoff_dir_refused`; `arm64_hides_the_button`; `not_installed_offers_install_with_size_text`; `install_button_launches_the_store_detail_with_a_fixed_argument`; `onlyoffice.spec.ts`: `edit_button_text_says_opens_a_copy`; `install_prompt_opens_the_store_page`.
- [ ] **Step 2:** Run `cargo test --manifest-path desktop/Cargo.toml -p pikko-office --test onlyoffice` and `desktop/docker/ui-run.sh npx playwright test onlyoffice`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Rerun. Expected: PASS (macOS for the Rust test).
- [ ] **Step 5: Commit** `desktop: edit a copy in OnlyOffice, installed on demand`.

