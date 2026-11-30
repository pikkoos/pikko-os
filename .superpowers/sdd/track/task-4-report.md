# Task 4 report: Spike B, Calamares as installer frame

Base: 6073c23 (earlier spike B commits fbc1fb2 skeleton and 6073c23 probes already on the branch). Status: DONE_WITH_CONCERNS.

Built: fixes to `run.sh`/`probes.sh`/module-probe config (settings keys, qml dir, module search path, wtype typing, gating probes, qtcore), `RESULT.md`.

RED: https://github.com/pikkoos/pikko-os/actions/runs/46456402391 (at 6073c23): P1-P5 FAIL (missing settings keys, no qml dir). The skeleton commit fbc1fb2 was not run on its own.
Iterations: runs 46458623331, 46462599481, 46465986173, 46469671747, 46470887547, 46472156990, 46473614136, 46474689732.
GREEN: https://github.com/pikkoos/pikko-os/actions/runs/46476156226: P1, P2, P3, P4, P4b, P5 PASS, P6 recorded yes; exit 0.

Concerns: QML views cannot write global storage or gate Next (see RESULT.md); the real `partition` module was not run; the literal plan command is replaced by running `run.sh` directly; artifact upload by the runner holds no files (logs are in the run output).
