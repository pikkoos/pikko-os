# Task 37 report: fidelity gate in CI and release check

Base: e1d4761

Built (nothing run, per P36):
- core/fidelity/run.sh: `--junit <file>` option (JUnit XML, one testcase per check); output unchanged.
- core/fidelity/gate.sh: exits 0 only if the saved run output has `FIDELITY OK 60/60` (count overridable) and no FAIL line; missing/empty/short/failed all exit 1.
- core/fidelity/FOUNDER-CHECK.txt: plain-text checklist for Task 38.
- .github/workflows/ci.yml core-office: runs the suite with --junit, tees fidelity.log, runs gate.sh, uploads report.
- .github/workflows/release.yml: new `fidelity-gate` job (latest ci.yml run on the tagged commit must have core-office = success, else exit 1); `publish` now needs it.

Left out: testdata/red.txt and green.txt and the red/green steps (tests, P36).

Concerns:
- Unverified: nothing was executed, including the workflow YAML and run.sh edits (only `bash -n`/`sh -n`).
- The gate looks at the latest ci.yml run for the commit; a tag on a commit that never had a CI run (or CI still running) blocks the release by design.
- If Task 7 took the WebKit PDF fallback, the CI step needs splitting into two 30/30 halves; it assumes a single 60/60 run.
- workflow-test.sh was not re-run; it does not inspect the new job.
