# Task 11: Files drives, USB and network folders (report)

Base c510530. No tests written or run (ruling P36). `cargo check -p pikko-app-bridge` and `npx tsc --noEmit` in desktop/ui pass. pikko-app-host is Linux/GTK only and was NOT compiled; it has been read, not built.

## Built
- app-bridge: `FilesDrives`, `FilesMount { token }`, `FilesEject { token }`, `FilesConnect { address }` (namespace Files, size limits in decode.rs), reply type `DriveView { label, token, mounted, removable, network }`, TS bindings by hand (`AppCall.ts`, `DriveView.ts`). The `address` exception is whitelisted in the existing `no_call_takes_a_path_or_command` test (edited, not a new test).
- `files/drives.rs`: `DriveSource` (+ `Drive`), `GioDrives` (gio::VolumeMonitor; refreshes on mount-added/removed and volume-added/removed), `MediaDirs` and `media_roots` (only `/media/$USER` and `/run/media/$USER`, links resolved and re-checked), `Hub` (roots for every window through `AppShared.drives`, token drop on every window's table, clipboard/drag cleared, `Busy` guard, eject refused with "Something is still being copied.").
- `files/network.rs`: `parse_address` (smb/sftp/davs only, host required, password in address refused with the exact words, 300 characters, no query/fragment/control characters), `make_mount_operation(prompt)` connecting the real `ask-password` signal, `connect` (60 s limit, plain "I couldn't reach that."), `disconnect`.
- `files/passwd.rs`: `Secret` (no Debug/Display/Clone/Serialize, zeroed on drop), `SecretPrompt`, `NativePrompt` (modal GTK4 window, `PasswordEntry`, optional Remember through gvfs's keyring, Esc cancels).
- Unplug: `ops::transfer` holds the Busy guard and, when a copy fails and its source or destination is on a drive that went away, answers "The drive was removed. Nothing was half-copied." (`copy_any` already removes the `.pikko-part` before returning).
- Remote tokens are `TokenTarget::Uri`; `resolve` maps them to the gvfs FUSE path, and a connected share becomes a root (so the rest of Files works on it unchanged).
- window.rs builds each call's `Roots` from home plus `shared.drives`; `WindowHandle::parent()` for the prompt; package depends now include `gvfs-fuse` (needed for the FUSE path of a share).

## Left out
- Every test and the rig script (P36), including the `trybuild` dev-dependency and the compile-fail test; `Secret` simply has no such impls.
- `PIKKO_TEST_FAKE_MOUNT` test hook (only the rig test used it).
- `parse_address` returns a small own `Url` struct, not the `url` crate (not in Cargo.lock; no new dependency).
- `DriveSource::mount`/`eject` are async (GIO has no blocking mount; blocking would freeze the window). Fakes stay easy.
- The decode test's `22` call count was not touched; check it when tests run again.

## Concerns
- Host crate uncompiled: expect a few type errors on first Linux build (gio signatures: `Volume::get_mount`, `connect_ask_password`, `MountOperation::NONE`).
- The very first call of a process runs with roots made before the drive list existed; the page's first call is `FilesPlaces`, so it does not matter in practice, later calls see drives.
- `ask` runs a nested main loop while the window is open; other calls can run meanwhile.
- GTK's `PasswordEntry` keeps its own copy of the text until cleared; it is cleared on read but not zeroed.
- A share's crumb label is the FUSE folder name (`smb-share:server=...`); the sidebar uses the nice label.
- Network drops are not noticed until a call fails; only drives pulled out are.
