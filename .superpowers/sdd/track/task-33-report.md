# Task 33 report: Docs app

Base: 83112db (sp7-track). No tests written or run (ruling P36).

## Built
- **pikko-office** (`desktop/apps/office`, new workspace member): `DocsModule`, one small session per window.
  - Open (`.pikkodoc` only; Word and other Office files answer `{handoff: "onlyoffice"}` with plain words, the button comes with Task 36), new, chunked save (`Assembler`, cap 5 MiB, the plain "too big" words), Save As target kept until a save succeeds, atomic write (temp file beside, fsync, rename), strict parse and `validate` before anything is written, pictures (PNG/JPEG sniff, validated like a save, 20 MB each, total budget), export (`pikko-export <in> <fmt> <out>`, fixed argv, no `--replace`, numbered name when taken, 120 s limit, no agentd), `docs.rewrite` ask (kind `doc`, text only, `{text, where}` or `{refused}`), `docs.create` (paths only inside the one Invoke; `NeedsApproval` goes to the dock; `ApprovalSettled.result` path comes back).
  - Autosave drafts through SP5's `DraftStore` (`docs` app, key `w<pid>-<window>`); text over `MAX_DRAFT_BYTES` (1 MB, SP5 has not raised it) is refused with "Autosave is off for this large document." (never cut). Orphan drafts are offered back ("I kept your unsaved text.", open / throw away); pictures are not in a draft, so a recovered document gets a text line in place of each.
  - Body and pictures are served from memory at `pikko://app/docs/body/<token>` and `pikko://app/docs/asset/<sha256>`.
- **app-bridge** (additive): `AppCall::Docs*` (the brief's ten, plus `DocsDraftEnd`, `DocsDraftClear`, `DocsRecoverFind/Take/Drop`, `DocsPickOpen`, `DocsPickSource`), `ExportFormat {Docx, Pdf}`, namespace mapping, size limits in `decode`, TS bindings updated by hand (`AppCall.ts`, `ExportFormat.ts`).
- **app-host**: `apps/docs.rs` (`DocsApp`: tokens and native dialogs on the main loop, module work on its own tokio runtime), `AppCtx.win_id`, `app_ready` for Docs carries `launch.open` (a token for the file argument), backend wiring, Cargo dependency.
- **UI** (`desktop/ui/src/apps/docs`): `schema.ts` (ProseMirror schema one-to-one with `Block`/`Run`, `toInternal`/`fromInternal`), `commands.ts` (keymap and commands), `Toolbar.tsx` (roving-focus toolbar, table and picture tools, link entry), `AskPanel.tsx` (rewrite suggestion with where-tag, Use it / Not now; new document from a description with up to five files), `index.tsx` (open/new/save/save as/export, autosave every 5 s, unsaved-changes sheet, recovery banner, shortcuts), `upload.ts`, `docs.css`. Added ProseMirror packages (exact versions) to `package.json` and the lock.

## Checked (no tests)
`cargo check` and `cargo clippy` for pikko-office and pikko-app-bridge (clean); `tsc --noEmit`, `eslint src/apps/docs` and `node build.mjs` in desktop/ui (clean). One throwaway script (scratchpad, not kept) confirmed the schema builds and a sample document survives `toInternal(fromInternal(d))`. app-host is GTK and was not compiled here; `docs.rs` was parsed with rustfmt and reviewed by reading.

## Left out
- All brief tests (`docs.spec.ts`, `tests/docs.rs`, `t_docs.sh`, goldens, axe, `appmem_gate`) (P36).
- Intercepting the compositor's own close button: the page's Close button asks (Save / Don't save / Cancel, Save uses the native Save As). A title-bar close keeps the autosave draft (at most 5 s old), which is offered back at next start.
- Raising `MAX_DRAFT_BYTES` to `MAX_BODY_BYTES` (SP5's constant, shared with Notes): autosave is off above 1 MB, as the brief allows.

## Concerns
- **Body served as a script.** The page's policy is `connect-src 'none'`, so it cannot fetch the body URL. The module serves `docs/body/<token>` as `text/javascript` (`window.__pikkoDocsBody = JSON.parse("<string literal>")`) and the page loads it with a script tag. Task 34 and 35 should do the same.
- **`docs_make_from_prompt` returns a token, not an open document.** The host turns the new file's path into a token (immediately, or in a `made` event after the dock approval) and the page opens it after the unsaved-changes check, so a late answer can never replace text the person is typing or redirect a save.
- Session state per window lives until the process exits (least recently used of 16 dropped); no per-window close hook exists.
- Paste: unknown nodes and marks are dropped by the schema; links must be https or mailto (the format's rule); pictures only when this window holds them; `<script>`/`<style>` are ignored by ProseMirror's parser. Not exercised in a browser.
- Rewriting a selection that spans blocks inserts one paragraph per line (formatting inside the selection is not kept); within one block the first character's marks are kept.
- Real Pikko behaviours not exercised: IME composition for Tamil, WebKit rendering, the dock flow, `pikko-export` end to end.

## Fix round 1

Finding 1 (data loss on hide/show): fixed with the draft route.
- `DraftStore::read` (apps-core) reads this process's own draft for a key.
- `recover_find(win)` now answers `{ found: false, own: true }` when this window's own draft exists; `recover_take` serves that draft first via `resume_own`, which keeps the session (target, Save As choice, pictures) and the draft until a save clears it. Pictures no longer in the session become a text line.
- The page's start effect asks first; if `own`, it restores and marks the document changed, and skips `docs_new` and the launch token. No new AppCall, so no generated type change.
- Checked: `cargo check -p pikko-office`, `npx tsc --noEmit` clean. No tests run (P36).
