//! The Bin (design 9.2.2), the parts that need no GTK: the user's trash
//! folders, their `.trashinfo` files, the 30-day rule, Restore, Empty and
//! "Moved by Pikko".
//!
//! This module deletes files for good, so it is strict:
//! - **Only the user's own trash folders** ([`trash_dirs`]): the home trash
//!   and mounted drives' `.Trash-$UID`, each a real folder (not a link)
//!   owned by this user. Every folder is opened again by descriptor with
//!   `O_NOFOLLOW` and its owner checked before anything in it is touched.
//! - **Nothing outside a trash `files` folder is deleted** (apart from the
//!   item's own `.trashinfo`), and no link is ever followed: a link is
//!   removed as itself, a folder is emptied by descriptor
//!   ([`remove`]).
//! - **An item and its `.trashinfo` go together.** The item is first
//!   renamed aside inside `files` ([`STAGED_PREFIX`], hidden from every
//!   list), then its `.trashinfo` is removed, then the item. A pass cut
//!   short is finished by the next one ([`purge`]): no item is left
//!   without its `.trashinfo`, and no `.trashinfo` without its item.
//! - **The 30-day rule only for Pikko's era** ([`expired`]): an item goes
//!   when it was binned at or after Pikko first started
//!   ([`first_start`]) and more than [`KEEP_DAYS`] days ago. An item
//!   binned before, one whose `.trashinfo` can't be read, or whose date
//!   is missing or unreadable, never goes. Nothing goes while the clock
//!   says it is before Pikko first started, and an item dated in the
//!   future never goes: the clock may be wrong.
//! - **Restore** ([`restore`]) puts an item back at its `.trashinfo`
//!   path, never over something already there, never into a folder that
//!   is gone (it isn't made again), never through a link to somewhere
//!   outside home.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDateTime, TimeZone};
use pikko_bridge::{BinItem, MovedItem};
use pikko_ipc::{ChangeKind, HistoryItem};
use rustix::fs::{
    AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, fchmod, fstat, openat, renameat_with,
    statat, unlinkat,
};
use rustix::io::Errno;

use crate::clip::{my_uid, read_capped, write_private};
use crate::menubar::plain_text;

/// One day, in seconds.
pub const DAY: u64 = 86_400;
/// An item binned since Pikko first started goes this many days later.
pub const KEEP_DAYS: u64 = 30;
/// "Moved by Pikko" lists changes this many days old at most (agentd's
/// undo works for 7 days).
pub const MOVED_DAYS: u64 = 7;
/// When Pikko first started, under `$XDG_STATE_HOME`.
pub const FIRST_START_FILE: &str = "pikko/first-start";
/// An item being removed, renamed aside inside `files` (its own name
/// follows). Short enough that any trashed name still fits (a `.trashinfo`
/// name, at most 255 bytes, holds the item's name plus 10 bytes).
pub const STAGED_PREFIX: &str = ".pikko-rm.";
/// The longest `.trashinfo` read.
pub const MAX_INFO: usize = 16 * 1024;
/// A file name's length in the Bin window.
pub const MAX_NAME: usize = 96;
/// A folder's length in the Bin window.
pub const MAX_PLACE: usize = 96;
/// A change's summary in "Moved by Pikko".
pub const MAX_SUMMARY: usize = 160;
/// Folders deeper than this inside one item aren't emptied (the item stays).
const MAX_DEPTH: usize = 128;

/// Restore found something at the item's old place.
pub const ALREADY_THERE: &str = "Something with that name is already there.";
/// Restore found the item's old folder gone (it isn't made again).
pub const FOLDER_GONE: &str = "The folder it came from isn't there any more.";
/// The item's `.trashinfo` is missing or can't be read.
pub const NO_ORIGIN: &str = "Pikko doesn't know where that came from.";
/// Anything else that keeps an item from going back (a link out of home,
/// another drive, a folder that can't be written).
pub const CANT_RESTORE: &str = "Pikko couldn't put that back.";
/// The item is no longer in the Bin.
pub const NOT_IN_BIN: &str = "That isn't in the Bin any more.";

// ------------------------------------------------------- first start

/// When Pikko first started: read from `state_dir/`[`FIRST_START_FILE`],
/// written there as `now` the first time (through the private-file
/// writer: fd-based, `O_NOFOLLOW`, a temporary file renamed over). A file
/// that is missing or can't be read is written again as `now`, which is
/// safe: items binned before then never go. If it can't be written, `now`
/// is still the answer (and the next start tries again).
pub fn first_start(state_dir: &Path, now: SystemTime) -> SystemTime {
    let path = state_dir.join(FIRST_START_FILE);
    let read = read_capped(&path, 64, false)
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|s| s.trim().parse::<u64>().ok());
    if let Some(secs) = read {
        return UNIX_EPOCH + Duration::from_secs(secs);
    }
    let secs = now
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = write_private(&path, format!("{secs}\n").as_bytes(), false);
    UNIX_EPOCH + Duration::from_secs(secs)
}

// ------------------------------------------------------- .trashinfo

/// What an item's `.trashinfo` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashInfo {
    /// Where the item was (absolute; a drive's relative path is taken
    /// from the drive's top).
    pub path: PathBuf,
    /// When it was binned; `None` when the date is missing or unreadable
    /// (the item then never goes).
    pub deleted_at: Option<SystemTime>,
}

impl TrashInfo {
    /// Reads a `.trashinfo` strictly: a `[Trash Info]` group with a
    /// `Path` (percent-encoded) that is absolute, or relative to `topdir`
    /// for a drive's trash, with no `.` or `..` and no NUL. `None`
    /// otherwise. The date is the user's local time, `YYYY-MM-DDThh:mm:ss`.
    pub fn parse(text: &str, topdir: Option<&Path>) -> Option<TrashInfo> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        if lines.next()? != "[Trash Info]" {
            return None;
        }
        let (mut path, mut date) = (None, None);
        for l in lines {
            if l.starts_with('[') {
                break;
            }
            if let Some(v) = l.strip_prefix("Path=") {
                path.get_or_insert(v);
            } else if let Some(v) = l.strip_prefix("DeletionDate=") {
                date.get_or_insert(v);
            }
        }
        let raw = percent_decode(path?)?;
        if raw.contains(&0) {
            return None;
        }
        let p = PathBuf::from(OsStr::from_bytes(&raw));
        let p = if p.is_absolute() { p } else { topdir?.join(p) };
        let plain = p
            .components()
            .all(|c| matches!(c, Component::RootDir | Component::Normal(_)));
        if !plain || p.file_name().is_none() {
            return None;
        }
        Some(TrashInfo {
            path: p,
            deleted_at: date.and_then(parse_date),
        })
    }
}

fn percent_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some(out)
}

/// A `DeletionDate` in local time. A time that doesn't exist locally (a
/// clock change skipped it) has no date; one that exists twice takes the
/// later, so an item never goes early.
fn parse_date(s: &str) -> Option<SystemTime> {
    let naive = NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%dT%H:%M:%S").ok()?;
    let local = Local.from_local_datetime(&naive).latest()?;
    let secs = u64::try_from(local.timestamp()).ok()?;
    Some(UNIX_EPOCH + Duration::from_secs(secs))
}

/// `t` as a `DeletionDate` (local time), as GIO writes it.
pub fn deletion_date(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Local
        .timestamp_opt(i64::try_from(secs).unwrap_or(0), 0)
        .single()
        .map(|d| d.format("%Y-%m-%dT%H:%M:%S").to_string())
        .unwrap_or_default()
}

// ------------------------------------------------------- the rule

/// Whether the item `info` describes goes now: binned at or after Pikko
/// first started, and more than [`KEEP_DAYS`] days ago. Never when the
/// date is missing, when `now` is before `first_start` or before the
/// item's date (the clock may be wrong).
pub fn expired(info: &TrashInfo, first_start: SystemTime, now: SystemTime) -> bool {
    let Some(deleted) = info.deleted_at else {
        return false;
    };
    if now < first_start || deleted < first_start {
        return false;
    }
    now.duration_since(deleted)
        .is_ok_and(|age| age > Duration::from_secs(KEEP_DAYS * DAY))
}

/// The days left before an item binned at `deleted` goes: `None` for an
/// item that never goes (binned before Pikko first started, or no date).
fn goes_in_days(
    deleted: Option<SystemTime>,
    first_start: SystemTime,
    now: SystemTime,
) -> Option<u32> {
    let deleted = deleted?;
    if deleted < first_start {
        return None;
    }
    let goes = deleted + Duration::from_secs(KEEP_DAYS * DAY);
    let left = goes.duration_since(now).map(|d| d.as_secs()).unwrap_or(0);
    u32::try_from(left.div_ceil(DAY)).ok()
}

// ------------------------------------------------------- Moved by Pikko

/// "Moved by Pikko": agentd's changes to files that can still be undone
/// (Files kind, undoable, with an id), younger than [`MOVED_DAYS`] days,
/// newest first. The summary is agentd's text, made plain and short.
pub fn moved_by_pikko(history: &[HistoryItem], now_unix: u64) -> Vec<MovedItem> {
    let mut out: Vec<(u64, MovedItem)> = history
        .iter()
        .filter(|h| h.kind == Some(ChangeKind::Files) && h.undoable)
        .filter(|h| h.at_unix.saturating_add(MOVED_DAYS * DAY) > now_unix)
        .filter_map(|h| {
            Some((
                h.at_unix,
                MovedItem {
                    change_id: h.change_id?,
                    summary: plain_text(&h.summary, MAX_SUMMARY),
                    when: days_ago(now_unix.saturating_sub(h.at_unix) / DAY),
                },
            ))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, m)| m).collect()
}

fn days_ago(days: u64) -> String {
    match days {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        n => format!("{n} days ago"),
    }
}

// ------------------------------------------------------- trash folders

/// One of the user's trash folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashDir {
    /// The trash folder (`~/.local/share/Trash`, `/media/u/stick/.Trash-1000`).
    pub root: PathBuf,
    /// The drive's top for a drive's trash (its `.trashinfo` paths may be
    /// relative to it); `None` for the home trash.
    pub topdir: Option<PathBuf>,
    /// Whose it is.
    uid: u32,
}

/// The user's trash folders: `home_trash`, then `.Trash-$uid` at the top
/// of each of `mounts`, each only when it is a real folder (not a link)
/// owned by `uid`. Each appears once.
pub fn trash_dirs(home_trash: &Path, mounts: &[PathBuf], uid: u32) -> Vec<TrashDir> {
    let own =
        |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_dir() && m.uid() == uid);
    let mut out = Vec::new();
    if own(home_trash) {
        out.push(TrashDir {
            root: home_trash.to_path_buf(),
            topdir: None,
            uid,
        });
    }
    for m in mounts {
        let root = m.join(format!(".Trash-{uid}"));
        if own(&root) && !out.iter().any(|d: &TrashDir| d.root == root) {
            out.push(TrashDir {
                root,
                topdir: Some(m.clone()),
                uid,
            });
        }
    }
    out
}

/// [`trash_dirs`] for this process's user.
pub fn user_trash_dirs(home_trash: &Path, mounts: &[PathBuf]) -> Vec<TrashDir> {
    trash_dirs(home_trash, mounts, my_uid())
}

/// A trash folder opened for work: its `files` and `info` folders, each
/// opened by descriptor without following a link, owned by the user.
struct Opened {
    files: OwnedFd,
    info: OwnedFd,
}

fn open_own(dir: &OwnedFd, name: &str, uid: u32) -> io::Result<OwnedFd> {
    let fd = openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    if fstat(&fd)?.st_uid != uid {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(fd)
}

impl TrashDir {
    fn open(&self) -> io::Result<Opened> {
        let root = rustix::fs::open(
            &self.root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        if fstat(&root)?.st_uid != self.uid {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Opened {
            files: open_own(&root, "files", self.uid)?,
            info: open_own(&root, "info", self.uid)?,
        })
    }
}

/// An item's own name in `files`: one plain name (no `/`, not `.` or `..`).
fn item_name(name: &OsStr) -> io::Result<&OsStr> {
    let b = name.as_bytes();
    if b.is_empty() || b == b"." || b == b".." || b.contains(&b'/') || b.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(name)
}

fn info_name(name: &OsStr) -> OsString {
    let mut n = name.to_os_string();
    n.push(".trashinfo");
    n
}

fn exists_at(dir: &OwnedFd, name: &OsStr) -> bool {
    statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).is_ok()
}

/// The text of `info/<name>.trashinfo`: a regular file (never through a
/// link) of at most [`MAX_INFO`] bytes, as UTF-8.
fn read_info(o: &Opened, name: &OsStr) -> Option<String> {
    let fd = openat(
        &o.info,
        info_name(name).as_os_str(),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    let st = fstat(&fd).ok()?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || u64::try_from(st.st_size).ok()? > MAX_INFO as u64
    {
        return None;
    }
    let mut out = Vec::new();
    fs::File::from(fd)
        .take(MAX_INFO as u64 + 1)
        .read_to_end(&mut out)
        .ok()?;
    String::from_utf8(out).ok()
}

/// An inode number as u64 (`ino_t`'s width differs between targets).
#[allow(clippy::unnecessary_cast)]
fn ino(st: &rustix::fs::Stat) -> u64 {
    st.st_ino as u64
}

/// The names in a folder opened by descriptor (no `.` or `..`).
fn names(dir: &OwnedFd) -> io::Result<Vec<OsString>> {
    let mut out = Vec::new();
    for e in Dir::read_from(dir)? {
        let e = e?;
        let n = e.file_name().to_bytes();
        if n != b"." && n != b".." {
            out.push(OsStr::from_bytes(n).to_os_string());
        }
    }
    Ok(out)
}

/// A name in `files` that is one of Pikko's items being removed (not a
/// user's item that happens to be named so: that one has its own info).
fn staged_original(o: &Opened, name: &OsStr) -> Option<OsString> {
    let rest = name.as_bytes().strip_prefix(STAGED_PREFIX.as_bytes())?;
    if rest.is_empty() || exists_at(&o.info, info_name(name).as_os_str()) {
        return None;
    }
    Some(OsStr::from_bytes(rest).to_os_string())
}

// ------------------------------------------------------- listing

/// One item in the Bin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Which of the trash folders given it is in.
    pub dir: usize,
    /// Its name in that trash's `files` folder.
    pub name: OsString,
    /// Its `.trashinfo`, when that can be read.
    pub info: Option<TrashInfo>,
    /// Its inode, so Empty Bin deletes only the very items it asked about.
    pub ino: u64,
}

/// Every item in `dirs`: the names in each `files` folder (Pikko's own
/// items being removed left out) with their `.trashinfo`.
pub fn list(dirs: &[TrashDir]) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, d) in dirs.iter().enumerate() {
        let Ok(o) = d.open() else { continue };
        let Ok(all) = names(&o.files) else { continue };
        for name in all {
            if staged_original(&o, &name).is_some() {
                continue;
            }
            let Ok(st) = statat(&o.files, name.as_os_str(), AtFlags::SYMLINK_NOFOLLOW) else {
                continue;
            };
            let info = read_info(&o, &name).and_then(|t| TrashInfo::parse(&t, d.topdir.as_deref()));
            out.push(Entry {
                dir: i,
                name,
                info,
                ino: ino(&st),
            });
        }
    }
    out
}

// ------------------------------------------------------- removing

/// Removes `name` from `dir` (a folder opened by descriptor): a folder is
/// emptied first, by descriptor, its links removed as themselves and
/// never followed; a folder that can't be written to is made writable
/// first when it is the user's.
fn remove_tree(dir: &OwnedFd, name: &OsStr, uid: u32, depth: usize) -> io::Result<()> {
    let st = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::Directory {
        return unlinkat(dir, name, AtFlags::empty()).map_err(Into::into);
    }
    if depth >= MAX_DEPTH {
        return Err(io::ErrorKind::Other.into());
    }
    // Swapped for a link meanwhile: O_NOFOLLOW refuses it.
    let sub = openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let sst = fstat(&sub)?;
    let mode = Mode::from_raw_mode(sst.st_mode);
    if sst.st_uid == uid && !mode.contains(Mode::RWXU) {
        fchmod(&sub, mode | Mode::RWXU)?;
    }
    for child in names(&sub)? {
        remove_tree(&sub, &child, uid, depth + 1)?;
    }
    unlinkat(dir, name, AtFlags::REMOVEDIR).map_err(Into::into)
}

/// Removes the item `name` and its `.trashinfo` together: renamed aside
/// in `files` (hidden from every list at once), its `.trashinfo` removed,
/// then the item itself. An item without a `.trashinfo` is removed
/// directly.
fn remove_opened(o: &Opened, name: &OsStr, uid: u32) -> io::Result<()> {
    let name = item_name(name)?;
    let info = info_name(name);
    if !exists_at(&o.info, &info) {
        return remove_tree(&o.files, name, uid, 0);
    }
    let mut staged = OsString::from(STAGED_PREFIX);
    staged.push(name);
    if exists_at(&o.files, &staged) {
        // A leftover of an earlier pass under this name: finished first.
        remove_tree(&o.files, &staged, uid, 0)?;
    }
    renameat_noreplace(&o.files, name, &o.files, &staged)?;
    match unlinkat(&o.info, info.as_os_str(), AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => {}
        Err(e) => return Err(e.into()),
    }
    remove_tree(&o.files, &staged, uid, 0)
}

/// Finishes passes cut short: each item renamed aside loses its
/// `.trashinfo` (unless the item's own name is back in `files`, a new item
/// that took the name) and then goes.
fn finish_staged(o: &Opened, uid: u32) {
    let Ok(all) = names(&o.files) else { return };
    for name in all {
        let Some(original) = staged_original(o, &name) else {
            continue;
        };
        if !exists_at(&o.files, &original) {
            let _ = unlinkat(&o.info, info_name(&original).as_os_str(), AtFlags::empty());
        }
        let _ = remove_tree(&o.files, &name, uid, 0);
    }
}

fn renameat_noreplace(
    from_dir: &OwnedFd,
    from: &OsStr,
    to_dir: &OwnedFd,
    to: &OsStr,
) -> io::Result<()> {
    renameat_with(from_dir, from, to_dir, to, RenameFlags::NOREPLACE).map_err(Into::into)
}

/// Removes the item `name` from `dir` for good, with its `.trashinfo`.
pub fn remove(dir: &TrashDir, name: &OsStr) -> io::Result<()> {
    let o = dir.open()?;
    remove_opened(&o, name, dir.uid)
}

/// [`remove`], only while `name` is still the item with inode `ino` (not
/// another item binned since under the same name).
fn remove_same(dir: &TrashDir, name: &OsStr, ino: u64) -> io::Result<()> {
    let o = dir.open()?;
    let st = statat(&o.files, item_name(name)?, AtFlags::SYMLINK_NOFOLLOW)?;
    if self::ino(&st) != ino {
        return Err(io::ErrorKind::NotFound.into());
    }
    remove_opened(&o, name, dir.uid)
}

/// The purge pass (at shell start and daily): in each of `dirs`, first
/// finishes a pass cut short, then removes every item that [`expired`]
/// says goes, with its `.trashinfo`. Items whose `.trashinfo` can't be
/// read stay. Returns how many went.
pub fn purge(dirs: &[TrashDir], first_start: SystemTime, now: SystemTime) -> usize {
    let mut gone = 0;
    for d in dirs {
        let Ok(o) = d.open() else { continue };
        finish_staged(&o, d.uid);
        let Ok(all) = names(&o.files) else { continue };
        for name in all {
            if staged_original(&o, &name).is_some() {
                continue;
            }
            let Some(info) =
                read_info(&o, &name).and_then(|t| TrashInfo::parse(&t, d.topdir.as_deref()))
            else {
                continue;
            };
            if expired(&info, first_start, now) && remove_opened(&o, &name, d.uid).is_ok() {
                gone += 1;
            }
        }
    }
    gone
}

// ------------------------------------------------------- restore

/// Puts the item `name` back where its `.trashinfo` says it was, and
/// removes the `.trashinfo`. Refused (nothing changes) when something is
/// already there ([`ALREADY_THERE`]), when that folder is gone
/// ([`FOLDER_GONE`]: it isn't made again), when the way there goes
/// through a link to somewhere outside `home`, or when the item's origin
/// can't be read ([`NO_ORIGIN`]). Never overwrites: the move itself
/// refuses to replace anything (`RENAME_NOREPLACE`).
pub fn restore(dir: &TrashDir, name: &OsStr, home: &Path) -> Result<PathBuf, &'static str> {
    let name = item_name(name).map_err(|_| NOT_IN_BIN)?;
    let o = dir.open().map_err(|_| CANT_RESTORE)?;
    if !exists_at(&o.files, name) {
        return Err(NOT_IN_BIN);
    }
    let info = read_info(&o, name)
        .and_then(|t| TrashInfo::parse(&t, dir.topdir.as_deref()))
        .ok_or(NO_ORIGIN)?;
    let (Some(parent), Some(file_name)) = (info.path.parent(), info.path.file_name()) else {
        return Err(NO_ORIGIN);
    };
    let real = match parent.canonicalize() {
        Ok(p) => p,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(FOLDER_GONE),
        Err(_) => return Err(CANT_RESTORE),
    };
    // A link on the way is followed only to somewhere inside home.
    let real_home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    if real != parent && !real.starts_with(&real_home) {
        return Err(CANT_RESTORE);
    }
    let to = rustix::fs::open(
        &real,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| {
        if e == Errno::NOENT {
            FOLDER_GONE
        } else {
            CANT_RESTORE
        }
    })?;
    if exists_at(&to, file_name) {
        return Err(ALREADY_THERE);
    }
    match renameat_noreplace(&o.files, name, &to, file_name) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(ALREADY_THERE),
        Err(_) => return Err(CANT_RESTORE),
    }
    let _ = unlinkat(&o.info, info_name(name).as_os_str(), AtFlags::empty());
    Ok(info.path)
}

// ------------------------------------------------------- the window's list

/// The items the Bin window was given, by the tokens issued with them.
/// A token is valid for the latest list only.
#[derive(Debug, Default)]
pub struct BinTokens {
    dirs: Vec<TrashDir>,
    items: HashMap<String, (usize, OsString)>,
}

impl BinTokens {
    /// The Bin window's list of `entries` (from [`list`] over `dirs`),
    /// newest first (undated items last, by name), each with a fresh
    /// token; and those tokens. Names and folders are outside text, made
    /// plain and short; a folder in `home` is written from `~`.
    pub fn issue(
        dirs: Vec<TrashDir>,
        entries: Vec<Entry>,
        home: &Path,
        first_start: SystemTime,
        now: SystemTime,
    ) -> (Vec<BinItem>, BinTokens) {
        let mut entries = entries;
        entries.sort_by(|a, b| {
            let when = |e: &Entry| e.info.as_ref().and_then(|i| i.deleted_at);
            when(b).cmp(&when(a)).then_with(|| a.name.cmp(&b.name))
        });
        let mut tokens = BinTokens {
            dirs,
            items: HashMap::new(),
        };
        let items = entries
            .into_iter()
            .map(|e| {
                let token = uuid::Uuid::new_v4().simple().to_string();
                let deleted_at = e.info.as_ref().and_then(|i| i.deleted_at);
                let item = BinItem {
                    token: token.clone(),
                    name: plain_text(
                        &e.info
                            .as_ref()
                            .and_then(|i| i.path.file_name())
                            .unwrap_or(&e.name)
                            .to_string_lossy(),
                        MAX_NAME,
                    ),
                    place: e
                        .info
                        .as_ref()
                        .and_then(|i| i.path.parent())
                        .map(|p| place(p, home))
                        .unwrap_or_default(),
                    deleted: deleted_at.map(|d| binned_words(d, now)).unwrap_or_default(),
                    goes_in_days: goes_in_days(deleted_at, first_start, now),
                };
                tokens.items.insert(token, (e.dir, e.name));
                item
            })
            .collect();
        (items, tokens)
    }

    /// The trash folder and item name `token` names, when it is in the
    /// latest list.
    pub fn resolve(&self, token: &str) -> Option<(&TrashDir, &OsStr)> {
        let (dir, name) = self.items.get(token)?;
        Some((self.dirs.get(*dir)?, name.as_os_str()))
    }
}

/// A folder for people: from `~` inside home, plain and short.
fn place(p: &Path, home: &Path) -> String {
    let shown = match p.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.to_string_lossy()),
        Err(_) => p.to_string_lossy().into_owned(),
    };
    plain_text(&shown, MAX_PLACE)
}

fn binned_words(deleted: SystemTime, now: SystemTime) -> String {
    let days = now
        .duration_since(deleted)
        .map(|d| d.as_secs() / DAY)
        .unwrap_or(0);
    match days {
        0 => "Binned today".to_owned(),
        1 => "Binned yesterday".to_owned(),
        n => format!("Binned {n} days ago"),
    }
}

// ------------------------------------------------------- Empty Bin

/// Empty Bin's question: the items asked about, so the confirm deletes
/// exactly those (nothing binned after the question).
#[derive(Debug, Clone)]
pub struct EmptyAsk {
    items: Vec<(TrashDir, OsString, u64)>,
}

impl EmptyAsk {
    /// Every item in `dirs` now (Pikko's own leftovers left out).
    pub fn of(dirs: &[TrashDir]) -> EmptyAsk {
        EmptyAsk {
            items: list(dirs)
                .into_iter()
                .filter_map(|e| Some((dirs.get(e.dir)?.clone(), e.name, e.ino)))
                .collect(),
        }
    }

    /// How many items the question is about.
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Deletes the items asked about that are still in the Bin (the very
    /// same items, not others binned since under their names), each with
    /// its `.trashinfo`. Returns how many went.
    pub fn delete(&self) -> usize {
        self.items
            .iter()
            .filter(|(d, n, ino)| remove_same(d, n, *ino).is_ok())
            .count()
    }
}
