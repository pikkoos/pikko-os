# Task 5 report: pikko-export (docx and xlsx)

Base: 3ec8716. Branch: sp7-track.

## Built
- `core/pikko-export` (workspace member): `export(c, fmt, &ExportOptions { today_days })`, `Format`, `ExportOptions`, `ExportError` (plain-word messages), and the `pikko-export <in> <fmt> <out> [--replace] [--today YYYY-MM-DD]` binary.
- Binary: loads, validates, exports, writes a temp file beside the output then links or renames it. Refuses an existing output without `--replace`, refuses output == input (even with `--replace`), cleans up its temp file, exit 1 on failure and 2 on bad usage.
- docx: Heading1-3 styles, real numbering part (one `w:num` per list so numbered lists restart), `w:tblHeader` on header rows, pictures with alt text (A4 or Letter, width as a percent of the text width), fonts as named, Tamil/Devanagari runs get `<w:cs/>`, `rFonts w:cs="Nirmala UI"`, `szCs` = `sz`, `lang w:bidi` ta-IN or hi-IN. Latin runs carry none of it. Links are real hyperlinks.
- xlsx: formulas with the engine's cached value, exact `RupeeLakh` format string, native chart parts (bar, line, pie, with caches), column widths, bold, shared strings. `TODAY()` stays a formula, cached from the injected date. `CONCAT` is written as `_xlfn.CONCAT`.
- Output is deterministic: fixed entry order and dates, no clock, no hash-map ordering.

## Left out (and why)
- Tests, RED/GREEN, Docker, `run.sh` fidelity run and the 20/20 evaluation: ruling P36.
- Evaluation-locked choice: the brief says use `docx-rs` and `rust_xlsxwriter` unless they fail `run.sh`. They could not be evaluated (no run allowed; also not in the offline registry), so both writers are the brief's fallback: hand-written on `zip`, no `quick-xml` (escaping is a 20-line function). Say so in the commit body.
- pptx and pdf return `Unsupported` ("not available yet"); they belong to later tasks.

## Checks done (no test suite)
- `cargo check -p pikko-export --offline`: no warnings.
- Read-only sanity: exported 6 corpus samples to the scratchpad, parsed every part as XML, ran `extract.py compare` and `fonts` on 5 of them (all passed), confirmed ta-IN and hi-IN markup, refusal to overwrite, and identical bytes for two runs.

## Concerns
- Column width units: `col_widths` are written as Excel character widths (corpus uses 12-24). If the Sheets app means pixels, widths will look too wide.
- Plain-number rule: only `-?digits(.digits)?` without leading zeros and up to 15 digits is a number; other inputs ("50%", "1,200", dates) are written as text, mirroring the fidelity extractor. A cell the engine would read as a percent therefore opens as text in Excel.
- Chart anchor read as (row, col).
- Real Open XML validity (O1) and LibreOffice rendering (O2) were not run; element order was written by hand against the schema.
