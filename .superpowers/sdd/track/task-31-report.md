# Task 31 report: Apps grid

Base: fce9617.

Built: the Apps grid panel (page `pikko://shell/appsgrid/`, view freed 50 ms after it closes), opened by the dock's All apps button (now `shell_open apps_grid`) and the command bar's new "Apps" command.

Files:
- bridge: `Surface::AppsGrid` (may use Surface, Apps, Agent), calls `AppsGridList`, `AppsPin { desktop_id, on }`, `AppsRemove { id }` (Apps namespace), `ShellTarget::AppsGrid`, `Event::AppsGrid { builtin, made, web, can_make, store }`, `AppGridItem`, `AppKind`; ts types in `ui/src/gen/` edited by hand.
- shell-core `launcher.rs`: `Command::Apps` ("Apps").
- shell: `services/appsource.rs` (`AppSource` trait, `Installed`, `X-Pikko-Builtin=true` filter, names cleaned, remove hook), `surfaces/appsgrid.rs`, `surfaces/panel.rs`, `surfaces/dock.rs` (`unpin`), `host/appsgrid.rs`, `host/mod.rs` wiring, `web-host/src/scheme.rs`, `ui/build.mjs` title.
- ui: `src/surfaces/appsgrid/{index.tsx,appsgrid.css}`, dock All apps button. `tests/dock.spec.ts` line changed to the new target only (no new tests).

Left out (ruling P36): Playwright `appsgrid.spec.ts`, goldens, axe, rig `t_appsgrid.sh`, all runs. `npx tsc --noEmit` and `cargo check` (bridge, shell-core) pass; `node build.mjs` run. pikko-shell and web-host are Linux-only and were not compiled; the host code was read twice.

Deviations and notes:
- SP1's `pikko://shell/appicon/<desktop_id>.png` route does not exist on this branch; tiles use the dock's letter-on-colour icon instead.
- `can_make` is always false for now; the make box answers "Making apps isn't ready yet. It's coming in a later update." on the page and has no call at all, so nothing is sent.
- `AppsRemove` only accepts ids from the made/web sections (empty now) and then answers the not-ready words; built-in ids are refused. Remove asks first on the page.
- Pin and unpin accept only ids the grid lists; they write `pinned-apps`, and the dock and a showing grid follow the setting.
- Get more apps launches `org.pikkoos.AppStore.desktop` through `AppsLaunch`; shown only when that entry is launchable.

Concerns:
- Shell crate not compiled: expect a small fix if the Linux build finds a type slip (likeliest: `GString` handling in `Installed::builtin`).
- No `.desktop` entries carry `X-Pikko-Builtin=true` until packages add it (Settings, SP5 apps); until then "Built in" is empty and the page says no apps are installed.
