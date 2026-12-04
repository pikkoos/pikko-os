# Task 8A report: canned asks through Shell1

Base: da88a99 (merge of desktop core). First commit: b12fdc6.

Built (b12fdc6): `Event::DockCannedAsk { kind: CannedAsk }` in bridge (CannedAsk re-exported, ts-rs type used by Event.ts); `Shell1.CannedAsk(kind: s)` in the shellctl XML and `dbus_shell.rs` (unknown kind -> InvalidArgs, no dock page -> Failed, nothing queued); `Host::canned_ask` emits only to the dock page; `canned_asks` in test state (test-hooks only); dock handler and fixed-text table `desktop/ui/src/surfaces/dock/canned.ts` (Record keyed by the generated type), sending exactly one `agent_ask` via the typed-ask path; `CannedAsk::ALL`.

Review this round: discarded an uncommitted debug-only edit to `t_canned.sh` (diagnostics, not needed). `cargo check` (bridge, shell-core, syscore) and `npx tsc --noEmit` pass.

Left out (P36, no tests run): running Playwright/rig/cargo tests; the test files written earlier stay as committed. The `desktop/shell` crate (GTK, Linux-only) was not compiled here.

Concerns: the dock handler sends the text directly; it does not visibly place it in the ask bar first (`ask` clears the bar). Same path as a typed ask otherwise.
