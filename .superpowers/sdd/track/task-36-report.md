# Task 36 report: Storage & Bin and Security pages

Base: a9312dd. No tests written or run (ruling P36). `cargo check -p pikko-app-bridge` and `npx tsc --noEmit` pass; `pikko-settings` cannot build on this Mac (glib needs pkg-config), so its new Rust was read carefully but not compiled.

## Built
- `app-bridge`: new `storage.rs` reply types (StorageInfoReply, StorageDriveView, OldDesktopView, BinInfoReply, BinEmptyDone, SecurityInfoReply, SecurityRow); calls `StorageInfo`, `StorageFreeUp`, `StorageBinInfo`, `StorageBinEmptyRequest`, `StorageBinEmptyConfirm` (namespace Storage) and `SecurityInfo` (namespace Sys). Generated TS files hand-written to match (ts-rs would regenerate them).
- `apps/settings/src/backend/storage.rs`: `FsStat` (rustix statvfs; test-hooks `PIKKO_FREE_BYTES`/`PIKKO_TOTAL_BYTES`), `DrivePort` (gio volume monitor, read only), `BinStore` (gio `trash:///`), plain words "You are using 112 of 256 GB.", low-disk flag with `DISK_COPY`, `StorageFreeUp` through `ShellPort::canned_ask(FreeUpSpace)`, Empty Bin with SP1's exact copy (request remembers the counted items, confirm deletes only those and only after a request), old-desktop row (converted profile, journal `started_unix` + 30 days, trusted clock, not undone/removed; test-hooks `PIKKO_CONVERSION_JOURNAL`).
- `apps/settings/src/backend/security.rs`: read-only Firewall / Disk encryption / Secure Boot using `syscore::facts`; LVM-on-LUKS handled by mapping `dm-N` slaves to mapper names. Unknown says "unknown" (firewall) or "can't tell"; no EFI says "not supported". Test-hooks `PIKKO_SYSFS_ROOT` fixture layout documented in the file.
- `lib.rs`, `backend/mod.rs`, `Cargo.toml` (rustix `fs`, Cargo.lock updated): wired.
- UI: `Storage.tsx`, `Security.tsx`, small.css bar styles, `index.tsx`, `pages.ts` (both pages ready).

## Left out
- All tests, goldens, Playwright, `t_storage.sh` (P36).
- The old-desktop removal button: the action is SP6's (`ConversionPort`); the row shows without a button (`can_remove: false`).
- "then SP1's `BinEmptyConfirm`": Settings may not call the Files namespace and cannot depend on app-host, so Settings has its own `StorageBinEmptyConfirm` doing the same thing over the same gio Bin with the same copy (duplicated, small).

## Concerns
- The `conversion.json` field names (`profile`, `state`, `started_unix`) come from the SP6 plan's Journal struct; if SP6 serialises them differently the row stays hidden (safe failure).
- Free up space is always offered, with the "nearly full" sentence added when under 10% is free.
- Fixture layout for Security under `PIKKO_SYSFS_ROOT` (`mountinfo`, `ufw.conf`, `firmware/efi`, `block/dm-*`) is mine; the rig script must match.
- Settings crate unverified by the compiler on this machine.
