# Task 48 report: pikko-system and pikko-live package contents

Base: e035a88. No tests written or run (ruling P36); `bash -n` / `sh -n` on the scripts and a
file-exists pass over every non-built install.list source were the only checks.

## Built
- `pikko-system` install.list: added pikko-snapup, `/usr/libexec/pikko-snapup-tonight` (the path
  the polkit action and `pikko-snapup` already use), polkit `org.pikkoos.snapup`, `/etc/pikko/snapup.toml`
  (new `packaging/pikko-system/snapup.toml`, the program's own defaults), the snapup and restart
  service/timer pairs, boot-ok, boot-guard, clean-shutdown, boot-note units, the `*.wants/` links, the
  reference `grub-try-once.cfg` (`/usr/share/pikko-system/`) and pikko-import. No maintainer scripts.
- Image-only units (boot-ok, boot-guard service and timer, clean-shutdown, boot-note) gained
  `ConditionPathExists=/var/lib/pikko/snapup/enabled`.
- `pikko-live`: Depends list per the brief (+ squashfs-tools, needed by pikko-install per the 30A
  report), the launcher `/usr/libexec/pikko/pikko-installer`, new polkit action `org.pikkoos.install`,
  the assembled Calamares config (branding, QML, modules, copy) under `/usr/share/pikko-live/calamares/config`,
  `run-calamares` and `prep.py` where the launcher looks for them.
- `build-debs.sh`: new `tree` mode in install.list (copies a directory), runs `calamares/assemble.sh`
  and substitutes the assembled tree; the Depends line no longer breaks when `@SHLIBS@` is empty.
- `pikko-installer`: copies Calamares's own `qml/` into the run config at run time (the build has no Calamares).

## Left out
- `t_pkg_contents.sh` and its RED/GREEN runs (P36).
- The GRUB "fragment" for Tasks 41/45 is the installer's own text in `os/install/src/boot/grub.rs`; only
  the reference copy of `grub-try-once.cfg` is shipped. No separate recovery GRUB file exists.
- `pikko-watchdog.conf` went to `pikko-os-image`, not `pikko-system`: a hardware watchdog setting must not
  reach converted machines.
- `pikko-usb` (Windows tool) and `pikko-convert*` (cargo-deb package) are in no list here, as before.

## Concerns
1. Polkit `org.pikkoos.install` matches `/bin/sh` + argv1 because the launcher is a script; unverified
   (not run). If pkexec resolves the interpreter differently, the dock button asks for a password the live
   user does not have. `allow_active=yes` is for the live session only (pikko-live is image-only).
2. The reference GRUB copy and the installer's text can drift; nothing compares them now.
3. `t_packages.sh` still flags `pikko-usb` as built but unpackaged (pre-existing).
