# Task 35 report: Printers & scanners page

Base: ddb4539 (sp4-track).

## Built
- app-bridge: `Print*` and `Scan*` calls (namespace `Print`, already allowed for Settings), reply types in `print.rs`, size checks in `decode.rs`; generated TS types written by hand in the ts-rs format (no test run to regenerate them).
- `desktop/apps/settings/src/backend/print.rs`: list (lpstat -r/-p/-d, ink by ipptool), set default (`lpadmin -d`), A4, discover (`ippfind`, unprivileged, 10 s limit), add (`lpadmin -p <made name> -E -v <uri> -m everywhere`), remove (`lpadmin -x`), scanner list (`scanimage -L`), scan to PDF (`scanimage -d <dev> --format=jpeg --resolution 300`, `jpeg_to_pdf`, saved as a new `~/Documents/Scan <timestamp>.pdf`, mode 0600, never over another file), notification with Open (session bus, `ActionInvoked`, opens in the default app).
- UI: `Printers.tsx` (plain states for no CUPS and no printers, Add button, ink with words and not only colour, add/remove ask first in-page, hostile names as text), `pages.ts` ready, `index.tsx`, `small.css`.
- Rig image: `sane-utils poppler-utils` added.

## Left out
- All tests, goldens, fakebin stand-ins, `t_printers.sh` (ruling P36). `PIKKO_TEST_PRINT_BIN` (test-hooks) names a folder of stand-ins for later.
- Real printers and scanner: founder checks (Task 40).
- Adding by model: Ask Settings box, a note on the page points to it.

## Decisions and concerns
- `ipptool` argv is `-t -v -T 5 ...` (Task 5 found `-v` is needed for the parser); the brief listed it without `-v`.
- `ippfind` uses `-T 5` inside a 10 s hard stop; ipp and ipps adverts of one printer show as one row, keeping ipps.
- `lpstat -r` is run first to tell "printing isn't set up" from "no printers" (`lpstat -p` fails with no printers).
- Printer names that are not plain (letters, digits, `_`, `-`, up to 60) are shown but get no buttons and no ink lookup, since cleaning could change the real queue name.
- All `lpadmin` failures show plain words ("This computer didn't let me add the printer. Ask Pikko to help." for add); no tool text.
- The PDF writer is RGB only: a grey or one-channel JPEG is refused with plain words. The scan output is held in memory (cap 200 MiB).
- Not compiled: pikko-settings needs GLib (Linux-only; no pkg-config on this Mac). `pikko-app-bridge` cargo check and `tsc --noEmit` pass. The gio calls (bus_get_future, signal_subscribe, call_future, user_special_dir) were checked by reading gio 0.22 sources only.
- Pre-existing unstaged change to `.superpowers/sdd/track/task-10-brief.md` left alone.
