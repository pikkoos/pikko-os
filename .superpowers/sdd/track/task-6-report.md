# Task 6 report: pptx export

Base: a5a2481.

## Built
- `core/pikko-export/src/pptx.rs`: own writer on `zip` (no library; the brief's default). One slide master, five layouts (Title, TitleBody, TwoColumn, Section, Picture), three themes (Pikko, Plain, Dark; Dark swaps the colour map), a notes master (own plain theme), a notes slide per slide with notes, pictures with alt text (slide title, "Picture" if empty), hyperlinks, fixed part order so output is reproducible.
- Tamil and Devanagari runs carry `<a:cs typeface="Nirmala UI"/>` and `lang="ta-IN"`/`hi-IN` on `a:rPr`; theme fonts also name Nirmala UI for those scripts.
- `core/pikko-export/src/lib.rs`: `Format::Pptx` on a deck calls `pptx::pptx`; other bodies get a plain-words refusal. `docx.rs`: `complex_lang`, `font_name`, `image_info` made `pub(crate)` for reuse.

## Left out
- Tests, RED/GREEN, Docker fidelity run (ruling P36). `cargo check -p pikko-export` passes; the output was not opened in any viewer.
- `ppt-rs` / `pptx` crates not evaluated in code; the own writer was the stated default.

## Concerns
- XML was reviewed by reading only; never validated in PowerPoint or OnlyOffice. The fidelity run must confirm no repair prompt.
- Slide has no alt-text field, so alt is derived from the title.
- Pictures on non-Picture layouts go in a fixed bottom-right box, and `right` text on non-TwoColumn layouts goes in a free text box at the right column position; both can overlap body text. Preserves data; Task 35 may want to forbid these combinations.
- Section layout has no distinct decoration beyond the master bar.
