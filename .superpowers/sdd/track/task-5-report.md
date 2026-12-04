# Task 5 report: Calculator app (status: DONE)

Base: 136aedc (first task commit; implementation 1d5dd3b, old report 2698ce9). Desktop core already merged (58a11a7); runner hang fix 9f20b85 present. Ruling P17: no pikko-ipc change, PROTOCOL_VERSION untouched.

## Built (earlier commits, unchanged in scope)
apps-core eval_text/convert_text/History helpers; app-bridge CalcEval/CalcConvert/CalcLoadState/CalcSaveState/CalcGrouping + generated TS; app-host apps/calculator.rs (state file ~/.local/state/pikko/apps/calculator.json, 0600/0700, grouping from LC_NUMERIC); UI page (Standard/Scientific/Convert, history, 15-digit cap, keyboard, Ctrl+C); desktop entry; calculator.spec.ts; t_calculator.sh.

## This session: Docker verification re-created and run, three real bugs found and fixed
RED (first run, through the slot): typecheck/lint/build OK, Playwright 9 of 12 FAILED, rig t_calculator FAILED ("Esc clears the entry: got '6 still shown'"), app-host build failed without PIKKO_UI_DIST.
Causes and fixes:
1. Test harness: `mountApp` returned once `app_ready` was answered, but the Calculator draws only after calc_load_state/calc_grouping and registers its window keydown handler in an effect, so early keys were lost. mountApp (tests/harness.ts) now waits for the mode radiogroup and two animation frames for the calculator.
2. Spec: the pi key's accessible name is "pi", not the glyph (calculator.spec.ts).
3. Page race (index.tsx): the effect that works out the converter when the Convert tab opens used the render's stale `conv`, so a value typed right after switching tabs was overwritten with an empty answer. conv now has a synchronously updated ref (`latestConv`), used by that effect.
4. A11y/rig: the Result group had `aria-label="Result"`, which replaced its content in the AT-SPI tree, so the rig could not see "42". It is now `aria-labelledby` a visually hidden "Result" word (class `.sr`, added to calc.css) plus the answer text (accessible name "Result 42"). t_calculator.sh now matches `^panel:Result N$` (the old `":6"` match was also hit by the "6" key button, so the Esc check could never pass).
5. atspi_check: in an app window WebKitGTK adds an unnamed, childless, focusable `text` node (EditableText, collects typed keys for the input method; it is not page content, and the page tree under it is fully named) next to the page's scroll pane. New opt-in flag `--allow-webkit-input` (only t_calculator uses it; narrow: role text, no name, no children, depth 3) skips exactly that node. The default check used by t_a11y is unchanged.

GREEN (all through /Users/arunachalamk/code/pikko-remote-tests/tools/local-slot.sh):
- `desktop/docker/ui-run.sh npm run typecheck` rc 0; `npm run lint` rc 0; `npm run build:test` ok.
- `ui-run.sh npx playwright test calculator --update-snapshots` then without: 12 passed (all spec tests incl. goldens calc-standard, calc-scientific, calc-convert, and axe serious/critical clean).
- `rig-run.sh` with PIKKO_UI_DIST=/src/desktop/ui/dist: `cargo clippy -p pikko-app-host -p pikko-app-bridge -p pikko-web-host --all-targets -D warnings` rc 0; same with test-hooks features rc 0; `cargo test -p pikko-app-host --features test-hooks`: 20 passed.
- `rig-run.sh desktop/docker/app-tests/run.sh t_calculator t_host t_hidden`: PASS calculator, PASS host, PASS hidden, ALL APP TESTS PASSED.
Rust native tests for apps-core/app-bridge/CalculatorCore were green earlier (see git history).

## Files changed this session
desktop/ui/src/apps/calculator/index.tsx, calc.css; desktop/ui/tests/harness.ts, calculator.spec.ts; desktop/ui/tests/goldens/calc-{standard,scientific,convert}.png (new); desktop/docker/app-tests/t_calculator.sh; desktop/docker/rig/atspi_check.py.

## Concerns
- Goldens are new and unapproved: for founder approval at Task 8.
- `--allow-webkit-input` relaxes the a11y checker for one known WebKit-internal node; Task 8/9 reviewers should confirm they are happy with that.
- CalcEvalReply carries an extra `history` field beyond the brief's {text, error}.
- cargo in the rig needs PIKKO_UI_DIST (set by the shell/app test helpers, not by a bare `rig-run.sh cargo ...`).
