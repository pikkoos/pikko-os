# Task 19 Part A report: live medium rules and the untouched-disk guarantee

Base 145c6f2. Head: see the commit pushed to sp6-track (`git log -1`). Part B not done (needs SP1/SP3).
Everything ran locally (Docker rig `-sp6`, QEMU TCG), through the heavy slot. No GitHub, no real disk.

## Built
- `os/live/udev/90-pikko-live-no-automount.rules` (-> /usr/lib/udev/rules.d). Gated on `boot=casper` (IMPORT{cmdline}), so the same image installed to disk never hides its own disks. Non-USB, non-loop/zram/sr block devices get UDISKS_IGNORE=1, UDISKS_AUTO=0, UDISKS_SYSTEM=1; swap partitions get SYSTEMD_READY=0. USB disks stay visible.
- `os/live/initramfs/pikko-live-no-swap` (initramfs-tools hook, -> /usr/share/initramfs-tools/hooks, PREREQ casper). Only when the initramfs has casper's scripts: removes casper-bottom/13swap (casper's only swap path) and appends the conf to casper.conf. Verified in mkinitramfs: scripts are copied first, hooks run, ORDER is written last. This replaces the preview's dpkg-divert in build-iso.sh (a package cannot carry a diversion without maintainer scripts, which pikko-live must not have).
- `os/live/pikko-live-no-swap.conf` (-> /usr/share/pikko-live): `export LIVEMEDIA_TIMEOUT=3600` (casper reads it only from casper.conf; its wait stops at 60, so it never scans other disks).
- All three added to `os/packaging/pikko-live/install.list`. `os/live/README` records the rules and casper options (the brief's "Task 3's notes"). Kernel-line guards (live-media=by-label/PIKKO_OS, systemd.swap=0, noresume) were already in build-iso.sh and are checked by t_size.sh.
- Tests: `os/docker/image-tests/t_live_medium.sh` (static, added to run.sh's default list: install.list, rule gate and `udevadm verify` when available, hook on installed vs casper initramfs, ISO initrd has no swapon and LIVEMEDIA_TIMEOUT>=60, rootfs has the files) and `t_live_untouched.sh` (`--both`, QEMU). The Task 17 preview checks (t_preview.sh, t_untouched.sh) are carried over into these; the preview files stay (temporary) with a README note.
- `t_live_untouched.sh`: stub (floor) ISO as read-only USB stick, UEFI; Task 1's Windows-like GPT disk on virtio-scsi (/dev/sda) plus an nvme disk with dirty ext4 and a swap partition. A test-only unit (SMBIOS credentials, nothing in the image) waits for PIKKO LIVE READY, runs `pikko-hwcheck --json`, reports /proc/mounts, `swapon --show`, udev UDISKS_IGNORE of each partition, kernel lines; guest powers off cleanly; sha256 of both images before/after. Negative control in the same script: second boot with `PIKKO_TEST_MOUNT_DISK=1` mounts the NTFS partition rw (ntfs3), touches a file and swapons the swap partition; the script fails unless all three of disk-bytes-changed, disk-mounted, swap-on-a-disk are detected.

## RED (task-19-red.txt, task-19-red-untouched.txt)
install.list without the three lines, real floor build: `IMAGE TESTS RED`: live_files_are_in_install_list, initrd_runs_no_swapon ("13swap"), initrd_never_scans_other_disks (LIVEMEDIA_TIMEOUT=''), rootfs_has_the_live_files all FAIL. Boot test on that ISO: udev did not mark sda2, nvme0n1p1, nvme0n1p2 UDISKS_IGNORE (FAIL positive). (The same run also showed two test bugs, fixed afterwards: hwcheck JSON is an array, not an object, and my first report path was hung up by the serial getty.)

## GREEN
- Full `os/docker/os-run.sh --privileged env IMAGE_TESTS_REUSE=1 os/docker/image-tests/run.sh` -> `IMAGE TESTS OK` (task-19-green-image.txt): all earlier checks plus 6 new t_live_medium checks (33 scripts in ORDER, LIVEMEDIA_TIMEOUT=3600). Floor ISO 1,590,816,768 bytes (309 MB under the floor limit); floor build 492 s.
- `os/docker/os-run.sh --privileged --both os/docker/image-tests/t_live_untouched.sh` -> `LIVE UNTOUCHED OK` (task-19-green-untouched.txt): PIKKO LIVE READY after 77 s; hwcheck exit 0 with JSON; no mount of sda/nvme; only /dev/zram0 in swapon; udev UDISKS_IGNORE=1 on sda2, sda3, nvme0n1p1, nvme0n1p2; both images' sha256 identical after clean power-off. Negative control: sda2 mounted rw, nvme swap active, windows image sha256 changed: all three detected.
- shellcheck -S warning clean on all image tests and the hook.
- First GREEN boot (task-19-green-untouched-run1-swapon-einval.txt) failed the negative control: my fake swap partition had no size, so mkswap's header ran past the partition (swapon EINVAL). Fixed (explicit size); rerun passed. The same latent bug exists in Task 17's t_untouched.sh make_disk, which explains why its swap step "did not fire".

## Concerns
1. Brief says `swapon --show` empty. The image ships in-memory zram swap on purpose (zram-generator), so the test allows /dev/zram* and fails on any other swap.
2. Boot test starts a test unit that prints on serial instead of typing into a login ("by hand over serial"): same real hwcheck code and probes; the image has no autologin on ttyS0. Uses kernel args `noprompt` (casper's eject prompt blocks poweroff) and `PIKKO_TEST_MOUNT_DISK=1`, both test-only.
3. Kernel is booted directly from the ISO's kernel/initrd with the default menu entry's command line (as Task 17), not through GRUB/shim; the signed chain is Task 3's proof.
4. Hook also applies to a preview build (harmless: 13swap already diverted; timeout appended twice). Temporary preview code left in place.
5. The first negative-control boot of an early RED run stalled in systemd for 20 min with no clear cause (never reproduced in 4 later boots; host was shared).
6. Disk: the Mac dipped to 4 GB free (other tracks); slot refused starts under 12 GB until it recovered. My cleanup: removed volumes pikko-os-target-{build,run}-sp6, os/target/work/{image-tests,live-untouched}. One dangling image (121 MB) left, not tied to sp6.
7. Task 22 should rerun t_live_untouched with the real session and UI hardware check. Part B and its t_live_note.sh remain.

---
# Task 19 Part B: live session, Try-mode note

Base 75e9da0. Nothing was run (founder ruling P36: no tests, no Docker or QEMU). The note crate is Linux-only (GTK 4 and layer shell; no pkg-config on this Mac), so it was not compile-checked; Cargo.lock was generated.

## Built (all under os/live, all listed in os/packaging/pikko-live/install.list)
- `greetd-live.toml`: initial_session signs user `pikko` (casper's live user) into `/usr/bin/pikko-session`; after log out agreety. Same shape as the preview file, user fixed.
- `pikko-live-config.service` (system, `ConditionKernelCommandLine=boot=casper`, `Before=greetd.service`): bind-mounts greetd-live.toml over `/etc/greetd/config.toml`, and (with `-`) over `/usr/share/pikko/greeter/greetd.toml`; installs the live dconf profile and db and runs `dconf update`. Fixed argv only. Enabled by a shipped wants link (no maintainer script).
- `dconf/profile-user`, `dconf/pikko.d/00-live`: database `pikko`, pinned-apps = schema default with `pikko-install.desktop` first. Put in place by the service into the live writable layer, so an installed disk's dconf is unchanged.
- `pikko-install.desktop`: "Install Pikko OS", `pkexec /usr/libexec/pikko/pikko-installer`.
- `pikko-live-note/` (own cargo workspace, gtk4 0.11, gtk4-layer-shell 0.9): top layer, anchored top only (centred), namespace `pikko-live-note`, no keyboard, empty input region, exact text "Trying Pikko OS. Nothing on this computer is touched." Installed at `/usr/libexec/pikko/pikko-live-note`.
- `systemd/pikko-live-note.service` (user, live only, wanted by pikko-session.target) and `systemd/pikko-live-hwcheck.service` (user, live only, `pikko-app hwcheck` once, marker in the live user's state dir).
- Also: build-debs.sh builds the note crate; `dconf-cli` and `pkexec` added to os/image/packages.list; os/live/README updated.

## Left out
- `os/docker/image-tests/t_live_note.sh` and the Step 1/2/4 test runs: ruling P36.

## Concerns
1. SP3's greetd.service drop-in starts greetd with `--config /usr/share/pikko/greeter/greetd.toml`, so the brief's bind mount over `/etc/greetd/config.toml` alone would be ignored once pikko-greeter is installed. I bind-mounted both. SP3's greeter is not on this branch, so this is unverified; its VT (1) vs my vt 7 may need a look at Task 22.
2. `/usr/libexec/pikko/pikko-installer` (the Calamares launcher) and its polkit action are not yet in any install.list; the desktop file's Exec assumes that path. Task 48 or a Task 30 follow-up must ship it.
3. `pikko-app hwcheck` exists only after Task 21 and SP5's host; until then the hwcheck unit fails once, harmlessly (marker is written after start).
4. pikko-live's control.in Depends only has shlibs; dconf-cli and pkexec come from packages.list, not as package Depends.
5. Not compiled: gtk4-rs API calls (set_input_region, CssProvider::load_from_string) written from memory of 0.11.
6. The preview's casper-bottom hook still writes a greetd config; the bind mount simply overrides it.
