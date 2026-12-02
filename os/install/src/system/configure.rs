//! `Configure`: make the copied system this computer's. Steps are numbered
//! units (a resume skips the finished ones); the account step is run every
//! time so a password typed again after a resume is the one that is set.

use super::account::create_account;
use super::{check_target, fail, run_ok};
use crate::journal::InstallJournal;
use crate::plan::SUBVOLS;
use crate::secrets::SecretKind;
use crate::stages::{Ctx, PauseReason, Stage, StageError, StageId};
use pikko_os_core::Runner;
use std::path::{Path, PathBuf};

/// SP3's per-user first-run reads this.
pub const FIRST_RUN_MARKER: &str = "etc/pikko/first-run";
/// Task 39's `Safety`: full snapshots are on only when this exists.
pub const SNAPUP_MARKER: &str = "var/lib/pikko/snapup/enabled";

const NEEDS: &[SecretKind] = &[SecretKind::AccountPassword];

pub struct Configure {
    pub target: PathBuf,
    /// The live session's NetworkManager connections.
    pub nm_source: PathBuf,
    /// Where picture names are looked up (a name has no slash).
    pub picture_dir: PathBuf,
}

impl Configure {
    pub fn new(target: PathBuf) -> Configure {
        Configure {
            target,
            nm_source: PathBuf::from("/etc/NetworkManager/system-connections"),
            picture_dir: PathBuf::from("/usr/share/pixmaps/faces"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mount {
    /// Inside the target, "/" for the root.
    pub at: String,
    pub dev: String,
    pub fstype: String,
    pub subvol: Option<String>,
}

fn unescape(s: &str) -> String {
    // `findmnt -r` writes a space as \x20.
    s.replace("\\x20", " ")
}

/// `findmnt -rn -o TARGET,SOURCE,FSTYPE,OPTIONS --submounts <target>`: real
/// file systems only, the way they are mounted now.
pub(crate) fn parse_mounts(text: &str, target: &str) -> Vec<Mount> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        if f.len() < 4 {
            continue;
        }
        let (tgt, src, fst, opts) = (unescape(f[0]), f[1], f[2], f[3]);
        if !matches!(fst, "btrfs" | "ext4" | "ext3" | "ext2" | "xfs" | "vfat") {
            continue;
        }
        let Some(rel) = tgt.strip_prefix(target) else {
            continue;
        };
        let at = if rel.is_empty() {
            "/".to_string()
        } else {
            rel.to_string()
        };
        if !at.starts_with('/') || !src.starts_with("/dev/") {
            continue;
        }
        let dev = src.split('[').next().unwrap_or(src).to_string();
        let subvol = opts
            .split(',')
            .find_map(|o| o.strip_prefix("subvol="))
            .map(|v| v.trim_start_matches('/').to_string());
        out.push(Mount {
            at,
            dev,
            fstype: fst.to_string(),
            subvol,
        });
    }
    out.sort_by_key(|m| (m.at.matches('/').count(), m.at.clone()));
    out
}

fn blkid(r: &dyn Runner, dev: &str) -> Result<String, StageError> {
    let o = run_ok(r, &["blkid", "-o", "value", "-s", "UUID", dev], None)?;
    let u = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if u.is_empty() || !u.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(fail("a partition has no UUID, so fstab cannot name it"));
    }
    Ok(u)
}

fn put(path: &Path, body: &str) -> Result<(), StageError> {
    crate::disk::write_atomic(path, body)
        .map_err(|e| fail(format!("cannot write {}: {e}", path.display())))
}

/// Mounts the chroot tools need, undone when dropped.
struct ChrootMounts {
    dirs: Vec<String>,
}

impl ChrootMounts {
    fn new(r: &dyn Runner, target: &str) -> Result<ChrootMounts, StageError> {
        let mut m = ChrootMounts { dirs: vec![] };
        for d in ["dev", "proc", "sys"] {
            let dst = format!("{target}/{d}");
            let busy = matches!(r.run(&["mountpoint", "-q", &dst]), Ok(o) if o.status.success());
            if busy {
                continue;
            }
            std::fs::create_dir_all(&dst).map_err(|e| fail(format!("cannot make {dst}: {e}")))?;
            run_ok(r, &["mount", "--rbind", &format!("/{d}"), &dst], None)?;
            m.dirs.push(dst.clone());
            // Nothing done in here may travel back out to the live system.
            run_ok(r, &["mount", "--make-rslave", &dst], None)?;
        }
        Ok(m)
    }

    fn release(self, r: &dyn Runner) {
        for d in self.dirs.iter().rev() {
            let _ = r.run(&["umount", "-R", d]);
        }
    }
}

fn valid_hostname(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 63
        && !h.starts_with('-')
        && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn safe_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '-' | '.' | '/' | '@' | '+' | ':' | '(' | ')')
        })
        && !s.contains("..")
}

impl Configure {
    fn t(&self, rel: &str) -> PathBuf {
        self.target.join(rel)
    }

    fn mounts(&self, r: &dyn Runner) -> Result<Vec<Mount>, StageError> {
        let t = self.target.to_string_lossy().into_owned();
        let o = run_ok(
            r,
            &[
                "findmnt",
                "-rn",
                "-o",
                "TARGET,SOURCE,FSTYPE,OPTIONS",
                "--submounts",
                &t,
            ],
            None,
        )?;
        let ms = parse_mounts(&String::from_utf8_lossy(&o.stdout), &t);
        if !ms.iter().any(|m| m.at == "/") {
            return Err(fail(
                "the target is not mounted, so fstab cannot be written",
            ));
        }
        Ok(ms)
    }

    fn fstab_and_crypttab(&self, ctx: &mut Ctx, ms: &[Mount]) -> Result<(), StageError> {
        let mut fstab = String::from(
            "# Written by the Pikko OS installer. Devices by UUID; the root subvolume is chosen\n\
             # on the kernel command line, so this one file serves every root.\n",
        );
        for m in ms {
            let uuid = blkid(ctx.runner, &m.dev)?;
            let (opts, pass) = match m.fstype.as_str() {
                "btrfs" => match (m.at.as_str(), m.subvol.as_deref()) {
                    ("/", None | Some("@")) => ("defaults".to_string(), 0),
                    (_, Some(s)) => (format!("subvol={s}"), 0),
                    (_, None) => ("defaults".to_string(), 0),
                },
                "vfat" => ("umask=0077".to_string(), 1),
                _ => ("defaults".to_string(), if m.at == "/" { 1 } else { 2 }),
            };
            fstab.push_str(&format!(
                "UUID={uuid} {} {} {opts} 0 {pass}\n",
                m.at, m.fstype
            ));
        }
        put(&self.t("etc/fstab"), &fstab)?;
        let root = ms
            .iter()
            .find(|m| m.at == "/")
            .ok_or_else(|| fail("no root"))?;
        if let Some(name) = root.dev.strip_prefix("/dev/mapper/") {
            let o = run_ok(ctx.runner, &["cryptsetup", "status", name], None)?;
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            let dev = text
                .lines()
                .find_map(|l| l.trim().strip_prefix("device:"))
                .map(|d| d.trim().to_string())
                .ok_or_else(|| fail("cryptsetup does not say which partition is encrypted"))?;
            let uuid = blkid(ctx.runner, &dev)?;
            put(
                &self.t("etc/crypttab"),
                &format!("{name} UUID={uuid} none luks,discard\n"),
            )?;
        } else if ctx.journal.answers.encrypt {
            return Err(fail(
                "encryption was chosen but the root is not on a mapper device",
            ));
        }
        Ok(())
    }

    fn names_and_locale(&self, ctx: &mut Ctx) -> Result<(), StageError> {
        let a = ctx.journal.answers.clone();
        if !valid_hostname(&a.hostname) {
            return Err(fail("the computer name has characters a name cannot have"));
        }
        put(&self.t("etc/hostname"), &format!("{}\n", a.hostname))?;
        put(
            &self.t("etc/hosts"),
            &format!(
                "127.0.0.1 localhost\n127.0.1.1 {}\n::1 localhost ip6-localhost ip6-loopback\n",
                a.hostname
            ),
        )?;
        if !safe_word(&a.locale) || !safe_word(&a.keyboard) || !safe_word(&a.timezone) {
            return Err(fail(
                "the language, keyboard or time zone has odd characters",
            ));
        }
        put(
            &self.t("etc/default/locale"),
            &format!("LANG={}\n", a.locale),
        )?;
        let (layout, variant) = a
            .keyboard
            .split_once(':')
            .unwrap_or((a.keyboard.as_str(), ""));
        put(
            &self.t("etc/default/keyboard"),
            &format!(
                "XKBMODEL=\"pc105\"\nXKBLAYOUT=\"{layout}\"\nXKBVARIANT=\"{variant}\"\nXKBOPTIONS=\"\"\nBACKSPACE=\"guess\"\n"
            ),
        )?;
        put(&self.t("etc/timezone"), &format!("{}\n", a.timezone))?;
        let lt = self.t("etc/localtime");
        let _ = std::fs::remove_file(&lt);
        std::os::unix::fs::symlink(format!("/usr/share/zoneinfo/{}", a.timezone), &lt)
            .map_err(|e| fail(format!("cannot set the time zone: {e}")))?;
        let t = self.target.to_string_lossy().into_owned();
        if self.t("usr/sbin/locale-gen").exists() {
            let loc = a.locale.clone();
            run_ok(ctx.runner, &["chroot", &t, "locale-gen", &loc], None)?;
        }
        Ok(())
    }

    fn account(&self, ctx: &mut Ctx) -> Result<(), StageError> {
        let pw = ctx
            .secrets
            .get(SecretKind::AccountPassword)
            .ok_or_else(|| StageError::Paused(PauseReason::NeedSecrets(NEEDS.to_vec())))?;
        let a = &ctx.journal.answers;
        create_account(ctx.runner, &self.target, &a.login, &a.full_name, pw)
    }

    fn icon(&self, ctx: &mut Ctx) -> Result<(), StageError> {
        let a = ctx.journal.answers.clone();
        let Some(pic) = a.picture.filter(|p| !p.is_empty()) else {
            return Ok(());
        };
        if pic.contains('/') || pic.contains("..") {
            return Err(fail("the picture name must be a plain file name"));
        }
        let src = self.picture_dir.join(&pic);
        if !src.is_file() {
            ctx.log("account picture not found; the default picture is used");
            return Ok(());
        }
        let dir = self.t("var/lib/AccountsService");
        std::fs::create_dir_all(dir.join("icons"))
            .map_err(|e| fail(format!("no icons folder: {e}")))?;
        let dst = dir.join("icons").join(&a.login);
        std::fs::copy(&src, &dst).map_err(|e| fail(format!("cannot copy the picture: {e}")))?;
        put(
            &dir.join("users").join(&a.login),
            &format!(
                "[User]\nIcon=/var/lib/AccountsService/icons/{}\nSystemAccount=false\n",
                a.login
            ),
        )
    }

    /// Wi-Fi and wired connections as NetworkManager keeps them. `install`
    /// copies each file with mode 0600; their contents never pass through us.
    fn network(&self, ctx: &mut Ctx) -> Result<(), StageError> {
        let Ok(rd) = std::fs::read_dir(&self.nm_source) else {
            return Ok(());
        };
        let dst_dir = self.t("etc/NetworkManager/system-connections");
        std::fs::create_dir_all(&dst_dir)
            .map_err(|e| fail(format!("no connections folder: {e}")))?;
        let dd = dst_dir.to_string_lossy().into_owned();
        let mut names: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.ends_with(".nmconnection") && !n.contains('/'))
            .collect();
        names.sort();
        for n in &names {
            let src = self.nm_source.join(n).to_string_lossy().into_owned();
            let dst = format!("{dd}/{n}");
            run_ok(
                ctx.runner,
                &[
                    "install", "-m", "0600", "-o", "root", "-g", "root", "--", &src, &dst,
                ],
                None,
            )?;
        }
        ctx.log(format!("network: {} connections copied", names.len()));
        Ok(())
    }

    fn snapper(&self, ctx: &mut Ctx, btrfs_root: bool) -> Result<(), StageError> {
        if !btrfs_root || self.t("etc/snapper/configs/root").exists() {
            return Ok(());
        }
        // On the R3 layout @snapshots is already mounted at /.snapshots, and `snapper
        // create-config` would try to make that folder itself. The Task 5 spike wrote the
        // config by hand instead (template with SUBVOLUME="/", SNAPPER_CONFIGS="root");
        // create-config stays only as the fallback when the image has no template.
        let tpl = self.t("usr/share/snapper/config-templates/default");
        if let Ok(body) = std::fs::read_to_string(&tpl) {
            let mut cfg: Vec<String> = body
                .lines()
                .filter(|l| !l.trim_start().starts_with("SUBVOLUME="))
                .map(str::to_string)
                .collect();
            cfg.push("SUBVOLUME=\"/\"".to_string());
            std::fs::create_dir_all(self.t("etc/snapper/configs"))
                .map_err(|e| fail(format!("cannot make /etc/snapper/configs: {e}")))?;
            put(
                &self.t("etc/snapper/configs/root"),
                &(cfg.join("\n") + "\n"),
            )?;
            let dflt = self.t("etc/default/snapper");
            let old = std::fs::read_to_string(&dflt).unwrap_or_default();
            let mut lines: Vec<String> = old
                .lines()
                .filter(|l| !l.trim_start().starts_with("SNAPPER_CONFIGS="))
                .map(str::to_string)
                .collect();
            lines.push("SNAPPER_CONFIGS=\"root\"".to_string());
            std::fs::create_dir_all(self.t("etc/default"))
                .map_err(|e| fail(format!("cannot make /etc/default: {e}")))?;
            put(&dflt, &(lines.join("\n") + "\n"))?;
            ctx.log("snapper: root config written from the template");
            return Ok(());
        }
        let t = self.target.to_string_lossy().into_owned();
        run_ok(
            ctx.runner,
            &[
                "chroot",
                &t,
                "snapper",
                "--no-dbus",
                "-c",
                "root",
                "create-config",
                "/",
            ],
            None,
        )?;
        Ok(())
    }

    fn markers(&self, ctx: &mut Ctx, ms: &[Mount]) -> Result<(), StageError> {
        put(&self.t(FIRST_RUN_MARKER), "pending\n")?;
        let root_btrfs = ms.iter().any(|m| m.at == "/" && m.fstype == "btrfs");
        let r3 = root_btrfs
            && SUBVOLS.iter().filter(|s| **s != "@").all(|s| {
                ms.iter()
                    .any(|m| m.fstype == "btrfs" && m.subvol.as_deref() == Some(*s))
            });
        if r3 {
            put(&self.t(SNAPUP_MARKER), "full-snapshots\n")?;
        } else {
            ctx.log("not the R3 btrfs layout: updates are package safety only");
        }
        Ok(())
    }
}

impl Stage for Configure {
    fn id(&self) -> StageId {
        StageId::Configure
    }

    fn needs(&self, _: &InstallJournal) -> &'static [SecretKind] {
        NEEDS
    }

    fn run(&self, ctx: &mut Ctx, resume_from: u64) -> Result<(), StageError> {
        check_target(&self.target)?;
        let t = self.target.to_string_lossy().into_owned();
        let ms = self.mounts(ctx.runner)?;
        let btrfs_root = ms.iter().any(|m| m.at == "/" && m.fstype == "btrfs");
        let mut unit = 0u64;
        macro_rules! step {
            ($body:expr) => {{
                unit += 1;
                if unit > resume_from {
                    $body?;
                    ctx.report(unit)?;
                }
            }};
        }
        step!(self.fstab_and_crypttab(ctx, &ms));
        step!(self.names_and_locale(ctx));
        // Always: a password typed again after a resume is the one that is set.
        self.account(ctx)?;
        unit += 1;
        ctx.report(unit.max(resume_from))?;
        step!(self.icon(ctx));
        step!(self.network(ctx));
        // The tools below run inside the new system.
        let mounts = ChrootMounts::new(ctx.runner, &t)?;
        let res = (|| -> Result<(), StageError> {
            step!(self.snapper(ctx, btrfs_root));
            step!(
                run_ok(
                    ctx.runner,
                    &["chroot", &t, "update-initramfs", "-u", "-k", "all"],
                    None
                )
                .map(|_| ())
            );
            Ok(())
        })();
        mounts.release(ctx.runner);
        res?;
        step!(self.markers(ctx, &ms));
        Ok(())
    }

    fn safe_point(&self) -> bool {
        true
    }
}
