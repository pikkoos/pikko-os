# Task 27 report: Date & time, About, For developers

Base d7cfcb0.

## Built
- app-bridge: `system.rs` (TimeInfoReply, AboutInfoReply, SshState, DevInfoReply); calls TimeInfo, TimeSetAuto, TimeSetZone, AboutInfo, DevInfo, DevSetSsh, DevAskTools (namespace Sys, already allowed for Settings); zone length check in decode; TS types written by hand in ui/src/gen/apps (ts-rs export needs a test run, which P36 forbids).
- Backend (`desktop/apps/settings/src/backend/`): `time.rs` (timedated NTP/Timezone over the system bus, SetNTP/SetTimezone interactive; zone accepted only if listed in zone1970.tab), `about.rs` (about_title, hardware, shell-core `mem::words` unchanged, disk via GIO), `developers.rs` (ssh.service presence/state, Enable/Disable + Start/Stop with interactive polkit; refused if the unit does not exist). `Ai::show_me_how` reads agentd; DevInfo/DevSetSsh go through `handle_ai` (host routing added in app-host settings.rs). DevAskTools calls `ShellPort::canned_ask(SetUpDevTools)`.
- UI: `Time.tsx` (auto switch, 12/24 via ClockFormat pref, searchable zone list of buttons, so arrow keys never trigger a polkit prompt), `About.tsx` (plain text, memory refresh every 5 s), `Developers.tsx` (show-me-how via AiSetPref, SSH row hidden without unit, in-page confirm before turning SSH on, canned ask button), `small.css`; pages.ts flags on; index.tsx mounts them.

## Left out
- All tests, goldens, rig scripts (P36).
- Time-zone "12/24" has no dedicated call: it is the existing ClockFormat pref via PrefsSet.

## Concerns
- Linux-only crates (pikko-settings, app-host) not compiled here (no pkg-config on this Mac); read carefully by hand. `cargo check -p pikko-app-bridge` and `npx tsc --noEmit` pass.
- Preview vs release title label is chosen by the presence of /usr/share/wayland-sessions/pikko-preview.desktop ("preview", else "1.0"); the brief gave no marker.
- SSH off stops/disables ssh.service only; on Ubuntu a socket-activated ssh.socket is not touched.
- `disk` shows free of total for `/` in decimal GB.
