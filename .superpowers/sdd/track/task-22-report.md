# Task 22 report: Text viewer

Base e2cbb39, branch sp5-track.

## Built
- apps-core `viewer.rs`: `decode`, `Decoded`, `TEXT_CHUNK` (2 MB), `MAX_FILE` (200 MB), `TOO_BIG`; BOM first, then a NUL in the first 8 KB means binary, then UTF-8, else `chardetng`. Windows are read with `read_chunk` and cut back (at most 4 bytes) to a character boundary, so no character is split. `sanitize_text` is new in `files.rs`: the `display_name` rule, but it keeps line break, tab and CR.
- app-bridge: calls `ViewerInfo` and `ViewerText { offset }`, replies `ViewerInfoReply` and `ViewerChunk`, namespace `Viewer`. Generated TS written by hand in the ts-rs format (no tests run); the `bindings_are_current` export list got the two new types.
- app-host `apps/viewer.rs`: the file comes only from the window's launch argument (new `AppCtx.launch`), not limited to `Roots`. Each call canonicalises, refuses `/proc`, `/sys`, `/dev`, opens read-only with O_NONBLOCK, checks regular file and size on the open file, reads on a worker thread. Messages: "I can't open that file." (permission), "That file is too big to view here.", plain messages for missing and non-file.
- UI `apps/viewer`: read-only IBM Plex Mono view (wrapped, per-line bidi), name and encoding in the title, "Showing the first N MB. Show more" bar, Ctrl+F find (count, next/previous, selection marks the current match only), zoom (Ctrl +/-/0, kept with app_save_state), file text only ever in one text node.
- `.desktop`: Exec, MimeType, StartupWMClass set; stub NoDisplay removed.
- Cargo.lock updated for chardetng 1.0.0 and encoding_rs 0.8.44.

## Left out (P36)
All tests, goldens, axe run, the rig script `t_viewer.sh`. Checked with `cargo check -p pikko-apps-core -p pikko-app-bridge --tests` and `npx tsc`, eslint, lint-check, `node build.mjs` in desktop/ui. app-host is Linux-only and was not compiled.

## Concerns
- app-host/src/apps/viewer.rs is uncompiled (GTK); worth a build on Linux. It uses `gio::spawn_blocking` as preview.rs does.
- The brief's "issues a token" is realised as "the host holds the window's launch argument"; no token crosses the bridge. The file is re-resolved on every call (no cached handle).
- `Decoded` has the four fields exactly as briefed, so "guessed" is shown only through the encoding name in the title.
- In a file that is corrupt (invalid bytes) exactly at a 2 MB window end, one boundary character may show as U+FFFD.
- `sanitize_text` keeps CR, LF, tab; the page turns CR LF and lone CR into one line break over the joined text.
- Bidi override/isolate characters in files are replaced by U+FFFD (the shared rule).
- PDF is in MimeType per the brief but shows the "isn't text" message (a PDF has NUL bytes).
