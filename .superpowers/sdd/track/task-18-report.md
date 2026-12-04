# Task 18 report: agentd spending cap and text-size tool

Base: b458b80

## Built
- IPC: Request::SetCloudCap { usd_per_month } (additive, PROTOCOL_VERSION stays 2); StatusInfo.cap_usd_per_month: Option<f64> (omitted when None; StatusInfo no longer derives Eq because of the f64).
- SpendTracker: cap is now runtime-settable (cap(), set_cap()); ModelChooser::spend() accessor.
- Service: SetCloudCap validates 1..=1000 (else Refused "That limit isn't allowed."), applies, and saves atomically to <data>/cap_usd. agentd loads the saved cap at start, overriding PIKKO_MONTHLY_CAP_USD (default 5). Status reports the cap.
- Locked mode: SetCloudCap falls under the existing default-refuse gate; no new rule. The new text tool is not in the locked-safe tool list, so it is refused while locked.
- Tool display.adjust_text_scale (action display.text_scale, under display.* JustDoesIt): steps text-scaling-factor by 0.1 within 1.0 to 2.0 via fixed gsettings argv; replies as briefed (plus "as small as it goes" at the lower edge). Undo remembers and restores the previous value (undo.rs handles display.text_scale before the brightness branch).
- Router: ^(?:please\s+)?make\s+the\s+text\s+(bigger|larger|smaller)$, case-insensitive.

## Files
core/pikko-ipc/src/lib.rs, core/pikko-agent/src/{model,service,router,platform,undo}.rs, tools/display.rs, core/agentd/src/main.rs.
Also: StatusInfo literal and exhaustive-match fixes in existing tests (compat.rs, events.rs, lock.rs, desktop/shell-core tests) so they still compile; no new tests.

## Left out
- All tests, rig runs, clippy and idle-memory gate (P36).
- tier.rs, tools/mod.rs, fake.rs unchanged: display.* already covers the new action, registration is in display::register, and the fake system needs no change for compile.
- undo.rs was edited though not listed in the brief, needed so Undo restores text size instead of reading brightness.

## Concerns
- Mac platform has no gsettings; the tool reports a plain-words failure there.
- The fake system (fake.rs) does not answer gsettings, so the tool will fail in the fake rig until a later task adds it.
- cargo check passes for pikko-ipc, pikko-agent, agentd.

## Fix round 1
- Added a gsettings text-scaling-factor arm (returns "1.0") to FakeSystem in core/agentd/src/fake.rs, so display.adjust_text_scale can read the current size under the fake/rig agentd.
