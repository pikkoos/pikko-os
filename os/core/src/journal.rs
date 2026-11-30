//! The crash-safe conversion journal at `/var/lib/pikko/conversion.json`.
//!
//! An entry is written as `Intent` before its action and flipped to `Done`
//! after, so a crash is always visible. The journal holds typed steps only and
//! never a password, key or token.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

pub const JOURNAL_PATH: &str = "/var/lib/pikko/conversion.json";
pub const JOURNAL_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    Converted,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalState {
    Applying,
    Applied,
    Undoing,
    Undone,
    GnomeRemoved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepStatus {
    Intent,
    Done,
    Reverted,
}

/// The btrfs snapshot taken before conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotRef {
    pub path: String,
}

/// Placeholder: the real enum is defined in Task 8. Without the `test-steps`
/// feature (enabled only for this crate's own tests) it has no values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    #[cfg(any(test, feature = "test-steps"))]
    Test(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub step: Step,
    pub status: StepStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pub version: u32,
    pub started_unix: u64,
    pub profile: Profile,
    pub snapshot: Option<SnapshotRef>,
    pub steps: Vec<Entry>,
    pub state: JournalState,
    pub gnome_unused_since_unix: Option<u64>,
}

/// Filesystem operations `save` uses, so tests can make one of them fail.
pub trait FsOps {
    /// Create or truncate `path`, write `data`, fsync the file.
    fn write_synced(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn sync_dir(&self, dir: &Path) -> io::Result<()>;
    fn create_dir_all(&self, dir: &Path) -> io::Result<()>;
}

pub struct RealFs;

impl FsOps for RealFs {
    fn write_synced(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(path)?;
        f.write_all(data)?;
        f.sync_all()
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::File::open(dir)?.sync_all()
    }
    fn create_dir_all(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

impl Journal {
    pub fn new(profile: Profile, started_unix: u64) -> Journal {
        Journal {
            version: JOURNAL_VERSION,
            started_unix,
            profile,
            snapshot: None,
            steps: Vec::new(),
            state: JournalState::Applying,
            gnome_unused_since_unix: None,
        }
    }

    /// `Ok(None)` when there is no journal. Unknown `version` is refused.
    pub fn load(path: &Path) -> io::Result<Option<Journal>> {
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let bad = |m: String| io::Error::new(io::ErrorKind::InvalidData, m);
        let value: serde_json::Value =
            serde_json::from_slice(&data).map_err(|e| bad(format!("journal is not valid: {e}")))?;
        match value.get("version").and_then(|v| v.as_u64()) {
            Some(v) if v == u64::from(JOURNAL_VERSION) => {}
            Some(v) => return Err(bad(format!("unknown journal version {v}"))),
            None => return Err(bad("journal has no version".into())),
        }
        serde_json::from_value(value)
            .map(Some)
            .map_err(|e| bad(format!("journal is not valid: {e}")))
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.save_with(path, &RealFs)
    }

    /// Write `path.tmp`, fsync it, rename over `path`, fsync the directory.
    /// A failure before the rename leaves the old file untouched.
    pub fn save_with(&self, path: &Path, fs: &dyn FsOps) -> io::Result<()> {
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        fs.create_dir_all(dir)?;
        let tmp = tmp_path(path);
        fs.write_synced(&tmp, &data)?;
        fs.rename(&tmp, path)?;
        fs.sync_dir(dir)
    }

    /// Indexes of `Intent` and `Done` entries, newest first. `Intent` entries
    /// count because the action may have run before the crash.
    pub fn pending_undo(&self) -> Vec<usize> {
        self.steps
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e.status, StepStatus::Intent | StepStatus::Done))
            .map(|(i, _)| i)
            .rev()
            .collect()
    }
}
