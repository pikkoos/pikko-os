# Task 5 report: Calculator app (status: BLOCKED on disk for the Docker runs)

Base: 136aedc. The desktop-core merge was already complete (no merge in progress) and the runner hang fix (9f20b85: per-test deadline, output to a file, process-group sweep; cause: stray rig daemons held the stdout pipe) is present; `run-selftest.sh` passes natively.

## Built
- apps-core: eval_text, convert_text, History::from_rows/clear (+ tests). Also fixed 4 clippy collapsible-if errors in files.rs (Task 9 file; behaviour unchanged) because pikko-app-host now depends on apps-core and clippy -D warnings fails on them in the rig toolchain.
- app-bridge: CalcEval, CalcConvert, CalcLoadState, CalcSaveState, CalcGrouping + types, size limits in decode, regenerated TS. No pikko-ipc change (P17 not touched).
- app-host: apps/calculator.rs (CalculatorCore pure, state file ~/.local/state/pikko/apps/calculator.json, 0600/0700, atomic, symlink refused, LC_ALL/LC_NUMERIC/LANG grouping), backend_for wiring.
- UI: apps/calculator (index.tsx, entry.ts, calc.css), mock-appbridge.ts, harness mountApp, calculator.spec.ts.
- Rig: t_calculator.sh, apphost.sh APP_PAGE override. Desktop entry Icon fixed.

## Evidence
- RED (Rust): tests written first, failed to compile (missing items). GREEN native: apps-core 13 calc tests, app-bridge 20+17+3+6, CalculatorCore 13 tests (run in a scratch crate on the Mac).
- Docker UI (typecheck passed once; lint had one bad eslint comment, since removed), Playwright, goldens, rig t_host/t_hidden/t_calculator, app-host clippy/tests: NOT RUN to completion. First slot job ran with a stale harness (my own revert mistake), the second was refused by the slot (6-11 GB free, needs 12). Goldens (calc-standard/scientific/convert) are not created.

## Concerns
- Everything Docker-side is unverified; spec, page and t_calculator (AT-SPI names for "42", Tab Tab Enter opening History, atspi_check --app pikko-app) were never executed.
- Mac disk at 11 GB; cold rig build needs more. Next step: rerun /private/tmp/.../scratchpad/sp5t5-job.sh via local-slot when 12 GB free.
- I accidentally ran `cargo fmt --all` and reverted unrelated reformatting; only my files remain changed.
- CalcEvalReply carries an extra `history` field beyond the brief's {text, error}.
