# Task 45 report: recovery menu and boot entry

Base: 9816150 (no tests per P36; `cargo check -p pikko-recovery` is clean on macOS).

Built: crate `os/recovery` (lib.rs, menu.rs, main.rs), units `data/pikko-recovery.{target,service}`, workspace member, `pikko-system` install.list lines (binary, units, target.wants link). The GRUB entry already exists from Task 28 (`systemd.unit=pikko-recovery.target`).

Menu: pure `menu(&MachineFacts)`; every Choice carries an `asks` text and main.rs requires `y` before acting. 1 snapshots (hidden unless root is btrfs and `pikko-snapup list` has rows; runs `pikko-snapup rollback <id>`, offers restart), 2 `dpkg --configure -a` then `apt-get -f install`, 3 rename `~/.config/pikko` to `pikko.reset-<date>` (never copy/delete; suffix if taken) plus `dconf reset -f /org/pikkoos/` as the user, 4 `pikko-convert --undo` (shown only when the conversion journal exists), 5 `login <user>` only for listed non-root users (uid >= 1000).

Left out: tests, `t_menu.sh`, QEMU runs (P36).

Concerns: "converted" = conversion journal present, so it stays shown after a finished undo unless Task 9 removes it. Console-only; the service uses tty1 with Conflicts on getty@tty1/greetd/gdm, untested on a real boot. dconf reset runs under dbus-run-session, untested.

## Fix round 1

1. install.list: the target.wants `link` source is now absolute (`/usr/lib/systemd/system/pikko-recovery.service`), so the deb ships a valid symlink instead of a build-machine path.
2. pikko-recovery.service: removed `getty@tty1.service` from `After=`; `Before=` and `Conflicts=` stay, so there is no ordering cycle.

No tests run (P36).
