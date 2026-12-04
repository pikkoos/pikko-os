# Task 34: Sheets app

Base: 27e54c8. Built under ruling P36 (no tests run or written).

## Built
- Module `desktop/apps/office/src/sheets.rs`: workbook session per window, formula engine use, cell set/format/window (capped 60x30), apply (all-or-none, max 500, re-validated), charts, save/autosave/recover, xlsx/pdf export, `ask` (range capped at 20 KB, edits re-checked with `validate_cell_input`, over 500 refused).
- Bridge: `AppCall` Sheets namespace, decode limits, generated TS types.
- Host: `desktop/app-host/src/apps/sheets.rs` backend, wired in `backend.rs`, `apps/mod.rs`, launch token for Sheets in `window.rs`.
- UI: `desktop/ui/src/apps/sheets/{index.tsx,Grid.tsx,FormulaBar.tsx,Charts.tsx,Ask.tsx,sheets.css,types.ts}`; `build.mjs` title. Virtualised grid (at most 40x12 = 480 cells in the DOM), formula bar showing `input`, unsupported-function message that keeps the text, errors as text, Indian grouping comes from the module's `rupee_lakh` format, arrows/Enter/Tab/F2/Page keys, AI diff list with where-tag, Apply as one undo step (Ctrl+Z), plain refusal card.

## Left out
- All tests, goldens, rig script, perf measurement (P36).
- Sheet tabs are shown only when a workbook has more than one sheet; no add-sheet call exists in the brief.

## Checks
`cargo check -p pikko-office -p pikko-app-bridge` and `npx tsc --noEmit` clean; `node build.mjs` builds. app-host (GTK) not compiled on macOS.

## Concerns
- Undo is page-side (inverse edits via `sheets_apply`), not engine-side; it is cleared on open/new/sheet switch.
- app-host wrapper unchecked by a compiler here.

## Fix round 1

- SheetsModule::window: row0/col0 clamped to the grid before the range scan, so out-of-range starts give an empty window instead of an inverted BTreeMap range panic under the lock.
- render_range: row0 or col0 past the grid returns the "Select some cells first." error.
- cargo check -p pikko-office passes. No tests run (P36).
