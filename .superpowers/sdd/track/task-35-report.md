# Task 35 report: Slides app and presenting

Base 20124b6, implementation eb1bef3 (branch sp7-track). Founder ruling P36: no tests written or run.
Checks done: `cargo check -p pikko-office` (also builds shell-core and app-bridge) and `npx tsc --noEmit` in desktop/ui, both clean. app-host and shell are Linux-only (GTK, WebKit), so they were read, not compiled.

## Built
- `desktop/apps/office/src/slides.rs`: `SlidesModule`. Open, new, chunked save (5 MB cap, atomic write, strict parse and `validate`), Save As target, picture add, pptx/pdf export through `pikko-export` with a fixed argv (never overwrites), from-document (`docs.create { kind: "deck" }` through the Docs module's dock flow, so a cloud use raises `NeedsApproval` on the dock), present / end-present / end-all through a `PresentingHold` trait. The real hold, `ShellHold`, calls `Shell1.SetPresenting` over one lasting session-bus connection. The show does not start if the hold fails.
- `app-bridge/src/call.rs`: `SlidesOpen/New/SaveBegin/SaveChunk/SaveEnd/Export/FromDocument/Present/EndPresent` as specified, plus `SlideExportFormat`. Namespace `Slides`; TS types in `ui/src/gen/apps` updated by hand (ts-rs export is a test step).
- Shell: `Shell1.SetPresenting(on: b)` (shellctl XML and `SET_PRESENTING`, `dbus_shell.rs`), `HoldReason::SlideShow` (own bit, never touches `Presenting`), `Host::set_slide_show` records the caller's bus name, watches it, and clears the hold if the name vanishes. Only the holder can turn it off.
- `app-host/src/apps/slides.rs`: backend, dialogs, token handling (the document's path exists only inside `docs_create_args` and the one invoke), fullscreen, monitor-list watch, `flush` ends any show. Wired in `backend.rs`, `apps/mod.rs`, `window.rs` (launch token), `ui/build.mjs`.
- UI `desktop/ui/src/apps/slides/{index,Editor,Present,Presenter}.tsx`, plus `SlideView.tsx`, `types.ts`, `slides.css`: five layouts, three themes, speaker notes (text only), slide sorter, undo, unsaved-changes guard, From a document, exports, slideshow keys (arrows, Space, Enter, Page keys, Home, End, Esc), presenter view (current, next, notes, timer, End).

## Added beyond the brief's call list
`SlidesSaveAs`, `SlidesPickOpen`, `SlidesAddImage`, `SlidesPickDocument`: without them the app cannot choose a file, add a picture, or pick the source document. All are tokens and words, no paths.

## Left out, and why
- Tests, goldens, rig script `t_slides.sh`, Playwright, `appmem_gate` (P36).
- Second window. The brief wants the slideshow on another monitor and the presenter view as a second window via SP5's `AppCtx::open_window`, which is not on this branch and is a cross-plan request the brief says to make at the end. I did not merge sp5-track (the 18 commits and 102 files would be a large merge for one hook). What exists: with one output the window goes fullscreen and shows the slideshow (Esc ends); with two or more it goes fullscreen on its own monitor and shows the presenter view, and the reply carries `show_window: false`. When monitors drop to one, a `present_mode` event switches the page to the slideshow without ending the show. Needed later: `open_window` on `AppCtx`, then open the slideshow window with `fullscreen_on_monitor` on a different monitor.
- No autosave draft for decks (the brief lists none). Unsaved changes are guarded by a Save / Don't save / Cancel bar on New, Open and From a document, but a crash loses unsaved edits. Docs and Sheets have drafts; this is the main gap.
- `from_document` borrows a `DocsModule` for the one-question-at-a-time dock flow, which is a small hack: it builds a drafts store it never writes to.

## Concerns
- app-host and shell edits are uncompiled on this Mac; first Linux build may find small type errors (gtk4 `fullscreen_on_monitor`, `monitor_at_surface`, gio `bus_watch_name_on_connection` signatures were checked against the gio 0.22 source only).
- The presenting page shows the deck as on screen, saved or not; the module does not know the slide count (`from` is only capped at 200).
- Ending a show relies on the page calling `slides_end_present` (also on `pagehide`), the app being hidden or closing (`flush`), and the shell watching the bus name, so a crash also clears the hold.
- Brief's SP1 Task 19 `HoldReason::SlideShow` is added here, since this task owns it.
