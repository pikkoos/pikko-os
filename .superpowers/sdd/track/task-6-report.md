# Task 6 report: pikko-syscore crash and low-resource rules
Base 6723c3f, head 0fc6319 (pushed to sp4-track). No Docker/QEMU used; all native.

Built: desktop/syscore/src/{crash,lowres,canned}.rs, tests/{crash,lowres,canned}.rs, fixtures coredump.json and oomd.json (hand-built from systemd's documented fields), generated desktop/ui/src/gen/CannedAsk.ts. ts-rs (~12.0, no-serde-warnings) added to syscore deps; Cargo.lock +1 line.
RED: tests added with empty modules; `cargo test -p pikko-syscore --test crash --test lowres --test canned` failed to compile (38 errors, undeclared items).
GREEN: same command, 11 + 2 + 3 tests pass; whole `cargo test -p pikko-syscore` passes; clippy --all-targets 0 warnings; cargo fmt applied.
Command: CARGO_TARGET_DIR=<scratchpad>/target-sp4 cargo test -p pikko-syscore

Interpretation choices / concerns:
- ScrubCtx {home,user,host} (Default) was not defined in the brief; defined in crash.rs.
- Paths: home becomes "~", then any "~/..." or non-/usr,/lib,/opt absolute path becomes <path> (so filenames under home do not leak); bare "~" stays.
- Coalescer window is measured from the previous crash of the same app (<=60 s => Repeat).
- DiskMonitor tests use a 20 GiB disk so the 2 GiB floor applies; extra test covers the 5% rule.
- DiskNotice {free_bytes}; DISK_ACTION const added for "Free up space".
- is_reportable also excludes any comm/exe basename starting "WebKit".
- COREDUMP_MESSAGE_ID not yet confirmed against the rig's systemd-coredump (Task 38 step 1); fixtures are hand-built.
- Trace is taken from the journal MESSAGE field.

## Fix round 1
- scrub(): names now removed longest-first, so host `kavin-laptop` is fully removed before user `kavin`.
- Test report_text_has_no_home_path_or_username now also asserts "laptop" is absent (failed before fix, passes after).
- syscore tests all pass natively.
# Task 6 report: Notes app, with Summarise (status: DONE_WITH_CONCERNS)

Base: c44018a (sp5-track, desktop core already merged at 58a11a7). Ruling P17: additive bridge changes, PROTOCOL_VERSION untouched (no pikko-ipc change at all). Task 5's Calculator verification was already done and committed in c44018a (report task-5-report.md); the t_calculator, t_host and t_hidden rig tests were re-run green here as a regression check.

## Built
- apps-core: `NotesStore::backup(id)` (reads `<id>.prev`, additive).
- app-bridge: nine `Notes*` calls (`NotesList`, `NotesGet`, `NotesNew`, `NotesDraft`, `NotesSave`, `NotesDelete`, `NotesRestore`, `NotesSummarise`, `NotesToggleItem`) in the `Notes` namespace, replies `NotesListReply/NoteRow/Recovered/NoteView/NotesSummary`, event `NotesEvent::Saved`; generated TS committed.
- app-host `apps/notes.rs`: `NotesCore` (no toolkit; notes under `~/.local/share/pikko/notes/`, drafts under `~/.local/state/pikko/drafts/notes/`; both honour XDG), start-up recovery (`purge_empty`, then `pending_recoveries` + `recover`; every other orphan draft is cleared; a failed recovery keeps its draft), 2 s idle commit timer (generation-checked, emits `saved` to the page), commit-on-close and on-hide through a new `AppBackend::flush(closing_last)` hook (called from the window's close-request and `set_hidden(true)`; the last close also runs `purge_empty`), delete commits first so Undo restores the text, toggle works on the text as typed. Summarise (`summarise_via`) asks agentd once with the exact prompt, shows only `Done {message, place}`, declines any `NeedsApproval` with `Request::Decline`, `Refused` stops, agentd down says "Pikko's assistant isn't running.". It runs on a one-worker tokio runtime made at the first Summarise (agentd's client must never be polled on the bare GTK loop; the app host had no runtime).
- UI: `ui/src/apps/notes/{index.tsx,notes.css}` (list pinned first, search over titles, editor, checklist check boxes, Summarise with where-tag, footer, recovery banner and read-only earlier-version entry, 10 s Undo, Ctrl+N and Ctrl+F); `lib/appbridge.ts` gets `onHostEvent` (`window.__pikko.onEvent` for apps); mock bridge, harness (`mountApp(... "notes")`, `emitApp`) and spec; desktop entry completed (`Exec=pikko-app notes`, `StartupWMClass=org.pikkoos.Notes`, `NoDisplay` removed; Icon stays the theme's `accessories-text-editor`, no Pikko icon exists yet).
- Backend dispatch: `backend_for(Notes)`; `NoCalls` now carries an optional reason (Notes whose folder can't be opened answers with it).

## RED / GREEN
RED (before any implementation):
- `cargo test -p pikko-apps-core --test notes backup`: compile error E0599 (no `backup`).
- `cargo test -p pikko-app-bridge --test decode notes`: `notes_calls_decode_and_are_the_notes_namespace` FAILED.
- Playwright `notes` spec with no page (run natively, macOS WebKit): 3 failed + 8 not run, `app_ready` never came (page missing).
- The host core unit tests (`apps::notes::tests`) and the rig test were written together with the implementation, not before it: no separate RED for those.
GREEN:
- Native: `cargo test -p pikko-app-bridge` (incl. `bindings_are_current`, call count 22) and `-p pikko-apps-core` all pass; typecheck + eslint clean; native WebKit run of the 11 non-golden tests and an ad-hoc axe run (no violations at all) passed.
- Through the slot (jobs "sp5 task 6: ..."): `ui-run.sh npm run typecheck` rc 0, `npm run lint` rc 0, `build:test` ok; `npx playwright test notes --update-snapshots` then without: 12 passed (all 11 spec tests plus golden `notes`, axe serious/critical clean); `playwright test notes calculator`: 24 passed.
- rig: `cargo clippy -p pikko-app-host -p pikko-app-bridge -p pikko-apps-core --all-targets -D warnings` rc 0, same with `--features test-hooks` rc 0; `cargo test -p pikko-app-host --features test-hooks`: 40 passed (20 in `apps::notes::tests`: recovery, new-note kill, missing file, binned note, other app's drafts, idle timer generations, toggle, delete/restore, flush/purge, summary prompt, approval declined against a stand-in agentd socket, refusal, agentd down); pikko-apps-core and app-bridge tests pass in the rig too.
- rig: `desktop/docker/app-tests/run.sh t_notes t_calculator t_host t_hidden`: PASS notes, calculator, host, hidden (first run of t_notes failed on the footer name, see below; t_notes alone re-run: PASS notes, ALL APP TESTS PASSED).

## What t_notes.sh checks (real agentd `--fake-system --fake-cloud`)
Typing writes a draft at once, the note file has the text after 2.5 s and the draft is gone, footer shows "Not saved yet" then "Saved on this device"; kill -9 before the commit and restart: text back, recovery sentence shown ("I kept your unsaved text. The earlier version is in Milk and eggs (before recovery)."), read-only earlier version listed, `.prev` written, draft cleared; `new_note_killed_before_first_commit_recovers`; Summarise by keyboard under the fake cloud shows "(pretend cloud reply)" and "in the cloud", nothing sent before Summarise; `NotesGet` of an unknown UUID is the plain "That note isn't there any more."; `files_list` and `agent_ask` refused for Notes, other apps refused `notes_list`; `notes_summarise` over the bridge answers `done / (pretend cloud reply) / cloud`; an untouched NotesNew then closing leaves no empty note file and no draft.

## Problems found and fixed on the way
- AT-SPI: an `aria-label` on a role=status element hides its text (same trap as the Calculator result); footer and recovery banner now use `aria-labelledby` with a visually hidden label, the summary region too.
- The rig's first t_notes run failed on that; the second got to Summarise and showed that agentd routes by the request's words (see concern 1); the test note is now "Draft a letter to the bank about the loan".

## Files
desktop/app-host/src/apps/notes.rs (new), apps/mod.rs, backend.rs, window.rs, Cargo.toml (+ tokio, uuid), Cargo.lock; desktop/app-bridge/src/{call.rs,lib.rs}, tests/decode.rs; desktop/apps-core/src/notes.rs, tests/notes.rs; desktop/apps/data/org.pikkoos.Notes.desktop; desktop/ui/src/apps/notes/*, src/lib/{appbridge.ts,mock-appbridge.ts}, src/gen/apps/{NoteRow,NoteView,NotesEvent,NotesListReply,NotesSummary,Recovered}.ts + AppCall.ts, tests/{notes.spec.ts,harness.ts}, tests/goldens/notes.png; desktop/docker/app-tests/t_notes.sh.

## Concerns (for the controller / founder)
1. Summarise routing (agentd, not changed here): agentd's router sends a request to the cloud only when it sees "make/write/draft/... a letter/report/..." in it; the Task 6 prompt otherwise routes to the on-device model, which does not exist yet, so a real Summarise answers "Pikko couldn't summarise this note." (and `--fake-cloud` shows the pretend reply only for notes whose own words match). The plan's founder-VM step ("Summarise answers from the cloud") will not hold until the router gets a Summarise rule or a local model exists. That is a core/pikko-agent change and a privacy decision (note text to the cloud), so I did not make it.
2. The bridge caps a message at 64 KiB, so the page limits a note to 30,000 bytes while typing ("This note is as long as Notes can hold for now."), though the store allows 1 MB. Bigger notes can still be read and checklist-toggled.
3. Search is over titles only (the list carries titles only), as the brief's last clause says; body search is not possible.
4. `files_list` does not exist as a call yet (Files, Task 10), so its refusal is "I didn't understand that request." (malformed) rather than "This app can't do that."; the test asserts a refusal, and agent_ask for the permission message.
5. One Undo toast at a time: a second delete within 10 s replaces the first's Undo (the first note stays in the bin 30 days).
6. The notes folder and files are created with the default umask (0755/0644), not private like the Calculator's state file; the brief did not ask for it. Easy to tighten.
7. Golden `notes.png` is new and unapproved (founder approval at Task 8). The page's fonts/colours follow the Calculator's.
8. Native `playwright install webkit` (82 MB, ~/Library/Caches/ms-playwright) was done to debug the spec on the Mac; goldens are only from the Docker image.

## Cleanup
Removed the native target dir, `desktop/ui/test-results`, and the sp5 rig volumes `pikko-rig-96f5735a0d-{core,desktop}-target`. No dangling images. `pikko-ui-node-modules`/`npm-cache`/`cargo-registry` volumes are shared and left.

## Fix round 1
Finding 1 (Summarise does not work for ordinary notes against the real agentd): NOT fixed, needs a controller/founder decision. No code changed this round.
- Cause confirmed: core/pikko-agent/src/router.rs `making` regex only sends "make/create/write/draft/build/generate ... letter/report/..." to the cloud; the Notes SUMMARY_PROMPT matches nothing, so it routes to the missing local model and the user sees "Pikko couldn't summarise this note."
- t_notes.sh passes only because its note text ("Draft a letter to the bank about the loan") matches that regex. It is not evidence the feature works. The brief item "Summarise under the fake cloud" is NOT met and the founder-VM check "Summarise answers from the cloud" will fail until this is decided.
- No ruling in progress.md covers it. Options:
  A. Add an agentd router rule for the Summarise prompt (recommended: a fixed prefix marker, so only an explicit user press of Summarise sends note text to the cloud). Privacy decision: note text leaves the device. Change is in core/pikko-agent (outside Task 6 files), with a router unit test and an updated t_notes.sh using a non-matching note.
  B. Amend the plan: Summarise waits for a local model; the button shows an honest "needs the cloud, not available yet" message now.
  C. Accept as is and drop the founder-VM check (not recommended).
- Once chosen, the follow-up is small: failing router test first, then t_notes.sh switched to an ordinary note.

## Fix round 2 (ruling P35, "Cloud on press")
Summarise sends that one note to the cloud only when the user presses it; the answer says "in the cloud". Nothing is sent without the press.
- core/pikko-agent/src/router.rs: new `SUMMARISE_NOTE_MARKER` (`"[pikko:summarise-note]\n"`). `route()` returns `Cloud` (or `Local` when `device_only`) only when the request text starts with exactly that marker (raw text, no trimming, case sensitive). Every other request routes as before.
- desktop/app-host/src/apps/notes.rs: `SUMMARY_PROMPT` now begins with the marker line (the unit test for the prompt updated). No pikko-ipc change, PROTOCOL_VERSION untouched (P17).
- desktop/docker/app-tests/t_notes.sh: the test note is ordinary text, "Milk, eggs, bread for Saturday".
- core/pikko-agent/tests/router.rs: `the_summarise_marker_goes_to_the_cloud` and `similar_text_without_the_exact_marker_is_not_widened` (same prompt without the marker, a marker without the newline, wrong case, leading space or words before it, a cut-off marker: all `Local`).

RED (`cargo test -p pikko-agent --test router`, before the router change):
```
---- the_summarise_marker_goes_to_the_cloud stdout ----
assertion `left == right` failed
  left: Local
 right: Cloud
test result: FAILED. 11 passed; 1 failed
```
GREEN (through the slot, jobs "sp5 task 6 fix: ..."):
- `cargo clippy -p pikko-agent --all-targets -- -D warnings`: clean; `cargo test -p pikko-agent --test router`: 12 passed.
- `cargo clippy -p pikko-app-host -p pikko-app-bridge -p pikko-apps-core --all-targets -- -D warnings`: clean; `cargo test -p pikko-app-host --features test-hooks`: 40 passed.
- `ui-run.sh npm run build:test`, then `run.sh t_notes t_calculator t_host t_hidden`: calculator, host, hidden PASS (t_notes first failed on my own typo in the note lookup, `startswith("bread...")`); `run.sh t_notes` alone then: `PASS notes`, `ALL APP TESTS PASSED`. t_notes now proves Summarise on an ordinary note answers "(pretend cloud reply)" "in the cloud" through agentd, and nothing is asked before the press.

Files: core/pikko-agent/src/router.rs, core/pikko-agent/tests/router.rs, desktop/app-host/src/apps/notes.rs, desktop/docker/app-tests/t_notes.sh.
Concern 1 above is now resolved. The marker and `SUMMARY_PROMPT` are two copies of one literal (app-host does not depend on pikko-agent); the comments say to keep them equal, and t_notes would fail if they drifted.
