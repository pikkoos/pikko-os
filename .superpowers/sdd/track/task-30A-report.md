# Task 30A report: the `pikko-install` CLI and its packaging

Status: DONE_WITH_CONCERNS (all tests green; concerns below).
Base e4aabd1 (sp6-track). Commits: `1359fb9 docs: plan task 30A for the pikko-install CLI`, then the code commit `os: pikko-install command-line program for the installer shims, packaged in pikko-live` (head: see git log).

## Plan amendment (separate commit 1359fb9)
`### Task 30A: pikko-install CLI and packaging` added after Task 30, same style (Files, Interfaces with the exact CLI contract, Steps 1-5). Dependency table: new row `30A ... can start now (after 23-30)`; Task 31's row now also says `30A`.

## Contract as built (derived from pikko-job/main.py, prep.py, the t_screens.sh stub, the Task 30 report and Task 31's brief)
Fixed argv only; anything else is exit 2 before any program starts, and argv is never echoed.
- `check --json`: read-only. One JSON object, exit 0: `{"refusals": [Refusal], "disk": DiskFacts|null, "resume": null|{"done","answers"}, "notes": [..]}`. Refusals = `checks()` of the chosen disk (through `ReadOnly`, the P25 probes only) + the planner's `NotEnoughSpace`/`NoUefiWindows` for Install beside. Chosen disk = non-removable whole disk, never the live medium (`/cdrom`), Windows first, then largest. No disk: `UnsupportedLayout("no drive to install on was found")` (+ `BiosBoot`/`NeedPower` as they apply). `resume` only when an unfinished journal is found and `resume_verdict` says Continue; it is read through a read-only vfat mount of the disk's ESP (the only mount `check` does). Exit 1 with no stdout when the drives cannot be read (prep.py then shows generic_failure).
- `stage <StageId> [--target DIR]`: exactly one stage through the Task 25 `Engine` (journal, units, kill points, guards). Stdin: `{"mode","linux_mb","disk_id","typed_name","answers","secrets":{"account_password"?,"luks_passphrase"?}}`, `deny_unknown_fields` everywhere, max 1 MiB, read into a pre-sized `Zeroizing` buffer that is wiped right after parsing (good or bad); serde's error text is never shown (it can quote a value). `--target` only with MountTarget, only in Advanced, absolute, plain, and a mount point in `/proc/self/mountinfo`; it is remembered for the later stages. Order is enforced per mode (Advanced skips SavePtable/CreatePartitions/Format; asking for them is refused). `Checks` with no journal is the only start: disk must be the chosen disk, checks must pass, `plan(mode, facts)` must accept (Beside: the disk's first Windows partition + `linux_mb`; Replace: exact typed name), then the journal + `install-facts.json` (facts the plan was made from, target) are written. Later stages need the journal; mode kind + disk must match (Replace also the typed name; Beside's size comes from the journal, because the slider is shown again on Resume) and `resume_verdict` must say Continue. A finished journal, or an unfinished one when the person now chose Replace, is set aside (renamed, never deleted, so an old `ptable.dump` is never reused).
  Exit codes: 0 done/skipped, 20 PlugIn (also `NeedPower` at Checks), 21 PutStickBack, 22 NeedSecrets, 2 bad argv/stdin, 3 refused in plain words (checks, planner, order, resume), 1 failed (Task 29 `failure_report`: rollback where allowed, log next to the journal; after a rollback the journal is set aside so a new attempt starts clean). Stdout: one JSON line `{"stage","result":"done|skipped|paused|refused|failed|bad_request","refusal"?,"words"?}`. Stage log lines go to stderr (no secrets by construction; the job throws both away).
- `verify-boot`: Task 28 `verify_boot` on `/target/boot/efi` if mounted, else `/boot/efi`; 0 or 1 with words.
- `resume`: read-only; `null` exit 1 when nothing unfinished; else `{"done","answers","mode","disk_id","verdict":"continue"|"refuse","words"?}`, exit 0 or 3.
- Where the journal lives (R2): Beside: Windows' ESP mounted at `/run/pikko-install/esp` from Checks on. Replace: `/run/pikko-install/journal.json` until Format made the new ESP, then moved onto it (with ptable.dump and the facts). Advanced: in /run until MountTarget, then onto the ESP Calamares mounted at `<target>/boot/efi`, if any. A fresh start unmounts anything of an earlier attempt in this boot first.
- Stages built by the CLI: `Checks` (records that checks + plan passed) and `Finish` (copies the finished journal and the saved table into `<target>/var/log/pikko-install/`); the rest are the library's. CopySystem reads `/cdrom/casper/filesystem.squashfs`, copied into `/run/pikko-install/ram` when `stick_policy` says CopyToRam. Guards: MediumWatch (when a live medium is mounted) and PowerWatch. Inhibit lock held while a stage runs (best effort).
- Test builds only (feature `fault-injection`): `PIKKO_INSTALL_TEST_ROOT` (prefix for /run, /target, /cdrom, /sys/firmware/efi, /proc/{mounts,cmdline,meminfo}, power supplies), `PIKKO_INSTALL_TEST_DISKS` (loop devices only, asserted), `PIKKO_INSTALL_TEST_SETTLE`. A package build reads no environment.
- pikko-job: exit 22 now maps to a new `needs_secrets` screen (screens.toml: "Your password is needed again"); before, it fell through to generic_failure with EXIT_SECRETS unused. Docstring updated.

## Files
- New: `os/install/src/cli/{mod.rs,args.rs,payload.rs,run.rs}`, `os/install/src/bin/pikko-install.rs`, `os/install/tests/cli.rs`, `os/docker/install-tests/t_cli.sh`, `os/calamares/tests/t_contract.py`.
- Changed: `os/install/{Cargo.toml,src/lib.rs}`, `os/calamares/modules/pikko-job/main.py`, `os/calamares/copy/screens.toml`, `os/calamares/tests/t_unit.py`, `os/packaging/pikko-live/{install.list,control.in,README}`, `os/docker/install-tests/{run.sh,mknod-parts.sh}` (`--fresh`), `os/docker/image-tests/t_packages.sh`.

## Packaging
- `pikko-live/install.list`: `target/release/pikko-install usr/bin/pikko-install 755` (Task 48 puts the installer in pikko-live).
- `build-debs.sh` already runs `cargo build --release --workspace --bins`, which builds it (no required feature). Seen in the slot: `build-debs.sh --arch amd64` built all five debs and `dpkg-deb -c pikko-live_*.deb` lists `-rwxr-xr-x ./usr/bin/pikko-install` (log `task-30A-green2-pkg.txt`).
- `t_packages.sh install_lists_match_built_files`: now skips bins with a required feature (the five `install-*-harness` test bins, which build-debs never builds and which made the check fail already). Run in the slot on the fresh debs, it now reports only `built but in no package: pikko-snapup pikko-usb` (concern 6); pikko-install is seen.

## Tests: RED / GREEN
- RED: `cargo test -p pikko-install --test cli` failed to compile (no `cli` module): `.superpowers/sdd/track/task-30A-red.txt`. `t_unit.py` new `test_exit_22_shows_needs_secrets` failed (no needs_secrets screen, 22 -> generic_failure) before the job fix.
- Honest note: `t_contract.py` and `t_cli.sh` were written after the CLI code existed, so they have no separate RED run; they first ran green.
- GREEN native (macOS): `cargo test -p pikko-install` all suites pass (cli: 12); clippy (all targets, with and without fault-injection) and fmt clean; `python3 -B os/calamares/tests/t_unit.py` 36 OK; `t_contract.py` 5 OK against a native fault-injection build with an empty test root (nothing written there); lint-copy 0 problems; shellcheck -S warning clean.
- GREEN Docker (slot, `OS_RIG_SUFFIX=-sp6 os/docker/os-run.sh --privileged os/docker/install-tests/run.sh t_cli`): unit tests (cli 12, disk 9, system 16) + t_cli 60 checks ok, `INSTALL DISK TESTS OK` (`task-30A-green.txt`). Run 2, after a last change to `start()` (unmount an earlier attempt before a fresh start), again 60/60 and `INSTALL DISK TESTS OK` (`task-30A-green2-pkg.txt`).
  Covered on loop disks made from files: check on mkntfs states (clean/no room -> NotEnoughSpace, hibernated, marked for check, BIOS -> BiosBoot first) with the loop device's sha256 unchanged; prep.py reads the output; Beside Checks..CopySystem with a power cut (`PIKKO_INSTALL_KILL_AT=CreatePartitions`, exit 137), "restart" (unmount, /run wiped), `resume` and `check` find the journal read-only, rerun skips done stages, saved table not re-saved, journal done list once each; Configure without password exits 22 and the job shows needs_secrets, then with it completes (account made by pikko-install); the fixture password is in no file of the ESP, journal, /run, logs or target; Windows C:, Recovery, ESP Windows files and old table entries unchanged; Replace refusals (wrong capital, other disk, stage before Checks) change nothing, then Checks..MountTarget with the journal moving from /run to the new ESP after Format; Advanced refuses SavePtable and an unmounted target, accepts a mounted one and remembers it. Contract (t_contract.py) also inside Docker.
- Task 30's rig tests (t_screens.sh, Calamares UI) keep the stub: the rig has no disk and no root, so the real binary cannot run there. t_contract.py instead runs pikko-job's own `argv_for`/`payload_for`/`run_stage`/`failure_for` and prep.py's `run_check` against the real binary, and t_cli.sh drives every stage through that same job code.

## Concerns
1. Refusal words reach the person only as the generic_failure screen: pikko-job throws away stdout, so a stage refusal (exit 3) or failure (exit 1) shows "Something went wrong", not the planner's words. The CLI prints them as JSON; showing them needs a job change (read stdout) and screen ids for exit 3. Not done here.
2. Not exercised here (Task 31 / QEMU): Bootloader, Finish and verify-boot through the CLI (need OVMF efivars), the stick and power guards in a real live session, Inhibit under logind, the Advanced journal move onto a Calamares-mounted ESP, LUKS through the CLI.
3. `check` mounts the chosen disk's ESP read-only (vfat) to look for a journal; the read-only checks themselves stay inside `ReadOnly`. Flagging in case the founder wants resume detection without any mount.
4. The disk the install may use is `check`'s choice only (Windows disk first, else largest). A second internal disk can be used only through Advanced.
5. pikko-live `Depends` does not yet list the tools pikko-install starts (ntfs-3g, btrfs-progs, dosfstools, e2fsprogs, cryptsetup, efibootmgr, squashfs-tools, smartmontools, pciutils); Task 48 owns that list. The Calamares config, launcher and polkit action are still not packaged (Task 48, as Task 30 said).
6. `install_lists_match_built_files` will still fail on `pikko-snapup` and `pikko-usb`, which are in no install.list (Tasks 39-42 / 35, Task 48); not touched.
7. On Resume the choices view has no pre-fill for the mode; the person must pick the same kind of install (and for Replace type the name again). Beside's size is taken from the journal whatever the slider says.
8. serde_json may keep an unescaped copy of a secret in its own scratch buffer while parsing a string that has escapes; that buffer is freed, not wiped. The stdin buffer and `Secrets` are wiped.

## Cleanup
Scratch target dir deleted; Docker leftovers of this task removed (loop devices are detached by the tests; `os/target/install-tests` removed by run.sh). The small test system squashfs stays cached in the rig volume at `os/target/install-cache/cli-rootfs.squashfs` (like Task 27's cache).

## Fix round 1
Base 9b37d95. Commits: `0e10845 docs: task 30A refusal words in the job, safe set-aside and unfinished installs` (plan), then `os: pikko-install refusals in plain words, safe set-aside, no dead end after a refused resume` (head: see git log).

RED first, captured: `task-30A-fix1-red.txt`. The Rust `cli` test did not compile (no `Finish`, no `old_attempt_leftovers`, no `Refusal::UnfinishedInstall`). In `t_unit.py`, 4 failed: exit 3 words, exit 1 honesty, `run_stage` reading the line, the prep screen for the unfinished install.

### Blocking
1. **Refusals in plain words.** `run_stage` now keeps the CLI's one JSON line, which holds words and a refusal id and never a secret. Stderr is still thrown away and nothing is logged. `failure_for(code, words, line)` works as follows:
   - **Exit 3 (refused, nothing changed):** the refusal's own screen title (snake_case of the variant, else the new `refused` screen) over the CLI's own words. With no words, it uses the `refused` body ("Nothing was changed…").
   - **Exit 1 and anything else:** `generic_failure`, using the CLI's words. Those words come from Task 29's `failure_report` and say whether the drive was put back. The generic body no longer claims a rollback: "The installer stopped before it finished…".
   - Plan line amended.
   - Tests: `t_unit` `test_exit_3_shows_the_planners_own_words` and `test_exit_1_uses_the_installers_words_and_claims_no_rollback_itself`. `t_contract` `test_a_refusal_shows_the_clis_own_words` uses the real binary and the job's code. `t_cli` `refusal_shows_the_planners_own_words` shows the hibernated title with the planner's body, through the job's `failure_for`. This is a contract check, not the Calamares UI rig.
2. **A refused resume is no longer a dead end.** My choice is to set the old attempt aside automatically only when that is provably safe, and otherwise to say exactly what to do.
   - **When it is safe:** `old_attempt_leftovers(j, now)` lists the partitions that attempt made which are still on the disk. For Beside, these are the partitions not in the table it saved before any change. For Replace after `CreatePartitions` started, every partition counts. Advanced made none.
   - **Nothing left:** setting the attempt aside touches only our own journal files. Nothing of Windows or of the old attempt remains to resume or undo, so `check` adds a note and Install beside proceeds. `Checks` renames the old files to `*.abandoned`, never deleting them.
   - **Leftovers:** `check` reports the new soft refusal `UnfinishedInstall { leftover_mb }`, with its own screen. prep turns Beside off and keeps Replace. The words name two ways out: delete the partitions with no drive letter (about N GB) in Windows' Disk Management, or choose Replace. Beside over leftovers is refused with the same words.
   - **Why no automatic rollback:** the saved table no longer matches the disk, so putting it back could undo the person's own change to Windows.
   - **Consistent with R13 and Task 25:** nothing is ever resumed against a refused verdict, the checks are not bent, and a rename is the only write.
   - `resume` now reports `leftover_mb` and the same words.
   - Tested on loop disks (`unfinished_install_is_never_a_silent_dead_end` and the lines around it). The setup is an unfinished Beside with its partitions made, then Windows' recovery entry deleted, then a restart. `check` reports `UnfinishedInstall` with no resume offered. prep shows soft, install on, Beside off. `resume` exits 3. Beside is refused with the words and the table and ESP stay identical.
     - **Replace way out:** with the exact name, Checks succeeds and the old journal survives as `journal.json.replaced`.
     - **Keep-Windows way out:** after the leftovers are deleted, `check` notes the set-aside and Beside Checks succeeds, leaving `journal.json.abandoned` beside a fresh journal.
3. **A refused Replace changes nothing.**
   - **Matching disk only:** `this_boot`, `on_disk_ro` and `find_journal` return a journal only when its disk is the request's (or the chosen) disk.
   - **Set-aside after acceptance:** the old journal is now set aside inside `start()`, only after the checks and `plan()` accept the request, and only when the old journal's disk is the chosen disk.
   - **Correct ESP:** `start()` also makes sure the ESP mounted at the fixed place is the planned one before writing.
   - **Ordering:** `settle_home` now runs only after every refusal check.
   - **Test:**
     - After a restart: an unfinished Beside is on the ESP; a Replace with a wrong capital and a Replace for `loop999` are both refused. p1's sha256 and FAT's dirty byte are identical before and after, and the ESP stays mounted read-only.
     - Same boot: the files under `EFI/pikko-install` are identical before and after.

### Minors
- **Read-only until accepted:** a found ESP is mounted read-only. It is remounted read-write (`writable()`) only after every check passed, for the engine, the set-aside or `start()`. The dirty-byte check (offset 0x41, FAT32) has a negative control: a read-write mount turns it from 0 to 1.
- **Failure log:** I chose to keep it next to the journal and move it with the journal. `settle_home` now carries `install-log.txt` (and `ptable.dump`) onto the ESP once one exists. So for Replace before `Format`, and Advanced before `MountTarget`, the log is in `/run/pikko-install` and is lost on a restart. No stable place exists then: the drive's old ESP is about to be erased. `set_aside` keeps the log too. This is documented in run.rs and in the plan.
- **Stderr captured:** every `t_cli` run that is given the password goes through `drive --capture`, which saves the binary's whole stdout and stderr. The password grep covers that file.
- **Finish tested:** `finish_mirrors_the_finished_journal_into_the_target` runs Finish through the Engine. It checks that the finished journal and the table are copied, that neither file holds the password, and that a rerun changes nothing.
- **Names aligned with the plan:**
  - `cli.rs`: `payload_refuses_unknown_keys_and_argv_secrets`, `password_never_in_output_and_buffer_wiped`, `binary_usage_errors_exit_2`.
  - `t_cli`: `check_json_reports_refusals_on_mkntfs_images`, `kill_then_resume_skips_done_stages`, `stage_without_password_exits_22_then_completes`.
  - `t_contract`: `test_exit_22_shows_needs_secrets`.
  - New test names were added to the plan.
- **Test-only fix:** `t_cli`'s disk setup now makes fresh `/dev/loopNp*` nodes. Fix run 1 went red at the dead-end setup because nodes left by the Replace section under the same loop number pointed at old minors. This was a test fault; the product code did not change.

### Results
- Native:
  - `cargo test -p pikko-install`: all pass (cli 15). Clippy and fmt are clean.
  - `t_unit.py`: 40 OK. `t_contract.py`: 7 OK, with nothing written to the test root.
  - lint-copy: 0 problems. Shellcheck is clean on my scripts (the existing warning in `t_hard.sh` is Task 29's).
- Docker (slot, `run.sh t_cli`):
  - Fix run 1: RED, the test fault above.
  - Fix run 2: 82 checks ok, `INSTALL DISK TESTS OK` (`task-30A-fix1-green.txt`).
  - Fix run 3 was queued behind another session's slot job and stopped by the coordinator during a usage-limit pause, so it has no result.
  - Final, after the pause: one slot job ran `run.sh t_cli` twice. Both runs: unit tests (cli 15, disk 9, system 16), t_cli 82/82 ok, `INSTALL DISK TESTS OK`, exit 0 (`task-30A-fix1-green2x.txt`).
  - Before that job, natively again: t_unit 40 OK, t_contract 7 OK, all 12 Rust suites ok.

### Parked (Task 48)
pikko-live `Depends` (squashfs-tools, grub-efi/shim, and the tools the CLI runs), and the pikko-snapup and pikko-usb install.list lines.

### Concerns left
- The Calamares UI rig still uses the stub. The refusal words are checked through the job's own functions and the real binary, not on screen.
- Bootloader, Finish and verify-boot on real firmware are for Task 31.

## Fix round 2
Base 18b670f. Commits: `908b55b docs: task 30A finds a journal by its disk's own start-up partition, and counts only the attempt's own partitions` (plan), then `os: pikko-install finds an unfinished install after a disk name change and counts only its own partitions` (head: see git log).

RED first, captured in `task-30A-fix2-red.txt`:
- The Rust `cli` test did not compile: no `as_named`, `rename_node`, `payload_matches_on` or `failure_report_at`, and leftovers had the old signature.
- `t_unit`: `test_every_refusal_gets_its_own_title_from_preps_mapping` errored (the job had no SCREEN_OF; BitLocker would get `bit_locker`, so the generic title). `test_a_replace_attempt_gets_replace_words_not_keep_windows` failed.

### Blocking
1. **A disk is identified by its own start-up partition (ESP), not by the kernel's name for it.** I chose this over the GPT disk GUID because a Replace rewrites the GUID with its new table. A journal found on the disk's own ESP is always that disk's, whatever name it recorded.
   - **Where it applies:** `on_disk_ro` no longer filters by name. `this_boot` accepts the journal on the ESP mounted at the fixed place when that ESP is a partition of the request's disk. It keeps the name filter only for the journal kept in /run, because names do not change within a boot.
   - **Safety:** `resume_verdict` still checks size and table consistency, on the disk's facts renamed back to the journal's names (`as_named`, `rename_node`). The journal, its `plan_hash` and the saved table are never rewritten.
   - **Disk stages:** they plan from the saved facts under the old names, then run on the disk's current devices (`disk_setup(.., cur_id)`, with `reuse_esp` renamed). `settle_home` also uses the current name.
   - **Matching:** `payload_matches_on(j, req, same_disk)` replaces matching by name.
   - **No silent set-aside:** `start()` now refuses (exit 3) when an unfinished journal sits where the new one would go and it was not the one checked for leftovers. A set-aside without the leftover check is no longer possible.
   - **Docker test (real rename):** after the power cut and restart, the image is re-attached under another loop number (`renamed loop0 -> loop1`). Then `resume` and `check` find the journal, and Replace with a wrong name or for `loop999` is refused with the ESP sha256 and dirty byte unchanged. Beside resumes and finishes Format through CopySystem on the new devices, with nothing set aside and `original.disk_id` still the old name (`beside_after_a_name_change_resumes_and_sets_nothing_aside`). Both dead-end flows also run after a rename.
2. **Leftovers by start, size and planned region.** `old_attempt_leftovers(j, now, region, pikko_named)` counts a partition only if it is absent from the saved table by (start, size) and either:
   - carries Pikko's own partition name, or
   - overlaps the free space the attempt was planned into and is not a Windows or ESP kind.

   The region is `plan(mode, saved facts).layout.region`, read from the notes next to the journal. A Replace that started counts every new entry; Advanced counts none.
   - Unit test `a_new_windows_partition_outside_the_region_never_blocks`: a Windows recovery partition outside the region does not count, nor does an unknown one outside it, nor a Windows kind inside it. One the attempt made inside the region counts, and so does a pikko-named one anywhere.
   - Docker test: after the leftovers are deleted, a recovery-type partition is added outside the region. `check` reports no UnfinishedInstall and Beside goes ahead.

### Minors
- **Refusal titles:** main.py now has `SCREEN_OF`, a copy of prep.py's that a unit test pins equal. A Calamares job cannot import the preflight module. Every refusal variant gets its own title.
- **Failure log words:** `failure_report_at(.., on_drive)` says "saved on the drive" only when the journal is on the ESP. Otherwise it says the log "was kept for this session only: it is gone once the computer restarts".
- **UnfinishedInstall wording:** it now carries `replace_started`. A Beside attempt keeps the "right after Windows / To keep Windows" words. A Replace attempt that had started gets plain words about choosing Replace again, with its own screen `unfinished_replace` in prep.

### Results
- Native: `cargo test -p pikko-install` all pass (cli 18); clippy (with and without fault-injection) and fmt clean. `t_unit` 42 OK, `t_contract` 7 OK, lint-copy 0 problems, shellcheck clean.
- Docker (one slot job, `run.sh t_cli` twice): both runs `renamed loop0 -> loop1`, unit tests ok, t_cli 84/84 ok, `INSTALL DISK TESTS OK`, exit 0 (`task-30A-fix2-green2x.txt`).

### Concern
A rollback after a name change writes the saved table, whose lines carry the old device name, to the disk under its new name. Windows is safe either way: our partitions are deleted first by start sector. But sfdisk may reject the old names, and then the rollback reports NotAllowed rather than restoring the table. This is untested.

## Fix round 3
Base 93a137e. Commit: `os: pikko-install rolls back under the disk's current name and refuses before any change` (head: see git log). No plan change was needed: the plan already says the failure words report what happened and that the journal is only ever written on the request's disk.

RED first, captured in `task-30A-fix3-red.txt`:
- Compile: there was no `journal_may_move_to` and no `RollbackOutcome::Incomplete`.
- Behaviour: I added only those two names, with no logic change. Then `rollback_after_a_rename_writes_the_table_under_the_new_name_and_checks_it` and `a_rollback_that_wrote_but_could_not_be_checked_says_so` failed.
- Docker, `run.sh t_cli` on the unfixed code: `failure_words_are_true_after_rename`, `rolled_back_journal_is_set_aside`, `no_loop_after_a_rollback` and `guard_refusal_leaves_the_esp_byte_identical` failed, and the unit step was red too.
  - In that run, `rollback_after_rename_restores_the_table_exactly` passed: sfdisk did accept the old names and the table came back, just as the review predicted. But the check that follows compared against the old names, failed, and reported NotAllowed. So the person read false words, the journal stayed, and `check` offered Resume again, which is the loop.

### Blocking: a rollback after a disk rename
- **Renamed before writing:** `rename_dump` rewrites the saved table's `device:` line and its partition lines from the old disk name (taken from the dump itself) to the disk's current device. This happens before anything is written, so the write and the check use one name. `normalise_dump` then compares like with like.
- **Words say what happened:** `rollback_detailed` reports whether it wrote anything before it stopped. `failure_report` uses that:
  - **NotAllowed:** refused before any write, so "left the drive as it is and did not remove anything" is now true.
  - **Incomplete (new):** it wrote but could not finish or confirm. The words say "Pikko began to put the drive back but could not finish it, so some partitions Pikko made may still be on the drive. Pikko never removes Windows' own partitions."
  - The public `rollback` API is unchanged.
- **No loop:** the CLI sets the journal aside after RolledBack (`*.rolled-back`) and after Incomplete (`*.rollback-incomplete`), so neither can loop back into a resume. Files are renamed, never deleted.
- Native tests use a scripted sfdisk: the written table carries only the new names, the delete targets only our entries 4 and 5, the result is RolledBack with true words, and an unconfirmed write gives Incomplete words.
- Docker test on a real rename (loop0 to loop1):
  - Beside runs to Format, then a restart and the rename.
  - CopySystem fails because the image is gone.
  - The job shows "put the drive back the way it was".
  - The table sha256 (names normalised) equals the original.
  - The journal is `journal.json.rolled-back`.
  - `check` offers no resume and no UnfinishedInstall.

### start() guard
- **Before any change:** the check for an unfinished journal at the new journal's place now runs before anything is changed. It reads that place read-only: the mounted ESP if it is the planned one, else a read-only probe mount, else `/run`. It refuses before `unmount_target`, before any set-aside and before any read-write mount.
- **Words:** "An earlier install that did not finish is still open in this session, so nothing was changed. Restart the computer from the stick, then start the installer again." A restart clears /run, and the journal on the disk is then found and checked normally.
- **Docker test:** disk B holds an unfinished Beside, and disk A started a Replace in this session, so its journal is in /run. A Replace on B is then refused at the guard, with B's ESP sha256 and FAT dirty byte unchanged. Before the fix, B's journal had already been renamed and its ESP mounted read-write.

### Two-disk Advanced
I chose to keep the journal in /run rather than refuse:
- **The rule:** `settle_home` moves the journal onto `<target>/boot/efi` only if that is an ESP of the request's own disk (`journal_may_move_to`). Otherwise the journal stays in /run and a stderr note says so.
- **Why:** the installer never writes to a drive the request did not name. Refusing would block a legitimate Advanced layout, such as using the Windows disk's ESP while installing to a second disk. And Advanced promises no resume before the copy stage (R1), so all that is lost is a resume across a restart.
- **Words to match:** a failure log in that case is described as "kept for this session only", because the journal is in /run.
- **Test:** unit test `advanced_moves_the_journal_only_onto_its_own_disks_esp`.

### Results
- Native: `cargo test -p pikko-install` all pass (cli 21, guard 16 unchanged); clippy and fmt clean; `t_unit` 42 OK; `t_contract` 7 OK; shellcheck clean.
- Docker (one slot job, `run.sh t_cli` twice): both runs renamed loop0 to loop1 (also for the rollback case), with unit tests ok, t_cli 95/95 ok and `INSTALL DISK TESTS OK`, exit 0 (`task-30A-fix3-green2x.txt`).
