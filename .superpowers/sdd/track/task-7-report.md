# Task 7: PDF export (report)

Base: d8da4a4. Path taken: typst-pdf (the primary choice). The WebKit fallback was not needed or built: no fidelity run was possible under ruling P36, so nothing failed.

## Built
- `core/pikko-export/src/pdf.rs`: `pub(crate) fn pdf(&Container, &ExportOptions)`. Internal types become Typst markup (every outside string goes in as an escaped string literal, never as markup), laid out by `typst` 0.15.1 and written by `typst-pdf`.
  - Docs: A4 or Letter, headings, aligned paragraphs, bullet and numbered lists, tables with repeating header rows, pictures scaled to fit the page, page breaks, runs with font, size, colour, bold, italic, underline and links (only http, https, mailto and tel links are kept).
  - Sheets: A4 landscape paginated tables from the formula engine's displayed values, column widths kept as proportions, a bold first row repeats as header, one sheet per page run.
  - Decks: one 960x540 pt page per slide (clipped, so a slide never spills onto a second page), five layouts, three themes, notes left out.
  - Fonts: read only from `/usr/share/fonts` (no symlinks followed, name filter for Carlito, Caladea, Liberation, Lohit, Noto Sans/Serif, Noto Sans Tamil and Devanagari, capped at 64 files). Fallback chain after each run's font: Noto Sans Tamil, Noto Sans Devanagari, Lohit Tamil, Lohit Devanagari, Noto Sans. If no font is found it says so in plain words.
  - Deterministic: creation date and document id come from `today_days` and the title, no clock reads; font order sorted.
- `lib.rs`: `Format::Pdf` now calls `pdf::pdf`. `Cargo.toml`: `typst`, `typst-pdf`, `typst-layout` pinned `=0.15.1` (typst-layout is needed for `PagedDocument`). `core/Cargo.lock` updated.

## Checked
`cargo check -p pikko-export` and `cargo clippy` on macOS: clean for pdf.rs. Nothing was run (P36): no tests, no fidelity run, no PDF produced, so the Typst markup itself is read-checked only.

## Left out, and why
- The brief's tests (Step 1, 2), the `FIDELITY_FORMATS=pdf` run (Step 4) and the `/usr/bin/time -v` peak memory reading: P36. Whether doc-08, doc-09, deck-06 and sheet-07 pass P2/P3 under Typst is unknown; if they fail, the brief's `pikko-pdf-print` fallback applies.
- Charts in sheets are not drawn in the PDF (the brief says sheets print as paginated tables).
- Commit message uses the primary-path title.

## Concerns
- Markup has never been compiled by Typst: a syntax slip would show as "the pages could not be laid out" for that kind. First thing to run when tests are allowed.
- `typst` adds a large dependency tree (krilla, hayro, resvg, wasmi, ironcalc already present); build time and `pikko-export` binary size grow. Peak memory unmeasured; Task 28's note should record it.
- Variable-font Noto files (`NotoSans[wght].ttf`) are matched by name prefix; if Ubuntu 26.04 names Tamil/Devanagari files differently, add the prefix in `wanted_font`.
- P2 requires font names to start with allowed families; Typst falls back only to loaded fonts, all of which are on the list.
