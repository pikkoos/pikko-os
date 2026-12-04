# Task 22 report: AI & privacy page

Base: 9c8812c

## Built
- app-bridge: `src/ai.rs` (replies and small types, ts-rs), ten `Ai*` calls in namespace `Ai` (AiOverview, AiSetTier, AiSetDeviceOnly, AiSetKey, AiSetPref, AiAddCloudFolder, AiRemoveCloudFolder, AiNeverShowList, AiNeverShowSet, AiPrivacyDashboard), `SettingsEvent::Ai(AiEvent)`, size limits in `decode.rs`. No call carries a key, path or float: the tier call takes only the three choices, the spending limit is whole dollars, a folder is named by its place in the list.
- pikko-settings: `backend/ai.rs` behind an `AgentPort` trait (agentd; a fake in unit tests). Overview in one reply (Status, GetPrefs, Spend, Tiers); tier moves pass agentd's refusal words through; key goes straight to agentd, empty key refused with "That key is empty.", reply is only `{ saved }`; prefs; cloud folders (host-picked, canonicalised, must be a folder); never-show list in `~/.config/pikko/never-show.toml` (only installed apps or ones already in the file, defaults never written or removed, other keys kept, 0600 atomic write, a broken file is not overwritten); privacy dashboard from `Spend.recent` and running `Stream/Input/Video` / `Stream/Input/Audio` nodes of `pw-dump` with cleaned names.
- app-host `apps/settings.rs`: host's own key window (`secret_dialog::ask`, one at a time; cancel stores nothing), native folder chooser (`pick_folder`), agentd client on the app's own runtime, and a follower that sends exactly one `ai` event per agentd `DeviceOnly` or `Changed` while the page is open (stopped in `flush`).
- UI: `pages/Ai.tsx`, `ai.css`, `pages.ts` (ready), `index.tsx`, hand-written ts-rs files in `gen/apps/` (AppCall, SettingsEvent and the new types). Sections: where the AI runs (device only, "On-device model: arrives in an update" until `local_model`, key row "A key is saved"/"No key yet", spend line "$X of $Y this month", cap, model), how it talks, window sort switch with its note, tiers (three choices, no always-allow; `user_only` under "Only you", read-only), cloud folders, privacy (screen access `PrefsSet ScreenAccess`, camera and mic in use, recent cloud use), never-show apps.

## Left out
- All tests, RED/GREEN, goldens, rig script `t_ai.sh` (ruling P36).
- Nothing the brief asked for in the implementation is left out.

## Concerns
- Not compiled: pikko-settings and app-host need GIO/GTK (no pkg-config on this Mac). app-bridge compiles (`cargo check`), `npx tsc --noEmit` and biome pass. Read carefully only.
- The ts-rs files under `ui/src/gen/apps/` were written by hand in ts-rs's format (cargo test regenerates them); a diff after the next `cargo test` would be formatting only.
- Default never-show names/ids are a copy of `NeverShow::default` (pikko-agent), for display only, to avoid pulling pikko-agent (reqwest) into Settings. The helper merges its own defaults whatever the file holds, so drift cannot weaken protection.
- Added names of chosen apps to `app_names` too (so opening by name is refused); removing an app from the list removes only the name that was added for it.
- `SpendView.recent` is whatever agentd keeps (up to 50 shown).
- The window-sort switch is kept even when `local_model` is missing, as the brief says; `SettingsEvent` has no event for `CloudUse`.
