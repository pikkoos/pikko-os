# Task 20 report: photo edits on the device

Base: bb2037c

Built: `desktop/apps/photos-core/src/edits.rs` (exported as `pikko_photos_core::edits`).
- `EditStack`, `CropPct` (serde, deny_unknown_fields, ranges and crop validated), `apply` (rotate, crop, auto levels at 1st/99th luma percentile, brightness, contrast, saturation; identity stack returns the same pixels), `save_copy` (temp file then hard link, never overwrites, `(edited)` / `(edited N)`, JPEG q90, EXIF orientation reset to 1, GPS kept), `preview` (JPEG, long edge capped at 1,600).
- Extras: `edits_file`/`load_stack`/`store_stack`/`default_data_dir` keep stacks in `<data>/pikko/photos/edits/<sha256 of path>.json`, never beside the photo.
- Cargo.toml: added serde, serde_json, sha2 (sha2 moved from dev to normal deps). `cargo check -p pikko-photos-core --offline` passes.

Left out: tests and test steps (ruling P36); `imageproc` (not needed, adjustments are hand-written per-pixel maths, avoids a dependency).

Concerns: EXIF is spliced by hand (original JPEG's Exif block with orientation patched, else a minimal block with GPS from read_exif). Untested. The EXIF orientation is baked into pixels before edits, so crop/rotate apply to the upright view. `save_copy` takes the destination `dir` from the caller (pass the original's folder).
