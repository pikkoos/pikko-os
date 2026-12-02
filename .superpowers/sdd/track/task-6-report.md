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
