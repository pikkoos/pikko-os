### Task 35: Printers & scanners page

Runs in the rig (fake `lpstat`, `lpadmin`, `ipptool`, `ippfind`, `scanimage` in `desktop/docker/rig/fakebin/`, logging argv) and the UI image.

**Files:** Create `desktop/apps/settings/src/backend/print.rs`, `desktop/ui/src/apps/settings/pages/Printers.tsx`; Modify `desktop/docker/rig.Dockerfile` (`cups-client cups-ipp-utils sane-utils poppler-utils`; already added in part by Task 5), `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/print.rs`, `desktop/ui/tests/settings-printers.spec.ts`, `desktop/docker/settings-tests/t_printers.sh`.

**Interfaces:**
- **Consumes:** Task 5 (`parse_lpstat`, `parse_ink`, `lpadmin_args_*`, `jpeg_to_pdf`).
- **Produces:**
  - Calls (namespace `Print`): `PrintList` (printers with state, ink levels from `ipptool -t -T 5 ipp://localhost/printers/<name> get-printer-attributes.test`, default marker), `PrintSetDefault { name }` (fixed argv `lpadmin -d <name>`; `name` only from the last list), `PrintSetA4 { name }`, `PrintDiscover` (fixed argv `ippfind` with the flags Task 5 recorded, 10 s timeout, unprivileged, parsed by `parse_ippfind`; `lpinfo` is not used because CUPS lets only administrators list devices, ruling 22; results get host tokens), `PrintAdd { token }` (`lpadmin -p <generated name> -E -v <uri> -m everywhere`, ask-first in-page; if CUPS refuses because the user is not in `lpadmin`, the page says "This computer didn't let me add the printer. Ask Pikko to help." and shows no technical text, ruling 25), `PrintRemove { name }` (asks first in-page), `ScanList` (`scanimage -L`), `ScanToPdf { token }` (fixed argv `scanimage -d <device> --format=jpeg --resolution 300`, then `jpeg_to_pdf`, saved to `~/Documents/Scan <timestamp>.pdf`, notification with **Open**). Adding "by model" is the Ask Settings box (the AI finds the Printer Application by name), not a form.
  - Printer, device and queue names pass through `clean_label` (60).
- [ ] **Step 1: Failing tests:** `print.rs`: `set_default_refuses_name_not_in_list`; `add_refuses_non_ipp_uri`; `scan_output_is_a_valid_pdf` (rig: `pdfinfo` reports one page of A4 size); `generated_queue_name_is_safe`; `lpadmin_refusal_shows_plain_words`; `discover_uses_ippfind_not_lpinfo` (the fake `lpinfo` is not on `PATH` and the test still passes); Playwright `no_cups_shows_plain_state` ("Printing isn't set up on this computer."), `no_printers_found_shows_plain_state_and_add_button`, `low_ink_shows_warning_with_text_not_only_colour`, `hostile_printer_name_is_plain_text`, `remove_asks_first`; golden `settings-printers`; axe clean. `t_printers.sh`: the exact `lpadmin`/`ipptool`/`ippfind`/`scanimage` argv logged for each call; a CUPS-down fake (socket missing) gives the plain state, not an error page.
- [ ] **Step 2:** Run `rig-run.sh cargo test … -p pikko-settings --test print`, `ui-run.sh … settings-printers`, `rig-run.sh … run.sh t_printers`. Expected: FAIL.
- [ ] **Step 3: Implement.** Real printers and scanner are founder-run checks on the reference laptop (Task 40).
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Printers & scanners page`.

