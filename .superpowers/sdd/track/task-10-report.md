# Task 10 report: Settings bridge table and typed prefs backend
Base 949acd3. No tests, rig or Docker (ruling P36). Checks run: `cargo check -p pikko-app-bridge -p pikko-syscore` and `npx tsc --noEmit` in desktop/ui, clean. `pikko-settings` and `pikko-app-host` link GIO/GTK and cannot build on this Mac, so they were checked by reading and rustfmt only.

## Built
- app-bridge (`call.rs`, `decode.rs`, `lib.rs`): calls `PrefsGet { pref }` and `PrefsSet { pref, value }` (namespace Prefs), wire `PrefValue` (`Bool`, `Int`, `Milli`, `Str`), event enum `SettingsEvent::Pref { key, value }`. `decode` refuses a `PrefsSet` whose value is the wrong kind or out of range for the key (`check_prefs`, uses `pikko_syscore::prefs::validate`). Depends on `pikko-syscore` now. Hand-written TS in `ui/src/gen/apps/` (`PrefKey.ts`, `PrefValue.ts`, `SettingsEvent.ts`, `AppCall.ts` edited).
- syscore `prefs.rs`: `PrefKey` derives serde (snake_case) and TS; `PrefError` gains `NotInstalled` and `NotWritable` (plain-words Display).
- settings crate: `backend/{mod.rs,prefs.rs}`: `PrefStore` trait, `GSettingsStore` (skips keys whose schema or key is not installed, reads `None`, refuses writes with "That setting isn't available on this system yet."; variant type follows the schema; checks writable), `MemStore`, `Prefs` (validate before write; same-value write is a no-op; own write remembered 200 ms and exactly that `Pref` event dropped; `ReduceMotion` writes reduced-motion and enable-animations = !value, undoing the first if the second fails; events emitted through the host's tagged emit with the GSettings key name as tag). `Ports` gains `prefs`; `SettingsBackend` answers the two calls and has `set_sink`.
- app-host `apps/settings.rs`: gives the backend a sink over `WindowHandle::emit_tagged` on each call; removed the dead-code allow on `emit_tagged`.
- UI: `ui/src/lib/prefs.ts` `usePref(key)` returning `{ value, error, set }`, optimistic write with rollback, live `pref` events, milli hidden.

## Left out / differences
- All tests and rig scripts (`decode.rs` additions, `prefs.rs`, `t_prefs.sh`): P36.
- The brief names the call field `key`, but the bridge's own `no_call_takes_a_path_or_command` test bans secret-sounding field names including `key` (P8 hit the same), so the call fields are `pref`. The event keeps `key` as briefed.
- Calls carry integers only (P9), so doubles (text scale, speeds, magnifier) travel as `Milli` thousandths; precision is 0.001, enough for every Double key.
- `desktop/app-bridge/src/event.rs` does not exist; the event enum sits beside `NotesEvent` in `call.rs`.

## Concerns
- Nothing compiled for Linux: gio signatures (`settings_schema()`, `connect_changed`, `Settings::sync`) are the likeliest first-build fixes.
- Schemas installed after the app starts are not watched until restart.
- `decode.rs` tests (call count 22 in `no_call_takes_a_path_or_command`) are now stale (24 calls); bindings should be regenerated at the next test run.
