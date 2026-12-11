//! What Settings' Updates page reads from `pikko-snapup` (the updater of an installed
//! Pikko OS): `config --json`, `status --json` and `list --json`, and which saved
//! version "go back to before this update" starts. Parsing only; the Settings app runs
//! the commands. Unknown fields are ignored, so a newer `pikko-snapup` still reads.

use serde::Deserialize;

/// The root a machine starts when the command line names none.
pub const BASE_ROOT: &str = "@";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Automatic,
    TellMeFirst,
    Manual,
}

impl Mode {
    /// The word `pikko-snapup set-mode` takes.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Automatic => "automatic",
            Mode::TellMeFirst => "tell-me-first",
            Mode::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Config {
    pub mode: Mode,
    #[serde(default = "default_start")]
    pub window_start_hour: u32,
    #[serde(default = "default_end")]
    pub window_end_hour: u32,
}

fn default_start() -> u32 {
    1
}
fn default_end() -> u32 {
    5
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Safety {
    FullSnapshots,
    PikkoPackagesOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Prepared {
    pub id: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Status {
    pub safety: Safety,
    pub prepared: Option<Prepared>,
    #[serde(default)]
    pub stale: bool,
    #[serde(default)]
    pub words: String,
}

impl Status {
    /// The update ready for the next restart. A stale one is redone tonight, so it is not
    /// shown as waiting.
    pub fn waiting(&self) -> Option<&Prepared> {
        self.prepared.as_ref().filter(|_| !self.stale)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Kind {
    Update,
    Major,
    PreConvert,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Saved {
    pub id: String,
    pub kind: Kind,
    pub created_unix: u64,
    pub summary: String,
    /// The version it was made from; "" in records written before 0.4.0.
    #[serde(default)]
    pub from: String,
}

/// One line of the page's history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRow {
    pub id: String,
    pub name: String,
    pub created_unix: u64,
    pub can_go_back: bool,
}

pub fn parse_config(json: &str) -> Option<Config> {
    serde_json::from_str(json).ok()
}

pub fn parse_status(json: &str) -> Option<Status> {
    serde_json::from_str(json).ok()
}

pub fn parse_list(json: &str) -> Option<Vec<Saved>> {
    serde_json::from_str(json).ok()
}

/// Same rule as `pikko-snapup`: a version name is short and made of letters, digits,
/// `-` and `_`.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The running version, from `/proc/cmdline` (`pikko.root=<id>`); the base root otherwise.
pub fn running_root(cmdline: &str) -> String {
    cmdline
        .split_whitespace()
        .find_map(|w| w.strip_prefix("pikko.root="))
        .filter(|id| valid_id(id))
        .unwrap_or(BASE_ROOT)
        .to_string()
}

/// The version "go back to before `id`" starts: the one `id` was made from. Refused when
/// that is unknown, no longer kept, already running, or when `id` is still waiting.
pub fn go_back_target(
    saved: &[Saved],
    id: &str,
    running: &str,
    waiting: Option<&str>,
) -> Result<String, &'static str> {
    let s = saved
        .iter()
        .find(|s| s.id == id && matches!(s.kind, Kind::Update | Kind::Major))
        .ok_or("I can't find that update any more. Look at the list again.")?;
    if waiting == Some(id) {
        return Err("That update hasn't started yet, so there is nothing to go back from.");
    }
    if s.from != BASE_ROOT && !valid_id(&s.from) {
        return Err("I don't know which version that update was made from.");
    }
    if s.from == running {
        return Err("This computer is already on the version from before that update.");
    }
    if s.from != BASE_ROOT && !saved.iter().any(|o| o.id == s.from) {
        return Err("The version from before that update is no longer kept.");
    }
    Ok(s.from.clone())
}

/// The page's history: updates only (the way back from a conversion is not one), newest
/// first as listed.
pub fn update_rows(saved: &[Saved], running: &str, waiting: Option<&str>) -> Vec<UpdateRow> {
    saved
        .iter()
        .filter(|s| matches!(s.kind, Kind::Update | Kind::Major))
        .map(|s| UpdateRow {
            id: s.id.clone(),
            name: s.summary.clone(),
            created_unix: s.created_unix,
            can_go_back: go_back_target(saved, &s.id, running, waiting).is_ok(),
        })
        .collect()
}
