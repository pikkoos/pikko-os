//! Downloads (Task 45d). Each one gets a free name in the folder (normally
//! `~/Downloads`), and is written as `<name>.part` until it is finished, so a
//! half-written file never looks like a whole one. The `.part` file is made
//! when the download starts, which holds the name.
//!
//! Only the file name reaches the chrome ([`DownloadView`]), never the path.
//! Nothing here runs or opens a file: the browser hands a finished file to
//! the app set for its type only on the person's click, and a file that runs
//! or installs something ([`may_open`] is false) opens its folder instead.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// The longest file name kept, in bytes (most file systems allow 255, and
/// `.part` and a ` (n)` must still fit).
const MAX_NAME_BYTES: usize = 200;
const PART: &str = ".part";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DownloadId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Running,
    Done,
    Failed,
}

/// One download as the chrome sees it: its name, never its path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DownloadView {
    pub id: u32,
    pub name: String,
    pub status: DownloadStatus,
    pub received: u64,
    pub total: Option<u64>,
}

struct Entry {
    id: DownloadId,
    /// The file name it has (or will have when finished).
    name: String,
    dir: PathBuf,
    status: DownloadStatus,
    received: u64,
    total: Option<u64>,
}

impl Entry {
    fn part(&self) -> PathBuf {
        self.dir.join(format!("{}{PART}", self.name))
    }
}

#[derive(Default)]
pub struct Downloads {
    next: u32,
    entries: Vec<Entry>,
}

impl Downloads {
    pub fn new() -> Downloads {
        Downloads::default()
    }

    /// Starts a download of `suggested_name` (only its last part is used)
    /// into `dir`: picks a name no file and no running download has, makes
    /// `<name>.part` there and returns its path, which the download writes
    /// to. If the folder can't be made or written, the path is still
    /// returned; writing there fails, and the browser calls [`Self::fail`].
    pub fn start(&mut self, suggested_name: &str, dir: &Path) -> PathBuf {
        let _ = fs::create_dir_all(dir);
        let wanted = safe_name(suggested_name);
        let (stem, ext) = split_name(&wanted);
        let mut name = wanted.clone();
        for n in 1..=9999u32 {
            if self.is_free(dir, &name) {
                // create_new: another program can't have taken it in between.
                match OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(dir.join(format!("{name}{PART}")))
                {
                    Ok(_) => break,
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(_) => break,
                }
            }
            name = format!("{stem} ({n}){ext}");
        }
        self.next += 1;
        let entry = Entry {
            id: DownloadId(self.next),
            name,
            dir: dir.to_path_buf(),
            status: DownloadStatus::Running,
            received: 0,
            total: None,
        };
        let part = entry.part();
        self.entries.push(entry);
        part
    }

    /// The running download writing to `part` (the path [`Self::start`] gave).
    pub fn id_of(&self, part: &Path) -> Option<DownloadId> {
        self.entries
            .iter()
            .find(|e| e.status == DownloadStatus::Running && e.part() == part)
            .map(|e| e.id)
    }

    pub fn progress(&mut self, id: DownloadId, received: u64, total: Option<u64>) {
        if let Some(e) = self.running(id) {
            e.received = received;
            e.total = total.filter(|t| *t > 0);
        }
    }

    /// The download is whole: `<name>.part` becomes `<name>`. If a file of
    /// that name appeared meanwhile, the download takes the next free name.
    /// Returns where it is now.
    pub fn finish(&mut self, id: DownloadId) -> io::Result<PathBuf> {
        let Some(at) = self
            .entries
            .iter()
            .position(|e| e.id == id && e.status == DownloadStatus::Running)
        else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no such download"));
        };
        let part = self.entries[at].part();
        let dir = self.entries[at].dir.clone();
        let mut name = self.entries[at].name.clone();
        let (stem, ext) = split_name(&name);
        let mut n = 0;
        while dir.join(&name).exists() {
            n += 1;
            name = format!("{stem} ({n}){ext}");
        }
        let target = dir.join(&name);
        if let Err(e) = fs::rename(&part, &target) {
            self.fail(id);
            return Err(e);
        }
        let e = &mut self.entries[at];
        e.name = name;
        e.status = DownloadStatus::Done;
        if e.total.is_none() {
            e.total = Some(e.received);
        }
        Ok(target)
    }

    /// The download stopped (an error, or the person cancelled): its `.part`
    /// file is removed.
    pub fn fail(&mut self, id: DownloadId) {
        if let Some(e) = self.running(id) {
            let _ = fs::remove_file(e.part());
            e.status = DownloadStatus::Failed;
        }
    }

    /// Where a finished download is (for the browser's own use: opening it
    /// or its folder on the person's click). Never sent to the chrome.
    pub fn path(&self, id: DownloadId) -> Option<PathBuf> {
        self.entries
            .iter()
            .find(|e| e.id == id && e.status == DownloadStatus::Done)
            .map(|e| e.dir.join(&e.name))
    }

    /// The folder a download is in.
    pub fn folder(&self, id: DownloadId) -> Option<PathBuf> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.dir.clone())
    }

    /// Forgets the finished and failed downloads (their files stay).
    pub fn clear_finished(&mut self) {
        self.entries.retain(|e| e.status == DownloadStatus::Running);
    }

    pub fn list(&self) -> Vec<DownloadView> {
        self.entries
            .iter()
            .map(|e| DownloadView {
                id: e.id.0,
                name: e.name.clone(),
                status: e.status,
                received: e.received,
                total: e.total,
            })
            .collect()
    }

    fn running(&mut self, id: DownloadId) -> Option<&mut Entry> {
        self.entries
            .iter_mut()
            .find(|e| e.id == id && e.status == DownloadStatus::Running)
    }

    fn is_free(&self, dir: &Path, name: &str) -> bool {
        !dir.join(name).exists()
            && !dir.join(format!("{name}{PART}")).exists()
            && !self
                .entries
                .iter()
                .any(|e| e.status == DownloadStatus::Running && e.dir == dir && e.name == name)
    }
}

/// A plain file name from what a site suggests: only its last part (no
/// folder can be named), no control characters, no leading dots (no hidden
/// file), at most 200 bytes, and "download" when nothing is left.
pub fn safe_name(suggested: &str) -> String {
    let last = suggested.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control()).collect();
    let clean = clean.trim().trim_start_matches('.').trim();
    let mut name = String::new();
    for c in clean.chars() {
        if name.len() + c.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        name.push(c);
    }
    if name.is_empty() {
        "download".to_owned()
    } else {
        name
    }
}

/// `report.pdf` → (`report`, `.pdf`); `data.tar.gz` → (`data`, `.tar.gz`);
/// `README` → (`README`, ``).
fn split_name(name: &str) -> (String, String) {
    let lower = name.to_ascii_lowercase();
    for double in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"] {
        if lower.ends_with(double) && name.len() > double.len() {
            let at = name.len() - double.len();
            return (name[..at].to_owned(), name[at..].to_owned());
        }
    }
    match name.rfind('.') {
        Some(at) if at > 0 => (name[..at].to_owned(), name[at..].to_owned()),
        _ => (name.to_owned(), String::new()),
    }
}

/// Kinds of file that run or install something when opened. The browser
/// never opens these, even on a click: it shows their folder.
const RUNS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "csh",
    "ksh",
    "fish",
    "run",
    "bin",
    "out",
    "elf",
    "appimage",
    "desktop",
    "deb",
    "rpm",
    "snap",
    "flatpak",
    "flatpakref",
    "flatpakrepo",
    "exe",
    "msi",
    "bat",
    "cmd",
    "com",
    "scr",
    "ps1",
    "vbs",
    "jar",
    "py",
    "pyc",
    "pl",
    "rb",
    "php",
    "js",
    "mjs",
    "lua",
    "tcl",
    "so",
    "ko",
    "apk",
    "dmg",
    "pkg",
    "command",
    "x86_64",
    "service",
    "kdesktop",
];

/// Whether a downloaded file may be handed to the app set for its type when
/// the person clicks it.
pub fn may_open(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((_, ext)) => !RUNS.contains(&ext.to_ascii_lowercase().as_str()),
        // No extension: could be a program.
        None => false,
    }
}
