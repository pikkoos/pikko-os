# Task 12 report: Wi-Fi & network page (Settings)

Base: 6160323. No tests written or run (P36). Checks: `cargo check -p pikko-app-bridge`, `npx tsc --noEmit`, `npx eslint src/apps/settings src/lib/prefs.ts` and `node build.mjs` in desktop/ui, all clean. `pikko-settings` and `pikko-app-host` link GIO/GTK and cannot build on this Mac. The pure and zbus parts of the settings backend (`net.rs`, the `ZbusNm` half of `net_sys.rs`) were compile-checked in a scratch crate outside the repo; the gio parts (`ZbusNm::watch`, `GProxy`) and the host edit were read only.

NOTE: `task-12-report.md` already exists on this branch and is the report for an earlier, different Task 12 (Files UI). It was not overwritten; this report is `task-12-wifi-report.md`.

## Built
- app-bridge: `net.rs` (HiddenSecurity, ProxyMode, WifiNetView, WifiListReply, LinkView); calls `NetWifiList`, `NetWifiSetEnabled`, `NetWifiConnect`, `NetWifiForget`, `NetWifiHidden`, `NetWiredList`, `NetHotspotSet`, `NetVpnList`, `NetVpnSet`, `NetProxySet`, `NetMeteredSet` (namespace Net) plus `NetProxyGet`; `SettingsEvent` gains `Wifi`, `Wired`, `Vpn`, `Proxy`. TS in `ui/src/gen/apps/` written by hand in ts-rs style (AppCall, SettingsEvent edited; five new files).
- settings backend `backend/net.rs`: `NmPort` (async), `ProxyStore`, `Net`. Tokens from app-bridge's `TokenTable`, re-issued per list, only the latest list's are valid. Wi-Fi list uses shell-core's `networks()` (dedupe, cleaned 32-char names, sorted). Forget deletes the saved connection; metered writes yes = 1 / no = 2 (guess = 0 constant); hotspot refuses under 8 characters with "Choose a password of 8 characters or more."; proxy host/port checks (port 1..=65535, a pair is both empty or both set, at least one pair) and `pac_config` (http:// or https://, at most 300 chars, no whitespace or control characters, stored only).
- `backend/net_sys.rs`: `ZbusNm` (zbus, system bus: devices, access points, saved connections, activate, add-and-activate, hidden network with no password in the call, Delete, Update for metered, hotspot as a shared ap-mode connection, VPN on/off) with change watching through GIO signal subscription (AccessPointAdded/Removed give exactly one `wifi` event); `GProxy` over `org.gnome.system.proxy` with watch.
- Host: `app-host/src/apps/settings.rs` intercepts `NetHotspotSet { on: true }`, checks the name, asks for the password in `secret_dialog::ask`, and passes it to the backend; cancel changes nothing. The page never gets a password field.
- UI: `pages.ts` (all 20 pages, only `wifi` ready), `pages/Wifi.tsx` + `wifi.css` (Wi-Fi switch, list as buttons so Enter joins, saved/Forget/Metered, hidden network form, wired, hotspot, VPN, proxy), `index.tsx` renders it. "No Wi-Fi found on this computer." and "Wi-Fi is off." states; names only as text nodes. `lib/prefs.ts` type guard narrowed for the new event variants.

## Left out
- All tests, goldens, axe, rig script `t_net.sh`, mock-bridge answers (P36).
- Whitelisting `pac_config` in `no_call_takes_a_path_or_command`: not needed, the name does not trip the forbidden list; only a comment was added. The test's call count (22) is already stale and was not touched.
- The Settings frame (sidebar, Ask Settings, components) is Task 11 and not on this branch; `index.tsx` shows the page directly and `pages.ts` follows the plan's spec so Task 11 can keep it.

## Concerns
- `NetProxyGet` is an extra call (the page must read the proxy); the brief lists only Set.
- Metered uses GetSettings then Update with the settings minus secrets; NetworkManager is expected to keep stored secrets, to be confirmed on a real box.
- Hidden network supports open and WPA-PSK only (no WPA3-SAE or enterprise).
- Hotspot turning on deletes any earlier "Pikko hotspot" profile first; turning off deletes the profile so the password is not left behind. The password lives briefly in NM's connection dict.
- Settings gets `async-trait` as a dependency (Cargo.lock edge added).
- Wi-Fi events go to the window that made the latest call.
