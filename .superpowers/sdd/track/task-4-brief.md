### Task 4: Spike B, Calamares as the installer frame

**Files:**
- Create: `os/spikes/b-calamares/{run.sh,RESULT.md,module-probe/}`.

**Interfaces:**
- **Consumes:** SP1 Task 1's `desktop/docker/rig-run.sh` and `desktop/docker/rig/rig.sh` (labwc headless, `rig_up`, `rig_shot`, `rig_atspi_dump`; **finished and on the branch**), calamares from universe. The rig runs natively on the Mac (arm64); Calamares's UI behaviour does not depend on the CPU architecture.
- **Produces:** `RESULT.md` with pass/fail and notes for each criterion, consumed by Tasks 29-30:
  - **P1** calamares 3.3.14 starts under the rig with a custom `branding.desc`, and a screenshot shows our colours;
  - **P2** a Python job module can run one fixed-argv program and report progress (`libcalamares.job.setprogress`) and failure;
  - **P3** a custom view step renders (QML view module, or Qt widgets if QML is unavailable); record which and how it receives data (global storage JSON) and sets "Next" enabled/disabled;
  - **P4** Calamares runs the sequence welcome → language → keyboard → locale → `users` **view** → our views, with **only our job modules in `exec`** (no `partition`, no `mount`, no `users` job); record the exact global-storage keys the `users` view fills (login, full name, hostname, password), prove a Python job shim can read them and pipe them to a child process's stdin without writing a file, and prove `rootMountPoint` is unset and unused (our jobs use a fixed `/target`, R11);
  - **P4b** the same sequence for Advanced, with Calamares's `partition` and `mount` modules in `exec` before our jobs: record where `rootMountPoint` points so Task 30 can pass it as `--target`;
  - **P5** how to drive the sequence without a human for tests (`calamares -d` options or the test-module tool, or `wtype` in the rig), exact command;
  - **P6** Qt exposes accessible names in the AT-SPI dump.
- [ ] **Step 1:** Write `run.sh`: it installs calamares in the rig image layer (`os-run.sh` extra layer or `apt-get` at run time in the container), runs each probe, and prints `P1 PASS`… lines.
- [ ] **Step 2:** Run `desktop/docker/rig-run.sh os/spikes/b-calamares/run.sh`. Expected: FAIL.
- [ ] **Step 3:** Build the probes (a throwaway `module-probe/` job and view module). Write `RESULT.md`.
- [ ] **Step 4:** Rerun. Expected: P1-P5 PASS (P6 recorded either way). **If P1, P2 or P4 fails, the plan stops** and the controller brings the choice to the founder; this plan does not pre-decide it. Spec risk 11's fallback is Ubuntu's own installer, which is a snap in 26.04 and would need snapd on the image (the founder's snapd-on-demand decision says no snapd preinstalled), so the options for him include that, a different installer frame, or Pikko's own installer screens, each with its cost. Tasks 27, 29-31 wait for his answer.
- [ ] **Step 5: Commit** `os: spike B result, Calamares as installer frame`.

