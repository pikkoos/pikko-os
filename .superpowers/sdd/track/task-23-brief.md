### Task 23: PDF viewer (pdf.js)

Runs in the Docker UI image and the rig.

**Files:**
- Create: `desktop/ui/src/apps/viewer/pdf/*` (vendored through `pdfjs-dist` 6.5.438; worker and `.wasm` files copied into `dist/viewer/pdf/` by `build.mjs`), `desktop/app-host/src/apps/viewer_pdf.rs`.
- Modify: `desktop/app-host/src/apps/viewer.rs` (the backend `csp()` returns the PDF policy for the PDF page only), `app-bridge/src/call.rs` (`ViewerPdfInfo`).
- Test: `desktop/ui/tests/pdf.spec.ts`, `desktop/docker/app-tests/t_pdf.sh`.

**Interfaces:**
- **Consumes:** Task 22, `scheme::register_with_csp`.
- **Produces:**
  - The PDF page is served with CSP `default-src pikko:; connect-src pikko:; script-src pikko: 'wasm-unsafe-eval'; worker-src pikko:; img-src pikko: blob: data:` (ruling 4). Every other app page keeps the default CSP.
  - The document bytes are served at `pikko://app/viewer/doc/<token>` by the dynamic handler, with `Range` support, from a token the launch issued. No other `pikko://app/viewer/doc/…` path answers.
  - pdf.js options: `isEvalSupported: false`, `enableScripting: false`, `disableAutoFetch: true`, `useSystemFonts: false` (fonts shipped with the package are used), `wasmUrl` pointing at the local folder; link annotations are drawn but not followable (a click does nothing and the page says "Links are turned off in this viewer."). Forms are shown read-only.
  - A file over 100 MB shows "That PDF is too big to open here." A password-protected PDF shows "This PDF needs a password. I can't open it here yet." (a password prompt would be a secret field, which pdf.js in the page may not own).
  - The page: pages in a scroll list, zoom (fit width, 50–400%), page number box, Ctrl+F find text, keyboard paging (PgUp/PgDn/Home/End).
- [ ] **Step 1: Failing tests:**
  - Playwright `pdf.spec.ts` (served with the PDF CSP, `connect-src` otherwise denied): `renders page 1 of a fixture`; `fixture with a JPEG2000 image renders` (needs the wasm decoder); `javascript in a pdf does not run` (a fixture with an `OpenAction` script that sets `document.title`: the title is unchanged); `link click does nothing`; `password pdf shows the plain message`; `find text highlights`; golden `viewer-pdf`; axe clean.
  - Rig `t_pdf.sh`: `pikko-app viewer fixture.pdf` renders (`rig_pixel` at the page centre is not the background); the viewer makes no TCP connection (`ss -tnp` for its WebKit network process is empty); `pikko://app/viewer/doc/<wrong>` returns 404; a 101 MB sparse file gives the "too big" message within 1 s; a truncated PDF shows "That PDF looks damaged." and does not crash the host.
- [ ] **Step 2:** Run `ui-run.sh … pdf` and `rig-run.sh … run.sh t_pdf`. Expected: FAIL.
- [ ] **Step 3: Implement.** If pdf.js refuses to load under the stated CSP, loosen only the named directive that the browser console reports, record it in the commit body, and flag it to the controller. Don't add `unsafe-eval` or `unsafe-inline`.
- [ ] **Step 4:** Rerun with `t_viewer`. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: PDF viewer on pdf.js with a narrow local-only CSP`.

