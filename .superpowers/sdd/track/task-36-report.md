# Task 36 report: Windows assistant app

Base: 7c45d2b (branch sp6-track). No tests written or run (ruling P36). `cargo check -p pikko-win-app` passes natively on macOS with no warnings; the Windows-only code (cfg(windows): manifest embed, MessageBoxW, creation flags, file attributes) could not be cross-checked here (ring needs MSVC headers), so the Windows CI job is its first compile.

## Built
- `windows/app`: wry 0.58.2 + tao 0.38.0 window, `pikko` scheme serving the embedded UI with `default-src 'self'; connect-src 'none'` and `no-store`, navigation limited to our origin, new windows denied, devtools off, IPC accepted only from our origin. Calls run on a worker thread under one session lock (one disk action at a time); progress events stream to the page.
- `bridge.rs`: `WinCall` with `deny_unknown_fields`, no path/command field; tokens (drives, sticks) issued by the host. Backup, mode and make-room rules go through Task 34's `Backup`, `Confirmation`, `ShrinkConfirmation`, `run_shrink`; the stick write refuses unless the image was verified and refuses a stick that holds the bundle's drive.
- `probe.rs`: `WinProbe` and `Shrinker` over fixed PowerShell scripts (only a whole number of MB is ever inserted); fails closed (BitLocker "on", no spare room).
- `bundle.rs`: discovery and bundle writing (folders inside the user profile only, bookmarks, wallpaper, fonts, Wi-Fi via fixed `netsh` argv, printers, programs); copies only, skips links, OneDrive online-only files and forbidden names; manifest written last after `verify_bundle`; Wi-Fi password only with its own tick; refuses an existing finished bundle.
- `net.rs`: Rust-side download via ureq (https only, User-Agent `pikko-usb/<version>`), then `pikko_usbtool::verify` and `write` (typed name, system/non-removable refusal, read-back).
- `build.rs` + `assistant.manifest`: `requireAdministrator`. WebView2 missing: plain message box naming "Microsoft Edge WebView2 Runtime", no download.
- `windows/ui`: plain HTML/CSS/JS, five steps (check, back up, bring, make room only for Beside, USB), textContent only, native controls for keyboard use; `tokens.css`, `base.css`, `hc.css` are snapshots from the pikko-desktop branch.
- `.github/workflows/windows.yml`: windows-latest, `cargo test`, release build, upload unsigned exe; signing is an `if: false` step named FOUNDER-TODO-WINDOWS-SIGNING. Nothing was run on GitHub.

## Left out (and why)
- All tests, goldens, Playwright, CI run (P36).
- "imports desktop/ui/src/lib": that code is not on this branch (it lives on pikko-desktop) and needs the React build; the UI is dependency-free with copied tokens instead. Swap in later when SP1's library is merged.
- CSP is `default-src 'self'` not `default-src pikko:`: on Windows WebView2 serves the scheme as `http://pikko.localhost`, where `pikko:` would match nothing (the shell's own test harness uses 'self' too).

## Deviations to note
- Added calls beyond the plan's list because the listed ones have no way to carry the person's choices: `AckBackup`, `SkipBackup{typed}`, `SetMode`, `SetPicks`, `ListDrives`. Still no path or command field.
- `ShrinkWindows.mb` is the amount of free room wanted (the plan re-derives the size from Windows' own numbers), `ShrinkPlan` returns the slider range.
- Firefox bookmarks come from its own bookmark backups, not `places.sqlite` (that holds history).
- Choosing Replace after saving a bundle sends the person back to "What to bring" so the bundle is saved off the system disk (Replace erases C:).

## Concerns
- PowerShell queries (BitLocker via WMI, RST detection by controller name, `LargestFreeExtent`) are untested on real Windows; they fail closed, but need Task 38's real run.
- If the person runs it with a different admin account than the one whose files they want, discovery reads the admin's profile.
- Folder discovery measures sizes by walking, which can be slow on huge folders; no long-path (`\\?\`) handling.
- `windows/Cargo.lock` grew (wry, ureq, windows crates). The release key file `os/keys/pikko-image.pub` is still the founder's chore; without it the stick step fails closed.
