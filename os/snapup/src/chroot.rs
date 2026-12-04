//! Running the update inside the snapshot (Spike C's CHROOT_BINDS). Every mount happens in a
//! private mount namespace (`unshare --mount --propagation private`), so the mounts vanish with
//! the process even if it is killed, and nothing mounted for the update is ever visible to the
//! running system.
use crate::backend::{Ctx, SnapError, run_ok};
use pikko_os_core::Runner;

/// Files inside a root that write the shared `/boot/grub` or the ESP. They are replaced by a
/// logging no-op for the whole update; the second lock is the empty staging `/boot` (Ubuntu's kernel
/// hook runs `update-grub` only when `/boot/grub/grub.cfg` exists, which the staging copy lacks).
pub const BLOCKED: [&str; 3] = [
    "usr/sbin/update-grub",
    "usr/sbin/update-grub2",
    "usr/sbin/grub-install",
];

/// What the no-op prints into the blocked log; the tests look for it.
pub const BLOCKED_LOG: &str = "/run/pikko-snapup-blocked.log";

const BLOCKED_SCRIPT: &str = "#!/bin/sh\n# pikko-snapup: never touch the shared /boot/grub or the ESP from inside a snapshot update\necho \"SNAPUP-BLOCKED $0 $*\" >> /run/pikko-snapup-blocked.log\nexit 0\n";

/// Starts the inner step of the update in a private mount namespace. The inner step is this same
/// binary (`__inner <id>`); it inherits the `PIKKO_*` overrides through the environment.
pub fn update(ctx: &Ctx, r: &dyn Runner, id: &str) -> Result<(), SnapError> {
    let exe = ctx.self_exe.to_string_lossy().into_owned();
    run_ok(
        r,
        &[
            "unshare",
            "--mount",
            "--propagation",
            "private",
            "env",
            "PIKKO_SNAPUP_INNER=1",
            &exe,
            "__inner",
            id,
        ],
    )
    .map(|_| ())
}

/// Inside the namespace: bind `/dev /proc /sys /run`, a staging `/boot`, the blocked no-ops, then
/// `unattended-upgrade` in the snapshot. The origin rules are the snapshot's own
/// `52pikko-auto-updates` drop-in and Ubuntu's, so they match an ext4 machine exactly: no origin is
/// passed on the command line.
pub fn inner(ctx: &Ctx, r: &dyn Runner, id: &str) -> Result<(), SnapError> {
    let snap = ctx.snapshot(id);
    let stage = ctx.stage(id);
    let (snap_s, stage_s) = (
        snap.to_string_lossy().into_owned(),
        stage.to_string_lossy().into_owned(),
    );
    let blocked = ctx.var.join("snapup").join("blocked-grub");
    std::fs::create_dir_all(blocked.parent().unwrap())?;
    std::fs::write(&blocked, BLOCKED_SCRIPT)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o755))?;
    }
    let blocked_s = blocked.to_string_lossy().into_owned();

    run_ok(r, &["mount", "--rbind", "/dev", &format!("{snap_s}/dev")])?;
    run_ok(
        r,
        &["mount", "-t", "proc", "proc", &format!("{snap_s}/proc")],
    )?;
    run_ok(
        r,
        &["mount", "-t", "sysfs", "sysfs", &format!("{snap_s}/sys")],
    )?;
    // resolv.conf is a link into /run/systemd/resolve, so this is also the DNS bind
    run_ok(r, &["mount", "--rbind", "/run", &format!("{snap_s}/run")])?;
    run_ok(r, &["mount", "--bind", &stage_s, &format!("{snap_s}/boot")])?;
    for rel in BLOCKED {
        if snap.join(rel).exists() {
            run_ok(
                r,
                &["mount", "--bind", &blocked_s, &format!("{snap_s}/{rel}")],
            )?;
        }
    }
    // A failed list refresh is not fatal: unattended-upgrade then works from the lists the running
    // root already has, and fails by itself if there is nothing to read.
    let _ = r.run(&["chroot", &snap_s, "apt-get", "-q", "update"]);
    run_ok(
        r,
        &[
            "chroot",
            &snap_s,
            "env",
            "DEBIAN_FRONTEND=noninteractive",
            "unattended-upgrade",
            "-v",
        ],
    )
    .map(|_| ())
}
