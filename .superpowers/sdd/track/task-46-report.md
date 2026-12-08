# Task 46 report: whole-system memory gate

Base: 6b1c6b8

Built
- desktop/shell-core/src/mem.rs: `system_used_mb(meminfo) -> Option<u64>` (MemTotal - MemAvailable, rounded MB, None if either line is missing), `gate_system` (exact words "Over the limit: whole system {x} MB > {limit} MB"; unreadable meminfo fails), `GateSpec` + `parse_gate_spec` (accepts `shell+compositor=<MB>` and `system=<MB>`). Old `parse_gate` kept so existing tests still compile.
- desktop/session/src/bin/pikko-mem.rs: `--gate system=<MB>`; prints the system figure, exits 1 when over or unreadable.
- os/docker/image-tests/t_memory.sh (new): boots the ISO with 8 GB, waits for PIKKO LIVE READY, idles 120 s, reads meminfo over serial, reports the figure. Report only; fails only if unmeasurable.
- .github/workflows/image.yml: `memory` job (not run).

Left out
- Tests and RED/GREEN steps (ruling P36). Nothing run except `cargo check -p pikko-shell-core` (passes).
- pikko-session not checked: it does not compile on macOS (libc pipe).

Concerns
- The 120 s idle wait is in t_memory.sh, not in pikko-mem, so a bare `pikko-mem --gate system=` measures immediately.
- t_memory.sh sends its command on the serial console, assuming a root shell there on the live image; untested (stub image may differ).
- The memory job repeats the ISO build of the boot job (CI time).

## Fix round 1
- pikko-mem `--gate system=<MB>` now sleeps 120 s before reading /proc/meminfo (stderr notice). Override with `--idle <s>` or env `PIKKO_MEM_IDLE=<s>`; 0 skips the wait. Only the system gate waits.
- t_memory.sh does not call pikko-mem (it reads meminfo with awk after its own 120 s idle), so it never waits twice; no change needed there. The Task 47 laptop run can call `pikko-mem --gate system=1024` directly and gets the idle wait.
- Not compiled: pikko-session is Linux-only (libc pipe). Diff read by hand.
