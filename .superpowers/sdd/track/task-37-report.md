# Task 37 report: first-boot import

Base: 40aff64. No tests written or run (ruling P36); `cargo check -p pikko-import` passes on macOS.

## Built (os/import)
- `src/copy.rs`: no-clobber copy (private temp file, then hard link so an existing name is never replaced); clash names `name (from Windows).ext`, then `(from Windows 2)`; same-bytes-already-there is treated as done (resume without duplicates); link-free file walk; safe relative paths.
- `src/wifi.rs`: netsh XML to NetworkManager settings with `connection.permissions = ["user:<name>:"]`; password only if `has_password` and present; key material in an unticked profile, enterprise and old security types are skipped and reported; values never printed; `AddConnection` via zbus on the system bus.
- `src/programs.rs`: `programs.json` from Task 33's `map_programs`, `install_buttons: false` (the page shows Install only once the store exists).
- `src/lib.rs`: `run_import` (journal for resume, status.json, forbidden files skipped and reported, Edge/Chrome JSON bookmarks converted to `~/Documents/From Windows/bookmarks.html`, Firefox backup copied as is, wallpaper to Pictures/From Windows, fonts to ~/.local/share/fonts/From Windows, cards for bookmarks and printers), run lock on a state-folder file only (no lock on home), and `ImportCall { Find, Run{token}, Status }` with `handle_call` (scans mounted drives under /media, /run/media, /mnt for `PikkoBundle` and `Users/*/PikkoBundle`; the page only ever holds a token, never a path).
- `src/main.rs`: `pikko-import run --bundle <dir> [--json-progress]` and `pikko-import call` (JSON call on stdin).
- Workspace member added in os/Cargo.toml; Cargo.lock updated (zbus 5).

## Left out
- Tests, `t_import.sh` and Docker steps (P36).
- Packaging of the binary into a .deb: no existing packaging list references the sibling crates; to be wired with the image task.
- Automatic Firefox profile editing (the brief's own call); printer drivers.

## Concerns
- Firefox `.jsonlz4` backup is copied untouched; Firefox restores it from Bookmarks > Manage > Backup > Restore, the card text names the Import path from the brief.
- Home folder names are the English defaults, not read from user-dirs.dirs.
- Wi-Fi without a stored password is added with no key; NetworkManager asks on first connect.
- Unverified on Linux: the zbus AddConnection call and /dev/urandom UUID.
