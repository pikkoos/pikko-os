# Task 24 report: app menus over org.pikkoos.AppMenu

Base: 5698932. No tests written or run (ruling P36). Checked: `cargo check` for pikko-appmenu (also with `test-hooks`), pikko-apps-core and pikko-bridge on macOS; `npm run typecheck` and eslint in desktop/ui. pikko-shell, pikko-app-host and pikko-terminal are Linux-only and were read through, not compiled.

## Built
- `desktop/appmenu` (crate `pikko-appmenu`, zbus): `server::AppMenuServer<C: CallerCheck>` (Publish/Withdraw, fixed five app ids, caller check, one menu per app, drop on Withdraw or when the sender leaves the bus, `activate` only to the stored sender and only for an enabled non-separator item the menu has), `ExeCheck` (`production()`, `for_rig()` under feature `test-hooks`, resolved `/proc/<pid>/exe` compared with each allowed path after canonicalising), `client::AppMenuClient` (`connect`, `publish`, `on_activate`, withdraw on drop, republish when the shell takes its name again).
- `apps-core/src/appmenu.rs`: `MenuGroup`, `MenuItem`, `validate` (8 groups, 40 items, ids 64 chars of `[a-z0-9_.-]` and unique, labels 60 chars with no control or bidi characters, 32 KB), `parse`, `builtin(app_id)`; the five models in `apps/data/menus/*.json` are built into the binary with `include_str!`.
- Bridge: `Call::ShellAppMenuActivate { item }` (Shell namespace), `Event::AppMenu { app_id, groups }`, bridge `MenuGroup`/`MenuItem` types, generated TS files edited by hand to match what ts-rs writes.
- Shell: `start_app_menus` serves the bus name; `MenuBarState` tracks the front app id and the published menus; `app_menu` event sent on change and when a menu bar is ready; `shell_app_menu_activate` is refused from any surface but the menu bar and goes only to the front app's publisher.
- Menu bar UI: group names next to the app name, `AppMenuList` (text nodes only, separators, shortcuts, disabled items, Up/Down/Home/End, Left/Right between menus, Enter/Space, Esc/Tab). Right arrow from the Pikko mark enters the groups. Esc while the host holds the keyboard gives it back to the app.
- Apps: pikko-app and pikko-terminal publish at startup. pikko-app handles New window and Close itself and sends every other id to the page as `{"event":"menu","data":{"item":...}}`; pages handle it through `onAppMenu` (Calculator, Notes, Files, Viewer text and PDF). Terminal runs each item through a new `Window::menu_item` (same actions as its keys).

## Left out (and why)
- All tests, goldens, rig script, Playwright spec (P36).
- SP1's `t_menubar.sh` / `menubar.spec.ts` reruns (P36).
- No `desktop/appmenu/tests/*` and no `apps-core/tests/appmenu.rs`.

## Departures and concerns
- `ExeCheck` has a private `bus` field beside `allowed` (it opens its own session connection to ask the bus for the caller's pid), so build it with `ExeCheck::new(vec)`, not a struct literal. `allow` runs on a plain thread, never on a bus task.
- The `Activate` method on the app is heard only from the current owner of `org.pikkoos.AppMenu1` and only for an item in the app's own published menu (any process on the session bus could otherwise call it, including Notes "Summarise", which can use the cloud). Not in the brief; added for safety.
- Bridge `MenuGroup`/`MenuItem` duplicate the apps-core model (the shell converts through serde) so the bridge does not depend on apps-core.
- Terminal "Zoom" is one item in the brief; it maps to zoom in (Ctrl++). Calculator/Viewer/Files shortcuts shown are the real keys; items with no key show none.
- Files "Preview" had no toggle; a `showPreview` state and `.no-preview` layout were added so the item does something.
- Notes Paste/Cut/Copy/Undo use `document.execCommand` on the editor; WebKit may refuse paste without a user gesture. A host-side `execute_editing_command` would be the fix if the founder run shows that.
- Checked/ticked state is static (all `checked: null`); view toggles do not tick yet.
- The shell and apps are uncompiled on this Mac (Linux only); the first Docker/Linux build may show small compile errors.
