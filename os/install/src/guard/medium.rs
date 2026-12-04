//! Pause when the stick the live system runs from is pulled.
//!
//! Spike A (`STICK_PULL`, `os/spikes/a-casper/RESULT.md`): when the boot
//! medium disappears, a live session started without `toram` dies and
//! re-attaching the same stick does not bring it back; one started with
//! `toram` carries on. So:
//! - on a `toram` session the stick is not needed and never pauses;
//! - otherwise the installer pauses with `PutStickBack` at the next safe
//!   point; the way forward is to boot the stick again and Resume from the
//!   journal on the drive's start-up partition;
//! - when free memory allows, the image is copied into memory first
//!   ([`StickPolicy::CopyToRam`]), so a pull in the middle of the copy stage is
//!   noticed at the next safe point instead of failing a read; when it does
//!   not, the copy reads the stick and "reattach" is all there is
//!   ([`StickPolicy::Reattach`], which the spike measured as not recovering the
//!   session: the pause and Resume path is the real recovery).

use super::Guard;
use crate::stages::PauseReason;
use pikko_os_core::Runner;
use std::io;
use std::path::{Path, PathBuf};

/// Free memory kept for the installer, the live session and the target's
/// page cache when the image is copied into memory.
const RAM_HEADROOM_MB: u64 = 1536;

/// Where casper mounts the stick.
const MEDIUM_MOUNT: &str = "/cdrom";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickPolicy {
    /// Booted with `toram`: the stick is not needed.
    Toram,
    /// Copy `filesystem.squashfs` into memory before the copy stage.
    CopyToRam,
    /// Not enough memory: read the stick and rely on pausing and Resume.
    Reattach,
}

fn has_word(cmdline: &str, word: &str) -> bool {
    cmdline.split_whitespace().any(|w| w == word)
}

/// Which way the installer handles the stick, from the boot command line, the
/// memory that is free and the size of the image.
pub fn stick_policy(cmdline: &str, mem_available_mb: u64, squashfs_mb: u64) -> StickPolicy {
    if has_word(cmdline, "toram") {
        StickPolicy::Toram
    } else if mem_available_mb >= squashfs_mb + RAM_HEADROOM_MB {
        StickPolicy::CopyToRam
    } else {
        StickPolicy::Reattach
    }
}

/// `MemAvailable` of `/proc/meminfo` text, in MB.
pub fn mem_available_mb(meminfo: &str) -> Option<u64> {
    meminfo.lines().find_map(|l| {
        let rest = l.strip_prefix("MemAvailable:")?;
        let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
        Some(kb / 1024)
    })
}

/// Copy the image into memory (a tmpfs folder such as `/run/pikko-install`)
/// and return the new path for the copy stage to read.
pub fn copy_squashfs_to_ram(r: &dyn Runner, src: &Path, ram_dir: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(ram_dir)?;
    let dst = ram_dir.join("filesystem.squashfs");
    let (s, d) = (src.to_string_lossy(), dst.to_string_lossy());
    let o = r.run(&["cp", "--reflink=never", "--", &s, &d])?;
    if !o.status.success() {
        let _ = std::fs::remove_file(&dst);
        return Err(io::Error::other(
            "the image could not be copied into memory",
        ));
    }
    Ok(dst)
}

/// The disk a partition (or disk) node belongs to: `sdb1` is `sdb`,
/// `nvme0n1p2` is `nvme0n1`, `mmcblk0p1` is `mmcblk0`, `sr0` stays `sr0`.
pub fn disk_of(node: &str) -> String {
    let digits_end = node.trim_end_matches(|c: char| c.is_ascii_digit());
    if digits_end.len() == node.len() {
        return node.to_string();
    }
    if let Some(base) = digits_end.strip_suffix('p')
        && base.ends_with(|c: char| c.is_ascii_digit())
    {
        return base.to_string();
    }
    if ["sd", "vd", "hd", "xvd"]
        .iter()
        .any(|p| node.starts_with(p))
    {
        return digits_end.to_string();
    }
    node.to_string()
}

/// The node (for example `sdb`) of the disk mounted at `/cdrom`, from
/// `/proc/mounts` text.
pub fn medium_node(mounts: &str) -> Option<String> {
    mounts.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        let (src, mnt) = (f.next()?, f.next()?);
        (mnt == MEDIUM_MOUNT)
            .then(|| src.strip_prefix("/dev/"))
            .flatten()
            .map(disk_of)
    })
}

/// Like [`medium_node`], but a symlink source such as `/dev/disk/by-label/PIKKO_OS`
/// (casper mounts the stick by label) is followed to the real device node under `root`.
pub fn medium_node_in(root: &Path, mounts: &str) -> Option<String> {
    let node = medium_node(mounts)?;
    if !node.contains('/') {
        return Some(node);
    }
    let real = std::fs::canonicalize(root.join("dev").join(&node)).ok()?;
    let name = real.file_name()?.to_str()?.to_string();
    Some(disk_of(&name))
}

/// Pauses with `PutStickBack` once the live medium's block device is gone.
pub struct MediumWatch {
    root: PathBuf,
    device: String,
    in_memory: bool,
}

impl MediumWatch {
    /// Watch `device` (for example `sdb`) under `<root>/sys/class/block`.
    pub fn new(root: impl Into<PathBuf>, device: impl Into<String>) -> MediumWatch {
        MediumWatch {
            root: root.into(),
            device: device.into(),
            in_memory: false,
        }
    }

    /// Find the live medium from `<root>/proc/mounts`. `None` when nothing is
    /// mounted at `/cdrom` (not a live session, nothing to watch). A `toram`
    /// session is watched by nothing: it does not need the stick.
    pub fn detect(root: impl Into<PathBuf>) -> Option<MediumWatch> {
        let root = root.into();
        let mounts = std::fs::read_to_string(root.join("proc/mounts")).ok()?;
        let device = medium_node_in(&root, &mounts)?;
        let cmdline = std::fs::read_to_string(root.join("proc/cmdline")).unwrap_or_default();
        Some(MediumWatch {
            in_memory: has_word(&cmdline, "toram"),
            root,
            device,
        })
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    /// Is the medium's block device still there?
    pub fn present(&self) -> bool {
        self.root
            .join("sys/class/block")
            .join(&self.device)
            .exists()
    }
}

impl Guard for MediumWatch {
    fn check(&self) -> Option<PauseReason> {
        if self.in_memory || self.present() {
            None
        } else {
            Some(PauseReason::PutStickBack)
        }
    }
}
