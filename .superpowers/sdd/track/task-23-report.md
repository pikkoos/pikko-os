# Task 23: PDF viewer (pdf.js) - report

Base: ab369bb. Branch sp5-track. No tests written or run (ruling P36). Checked natively: `cargo check` of pikko-app-bridge, `npx tsc` (typecheck), eslint and `node build.mjs` in desktop/ui all pass. The Linux-only crates (web-host, app-host) were not compiled here; they were read carefully instead.

## Built
- pdf.js vendored through `pdfjs-dist` 6.5.438 (exact pin, package-lock updated). `build.mjs` builds a second page, `dist/apps/viewer/pdf/`, and copies the worker, the three wasm decoders (jbig2, openjpeg, qcms), shipped fonts, cmaps and the ICC profile beside it (about 5.6 MB). quickjs and the no-wasm fallbacks are left out (scripting is off). `app-host/build.rs` learned the new mime types.
- PDF page (`ui/src/apps/viewer/pdf/index.tsx`, `pdf.css`): pages in a scroll list drawn lazily (a screen either side, others released), zoom (fit width by default, 50-400 %, buttons and Ctrl plus/minus/0), page number box, Ctrl+F find (runs tinted, current one stronger, next/previous), PgUp/PgDn/Home/End. Options: `isEvalSupported:false`, `enableScripting:false`, `disableAutoFetch:true`, `useSystemFonts:false`, `wasmUrl` local. Links are drawn as inert boxes; a click shows "Links are turned off in this viewer." Forms are only drawn onto the canvas (read-only). Messages: "This PDF needs a password. I can't open it here yet.", "That PDF is too big to open here." (host check, over 100 MB), "That PDF looks damaged."
- Host: `AppCall::ViewerPdfInfo` and `ViewerPdfInfoReply { name, token, size }` (app-bridge, TS types in gen/apps updated by hand to match ts-rs output). `app-host/src/apps/viewer_pdf.rs`: PDF CSP constant (exactly the brief's policy), per-window page choice (`.pdf` name or `%PDF-` in the first KB opens `viewer/pdf/`), token table (128-bit, 32 kept), and ranged serving of `pikko://app/viewer/doc/<token>`: each request reopens the file with the text side's checks (links followed, /proc /sys /dev refused, regular file, read-only), reads only the asked bytes (at most 4 MB an answer), so a 100 MB file is never in memory. Unknown token or any other `viewer/doc/` path is a 404.
- Scheme (`web-host/src/scheme.rs`): `register_with_policy` (policy per key, optional ranged source), `parse_range`, 206 and `Content-Range`/`Accept-Ranges`. `register_with_csp` is kept and delegates. Backend trait gained `csp_for(key)`, `page_for(launch)`, `ranged()` (defaults leave every other app unchanged). Only keys under `viewer/pdf/` get the PDF CSP; the text page and every other app keep the default.

## Left out (and why)
- All tests, goldens, rig scripts (`pdf.spec.ts`, `t_pdf.sh`, Steps 1, 2, 4): ruling P36.
- Highlighting is per text run (a run containing the text is tinted), not the exact characters.
- No `unsafe-eval` or `unsafe-inline` was added; nothing was loosened (the policy could not be tried in a browser here).

## Concerns (need a real run later)
1. The brief's CSP was not exercised. pdf.js may need `font-src` (it normally loads fonts from buffers, which `default-src pikko:` allows) or a blob worker; if the console reports a denial, loosen only that named directive.
2. pdf.js 6.5 reads `pikko:` URLs through XMLHttpRequest (its fetch path is for http/https only). Range through XHR to a custom scheme is untested; if WebKit does not hand the `Range` header to the scheme handler, the host answers the first 4 MB only and large PDFs would be cut short. `URISchemeRequest::http_headers` is used to read it.
3. Several PDFs in one process share one token table (32 kept). Tokens do not expire with the window (ruling 20 says per window); they only answer for the file the window itself was launched with, so no new path is reachable.
4. Truncated-file behaviour depends on pdf.js: it may recover and show part of the file instead of "damaged".
5. The page keeps its own white paper colour for pages (a page is paper); the rest follows the app style.
