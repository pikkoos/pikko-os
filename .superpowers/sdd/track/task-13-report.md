# Task 13 report: BLOCKED (nothing built)

Base: a98ad52

## Why
The brief modifies two things that do not exist on sp6-track:
- `desktop/shell/src/bin/pikko-safe.rs` (SP1 Task 30). There is no `desktop/shell`; `desktop/` holds only `apps/convert`, `docker`, `rig-probe`.
- The SP5 M1 `pikko-app` host registration (no host crate, no `ConvertCall` permission list, no registration file).

The plan's own dependency table (row 13) says "needs SP5 M1 (`pikko-app` host) and SP1 Task 30". The SP1 history (safe desktop commits) lives on branch `pikko-desktop`, which is not merged into sp6-track and which I may not touch.

## Built
Nothing. Inventing a pikko-safe or host from scratch would diverge from SP1/SP5 and cause merge conflicts.

## Already present and usable once the dependencies land
- `os/convert/src/status.rs` has `ConvertStatus.can_undo` and `os/convert/src/ui_backend.rs` exists (Task 11).
- `os/packaging/pikko-convert/pikko-convert.desktop` needs no change for GNOME.

## Left for when unblocked
- Fourth safe-desktop button "Go back to the Ubuntu desktop", shown only when can_undo is true; runs `pkexec /usr/libexec/pikko/pikko-convert-helper undo` as an argv, never a shell string.
- Host entry `convert` with the permission list `ConvertCall` only, refusing other namespaces.
- Tests per the brief are skipped under P36.

## Needed
Founder/controller: merge or rebase `pikko-desktop` (SP1 Task 30) and SP5 M1 into sp6-track, then re-run Task 13.
