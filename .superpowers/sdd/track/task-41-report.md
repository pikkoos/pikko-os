# Task 41 report: boot confirmation and automatic fallback

Base: b1b70e8. No tests written or run (P36); `cargo check -p pikko-snapup` passes.

## Built
- os/snapup/data/pikko-boot-ok.service: After/Requires greetd.service, waits 20 s, re-checks greetd is active, runs `pikko-snapup confirm`.
- os/snapup/data/grub-try-once.cfg: the try-twice-then-fall-back fragment (same logic as os/install/src/boot/grub.rs, Spike C), documented.
- Hang cover: pikko-watchdog.conf (RuntimeWatchdogSec=60s), pikko-boot-guard.{service,timer} plus new `pikko-snapup guard` verb (reboots only when this start is a pending, unconfirmed root, 5 min after boot).
- backend::confirm now records `FellBack` in status.json when GRUB set `fell_back` (it used to wipe it on the very confirm that follows a fallback, so the message was lost); backend::pending_unconfirmed added.
- Files: os/snapup/data/*, os/snapup/src/backend.rs, os/snapup/src/bin/pikko-snapup.rs.

## Left out
- t_fallback.sh and all five QEMU tests (P36).
- Installing the units/watchdog drop-in into the image (no image-install list found for os/snapup/data; Task 40/image tasks own it) and enabling the timer/service.

## Concerns
- A hang before systemd starts is not covered by the systemd watchdog or the guard timer; only the kernel's panic=5 helps there.
- os/snapup entries.rs writes versioned-kernel entries while grub.rs uses unversioned vmlinuz under /roots/<name>; pre-existing mismatch, untouched.
