# Task 24 report: Keyboard, mouse & touchpad page and remappable shortcuts

Built (no tests, per P36):
- syscore `shortcuts.rs`: `to_display` (labwc key to "Super+Shift+L").
- app-bridge: `InputShortcuts`, `InputSetShortcut`, `InputResetShortcut`, `InputResetAll` calls (namespace Prefs), `ShortcutRow` and `InputShortcutsReply`, key length check, generated TS written by hand (ts-rs output not regenerated).
- settings backend `backend/input.rs`: reads/writes `~/.config/pikko/shortcuts.json` (0600, atomic), lists `live()` ids only, refuses conflicts with "That is already used by {label}.", then composes the labwc folder and runs `labwc --reconfigure`. A corrupt file is ignored with one log line.
- `access.rs`: composing and reconfigure pulled into `compose_and_reload`; pointer and touchpad prefs now trigger it, so they reach the merged `rc.xml`.
- UI: `pages/Input.tsx`, `input.css`, page marked ready, mounted in `index.tsx`. Key capture shows "Press the new keys", Esc cancels, plus a typed-keys field because the compositor may keep Super combos.

Left out: all tests, goldens, rig script (P36). `defaults_match_shipped_rc_xml` not written or checked.

Concerns: `pikko-settings` not compiled (Linux-only deps); syscore, app-bridge and `tsc` pass. Generated TS hand-edited and should be regenerated at the next ts-rs export. If composing or reloading fails, the change is saved and the page says it applies at next sign-in.
