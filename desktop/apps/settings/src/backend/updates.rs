//! Settings' Updates & recovery page. The page follows a port: on Pikko OS it is
//! [`SnapupPort`], which reads and drives SP6's `pikko-snapup`. Where that is not
//! installed (Pikko added to a plain Ubuntu), [`UnavailablePort`] says, in one plain
//! sentence, that Ubuntu updates this computer; it refuses every write in plain
//! words and changes nothing.
//!
//! The page names an update only by an id from the port's own history, and the
//! overnight window only in whole hours; nothing it sends is a path, a package
//! name or a command.

use std::rc::Rc;

use chrono::{NaiveTime, Timelike};
pub use pikko_app_bridge::UpdateMode;
use pikko_app_bridge::{MajorUpgradeView, UpdateItemView, UpdateRecordView, UpdatesReply};
use serde_json::Value;

const FAILED: &str = "I couldn't read that.";
pub const UNAVAILABLE_WORDS: &str =
    "Pikko's updater arrives with Pikko OS 1.0. Until then Ubuntu updates this computer.";
const REFUSED: &str = "Updates can't be changed here yet. Ubuntu updates this computer for now.";
const BAD_WINDOW: &str = "The window must start at least an hour before it ends.";
const NO_SUCH_UPDATE: &str = "I can't find that update any more. Look at the list again.";

/// The default overnight window: 1 to 5 AM.
pub const DEFAULT_FROM_HOUR: u32 = 1;
pub const DEFAULT_TO_HOUR: u32 = 5;

/// Which kind of safety net this machine has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Safety {
    /// A snapshot of the system is taken before each update.
    Snapshot,
    /// The package history is kept, and an update is undone from it.
    PackageHistory,
}

impl Safety {
    fn kind(self) -> &'static str {
        match self {
            Safety::Snapshot => "snapshot",
            Safety::PackageHistory => "package history",
        }
    }
    fn words(self) -> &'static str {
        match self {
            Safety::Snapshot => {
                "Before each update this computer takes a snapshot of the system, so it can go back exactly as it was."
            }
            Safety::PackageHistory => {
                "This computer keeps a history of what each update changed, so it can undo an update from that."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateItem {
    pub id: String,
    pub name: String,
    pub size_words: String,
    pub whats_new: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRecord {
    pub id: String,
    pub name: String,
    pub when: String,
    pub can_go_back: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MajorUpgrade {
    pub title: String,
    pub words: String,
}

/// What the updater reports when it is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatesInfo {
    pub mode: UpdateMode,
    pub window_from: NaiveTime,
    pub window_to: NaiveTime,
    pub safety: Safety,
    pub pending: Vec<UpdateItem>,
    pub major: Option<MajorUpgrade>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdatesState {
    Unavailable { words: String },
    Available(UpdatesInfo),
}

/// The updater, as the page sees it (SP6 implements it).
pub trait UpdatesPort {
    fn state(&self) -> UpdatesState;
    fn set_mode(&self, m: UpdateMode) -> Result<(), String>;
    fn set_window(&self, from: NaiveTime, to: NaiveTime) -> Result<(), String>;
    fn history(&self) -> Vec<UpdateRecord>;
    /// Goes back to before update `id`; the computer restarts once.
    fn rollback(&self, id: &str) -> Result<(), String>;
}

/// SP4's real port: there is no updater yet.
pub struct UnavailablePort;

impl UpdatesPort for UnavailablePort {
    fn state(&self) -> UpdatesState {
        UpdatesState::Unavailable {
            words: UNAVAILABLE_WORDS.to_owned(),
        }
    }
    fn set_mode(&self, _m: UpdateMode) -> Result<(), String> {
        Err(REFUSED.to_owned())
    }
    fn set_window(&self, _from: NaiveTime, _to: NaiveTime) -> Result<(), String> {
        Err(REFUSED.to_owned())
    }
    fn history(&self) -> Vec<UpdateRecord> {
        Vec::new()
    }
    fn rollback(&self, _id: &str) -> Result<(), String> {
        Err(REFUSED.to_owned())
    }
}

/// The updater of an installed Pikko OS.
pub const SNAPUP_BIN: &str = "/usr/bin/pikko-snapup";
const PKEXEC: &str = "/usr/bin/pkexec";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
const NOT_ALLOWED: &str = "You didn't allow it, so nothing changed.";
const NO_UPDATER: &str = "I couldn't reach Pikko's updater. Nothing changed.";

/// How [`SnapupPort`] runs programs: always a fixed program with fixed words, never a
/// shell. Tests give a fake.
pub trait Run {
    /// Exit code (`None` when killed or not started), stdout, stderr.
    fn run(&self, argv: &[&str]) -> (Option<i32>, String, String);
    fn cmdline(&self) -> String;
}

pub struct SystemRun;

impl Run for SystemRun {
    fn run(&self, argv: &[&str]) -> (Option<i32>, String, String) {
        let Some((prog, args)) = argv.split_first() else {
            return (None, String::new(), String::new());
        };
        match std::process::Command::new(prog)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
        {
            Ok(o) => (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned(),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            ),
            Err(_) => (None, String::new(), String::new()),
        }
    }
    fn cmdline(&self) -> String {
        std::fs::read_to_string("/proc/cmdline").unwrap_or_default()
    }
}

/// SP6's port: `pikko-snapup` reads without rights; every change goes through pkexec
/// (polkit action `org.pikkoos.snapup`, asked once with Pikko's own prompt).
pub struct SnapupPort<R: Run> {
    run: R,
}

impl<R: Run> SnapupPort<R> {
    pub fn new(run: R) -> Self {
        SnapupPort { run }
    }

    fn read(&self, verb: &str) -> Option<String> {
        match self.run.run(&[SNAPUP_BIN, verb, "--json"]) {
            (Some(0), out, _) => Some(out),
            _ => None,
        }
    }

    /// A change as root. pkexec says 126 when the person dismissed the prompt and 127
    /// when polkit refused; pikko-snapup's own refusals are plain words on stderr.
    fn change(&self, args: &[&str]) -> Result<(), String> {
        let mut argv = vec![PKEXEC, SNAPUP_BIN];
        argv.extend_from_slice(args);
        match self.run.run(&argv) {
            (Some(0), _, _) => Ok(()),
            (Some(126 | 127), _, _) => Err(NOT_ALLOWED.to_owned()),
            (Some(_), _, err) => {
                let words = err
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .map(|l| {
                        l.trim()
                            .trim_start_matches("pikko-snapup:")
                            .trim()
                            .to_owned()
                    })
                    .unwrap_or_default();
                Err(if words.is_empty() {
                    NO_UPDATER.to_owned()
                } else {
                    words
                })
            }
            (None, _, _) => Err(NO_UPDATER.to_owned()),
        }
    }

    fn saved(&self) -> (Vec<pikko_syscore::snapup::Saved>, Option<String>, String) {
        use pikko_syscore::snapup;
        let saved = self
            .read("list")
            .and_then(|j| snapup::parse_list(&j))
            .unwrap_or_default();
        let waiting = self
            .read("status")
            .and_then(|j| snapup::parse_status(&j))
            .and_then(|s| s.waiting().map(|p| p.id.clone()));
        let running = snapup::running_root(&self.run.cmdline());
        (saved, waiting, running)
    }
}

fn bridge_mode(m: pikko_syscore::snapup::Mode) -> UpdateMode {
    use pikko_syscore::snapup::Mode;
    match m {
        Mode::Automatic => UpdateMode::Automatic,
        Mode::TellMeFirst => UpdateMode::TellMe,
        Mode::Manual => UpdateMode::Manual,
    }
}

fn snapup_mode(m: UpdateMode) -> pikko_syscore::snapup::Mode {
    use pikko_syscore::snapup::Mode;
    match m {
        UpdateMode::Automatic => Mode::Automatic,
        UpdateMode::TellMe => Mode::TellMeFirst,
        UpdateMode::Manual => Mode::Manual,
    }
}

fn when_words(unix: u64) -> String {
    chrono::DateTime::from_timestamp(unix as i64, 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%-d %B %Y")
                .to_string()
        })
        .unwrap_or_default()
}

impl<R: Run> UpdatesPort for SnapupPort<R> {
    fn state(&self) -> UpdatesState {
        use pikko_syscore::snapup;
        let (Some(cfg), Some(st)) = (
            self.read("config").and_then(|j| snapup::parse_config(&j)),
            self.read("status").and_then(|j| snapup::parse_status(&j)),
        ) else {
            return UpdatesState::Unavailable {
                words: NO_UPDATER.to_owned(),
            };
        };
        let hour = |h: u32| NaiveTime::from_hms_opt(h.min(23), 0, 0).unwrap_or_default();
        UpdatesState::Available(UpdatesInfo {
            mode: bridge_mode(cfg.mode),
            window_from: hour(cfg.window_start_hour),
            window_to: hour(cfg.window_end_hour),
            safety: match st.safety {
                snapup::Safety::FullSnapshots => Safety::Snapshot,
                snapup::Safety::PikkoPackagesOnly => Safety::PackageHistory,
            },
            pending: st
                .waiting()
                .map(|p| UpdateItem {
                    id: p.id.clone(),
                    name: p.summary.clone(),
                    size_words: String::new(),
                    whats_new: "Ready. It's used the next time the computer starts.".to_owned(),
                })
                .into_iter()
                .collect(),
            major: None,
        })
    }

    fn set_mode(&self, m: UpdateMode) -> Result<(), String> {
        self.change(&["set-mode", snapup_mode(m).word()])
    }

    fn set_window(&self, from: NaiveTime, to: NaiveTime) -> Result<(), String> {
        let (f, t) = (from.hour().to_string(), to.hour().to_string());
        self.change(&["set-window", &f, &t])
    }

    fn history(&self) -> Vec<UpdateRecord> {
        let (saved, waiting, running) = self.saved();
        pikko_syscore::snapup::update_rows(&saved, &running, waiting.as_deref())
            .into_iter()
            .map(|r| UpdateRecord {
                id: r.id,
                name: r.name,
                when: when_words(r.created_unix),
                can_go_back: r.can_go_back,
            })
            .collect()
    }

    /// Starts the version the update was made from, then restarts once (the page asked
    /// "Go back and restart" first).
    fn rollback(&self, id: &str) -> Result<(), String> {
        let (saved, waiting, running) = self.saved();
        let target =
            pikko_syscore::snapup::go_back_target(&saved, id, &running, waiting.as_deref())
                .map_err(str::to_owned)?;
        self.change(&["rollback", &target])?;
        match self.run.run(&[SYSTEMCTL, "reboot"]) {
            (Some(0), _, _) => Ok(()),
            _ => Err(
                "The computer goes back the next time it starts. Restart it when you're ready."
                    .to_owned(),
            ),
        }
    }
}

/// "Why updates are safe here", one step each.
const SAFE_STEPS: [&str; 4] = [
    "Pikko checks that every update really comes from Pikko.",
    "Before it installs anything, Pikko keeps a way back.",
    "If something goes wrong, you can go back to before the update.",
    "Your files and apps are never touched by an update.",
];

pub struct Updates {
    port: Rc<dyn UpdatesPort>,
}

fn hour_time(h: u8) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(u32::from(h), 0, 0)
}

fn hour_of(t: NaiveTime) -> u8 {
    t.hour() as u8
}

impl Updates {
    /// Pikko OS has `pikko-snapup`; Pikko added to a plain Ubuntu does not, and Ubuntu
    /// updates that computer.
    pub fn production() -> Updates {
        if std::path::Path::new(SNAPUP_BIN).exists() {
            Updates::with_port(Rc::new(SnapupPort::new(SystemRun)))
        } else {
            Updates::with_port(Rc::new(UnavailablePort))
        }
    }

    pub fn with_port(port: Rc<dyn UpdatesPort>) -> Updates {
        Updates { port }
    }

    fn reply(&self) -> Result<Value, String> {
        let reply = match self.port.state() {
            UpdatesState::Unavailable { words } => UpdatesReply {
                available: false,
                words,
                mode: UpdateMode::Manual,
                window_from_hour: DEFAULT_FROM_HOUR as u8,
                window_to_hour: DEFAULT_TO_HOUR as u8,
                safety_kind: String::new(),
                safety_words: String::new(),
                pending: Vec::new(),
                history: Vec::new(),
                safe_steps: Vec::new(),
                major: None,
            },
            UpdatesState::Available(i) => UpdatesReply {
                available: true,
                words: String::new(),
                mode: i.mode,
                window_from_hour: hour_of(i.window_from),
                window_to_hour: hour_of(i.window_to),
                safety_kind: i.safety.kind().to_owned(),
                safety_words: i.safety.words().to_owned(),
                pending: i
                    .pending
                    .into_iter()
                    .map(|u| UpdateItemView {
                        id: u.id,
                        name: u.name,
                        size_words: u.size_words,
                        whats_new: u.whats_new,
                    })
                    .collect(),
                history: self
                    .port
                    .history()
                    .into_iter()
                    .map(|r| UpdateRecordView {
                        id: r.id,
                        name: r.name,
                        when: r.when,
                        can_go_back: r.can_go_back,
                    })
                    .collect(),
                safe_steps: SAFE_STEPS.iter().map(|s| (*s).to_owned()).collect(),
                major: i.major.map(|m| MajorUpgradeView {
                    title: m.title,
                    words: m.words,
                }),
            },
        };
        serde_json::to_value(reply).map_err(|_| FAILED.to_owned())
    }

    /// `UpdatesInfo`.
    pub fn info(&self) -> Result<Value, String> {
        self.reply()
    }

    /// `UpdatesSetMode`.
    pub fn set_mode(&self, mode: UpdateMode) -> Result<Value, String> {
        self.port.set_mode(mode)?;
        self.reply()
    }

    /// `UpdatesSetWindow`: whole hours, the start at least an hour before the
    /// end, both in the same day.
    pub fn set_window(&self, from_hour: u8, to_hour: u8) -> Result<Value, String> {
        let (Some(from), Some(to)) = (hour_time(from_hour), hour_time(to_hour)) else {
            return Err(BAD_WINDOW.to_owned());
        };
        if to_hour < from_hour.saturating_add(1) {
            return Err(BAD_WINDOW.to_owned());
        }
        self.port.set_window(from, to)?;
        self.reply()
    }

    /// `UpdatesRollback`: only an update the port's own history lists, and
    /// only one it says the system can go back from.
    pub fn rollback(&self, id: &str) -> Result<Value, String> {
        let known = self
            .port
            .history()
            .into_iter()
            .any(|r| r.id == id && r.can_go_back);
        if !known {
            return Err(NO_SUCH_UPDATE.to_owned());
        }
        self.port.rollback(id)?;
        self.reply()
    }
}

#[cfg(test)]
mod snapup_port_tests {
    use super::*;
    use std::cell::RefCell;

    const CONFIG: &str = r#"{"mode":"tell-me-first","window_start_hour":2,"window_end_hour":4,"allow_metered":false}"#;
    const STATUS: &str = r#"{"safety":"FullSnapshots","prepared":{"id":"u300","summary":"2 packages updated"},"stale":false,"words":""}"#;
    const LIST: &str = r#"[{"id":"u300","kind":"Update","created_unix":300,"kernel":"k","summary":"2 packages updated","from":"u200"},{"id":"u200","kind":"Update","created_unix":200,"kernel":"k","summary":"5 packages updated","from":"@"}]"#;

    /// Answers `pikko-snapup <verb> --json` from the texts above and every pkexec or
    /// systemctl call with `change_code`; records every argv.
    struct Fake {
        calls: RefCell<Vec<String>>,
        change_code: i32,
        change_err: &'static str,
    }

    impl Fake {
        fn new(change_code: i32, change_err: &'static str) -> Self {
            Fake {
                calls: RefCell::new(Vec::new()),
                change_code,
                change_err,
            }
        }
    }

    impl Run for &Fake {
        fn run(&self, argv: &[&str]) -> (Option<i32>, String, String) {
            self.calls.borrow_mut().push(argv.join(" "));
            match argv {
                [SNAPUP_BIN, "config", "--json"] => (Some(0), CONFIG.into(), String::new()),
                [SNAPUP_BIN, "status", "--json"] => (Some(0), STATUS.into(), String::new()),
                [SNAPUP_BIN, "list", "--json"] => (Some(0), LIST.into(), String::new()),
                [PKEXEC, ..] => (
                    Some(self.change_code),
                    String::new(),
                    self.change_err.into(),
                ),
                [SYSTEMCTL, "reboot"] => (Some(0), String::new(), String::new()),
                _ => (Some(2), String::new(), "unexpected".into()),
            }
        }
        fn cmdline(&self) -> String {
            "BOOT_IMAGE=/vmlinuz pikko.root=u200 quiet".into()
        }
    }

    fn changes(f: &Fake) -> Vec<String> {
        f.calls
            .borrow()
            .iter()
            .filter(|c| !c.contains("--json"))
            .cloned()
            .collect()
    }

    #[test]
    fn state_reads_mode_window_safety_and_the_waiting_update() {
        let f = Fake::new(0, "");
        let UpdatesState::Available(i) = SnapupPort::new(&f).state() else {
            panic!("should be available");
        };
        assert_eq!(i.mode, UpdateMode::TellMe);
        assert_eq!((i.window_from.hour(), i.window_to.hour()), (2, 4));
        assert_eq!(i.safety, Safety::Snapshot);
        assert_eq!(i.pending.len(), 1);
        assert_eq!(i.pending[0].name, "2 packages updated");
    }

    #[test]
    fn changes_go_through_pkexec_with_fixed_words() {
        let f = Fake::new(0, "");
        let p = SnapupPort::new(&f);
        p.set_mode(UpdateMode::TellMe).unwrap();
        p.set_window(hour_time(3).unwrap(), hour_time(6).unwrap())
            .unwrap();
        assert_eq!(
            changes(&f),
            [
                "/usr/bin/pkexec /usr/bin/pikko-snapup set-mode tell-me-first",
                "/usr/bin/pkexec /usr/bin/pikko-snapup set-window 3 6",
            ]
        );
    }

    #[test]
    fn a_dismissed_prompt_and_a_refusal_say_so_in_plain_words() {
        let f = Fake::new(126, "");
        assert_eq!(
            SnapupPort::new(&f).set_mode(UpdateMode::Manual),
            Err(NOT_ALLOWED.to_owned())
        );
        let f = Fake::new(
            1,
            "pikko-snapup: the window must start at least an hour before it ends\n",
        );
        assert_eq!(
            SnapupPort::new(&f).set_mode(UpdateMode::Manual),
            Err("the window must start at least an hour before it ends".to_owned())
        );
    }

    #[test]
    fn going_back_starts_the_version_before_and_restarts_once() {
        let f = Fake::new(0, "");
        let p = SnapupPort::new(&f);
        let h = p.history();
        assert_eq!(h.len(), 2);
        assert!(!h[0].can_go_back, "u300 is still waiting");
        assert!(h[1].can_go_back, "u200 is running and was made from @");
        p.rollback("u200").unwrap();
        assert_eq!(
            changes(&f),
            [
                "/usr/bin/pkexec /usr/bin/pikko-snapup rollback @",
                "/usr/bin/systemctl reboot"
            ]
        );
    }

    #[test]
    fn the_page_refuses_an_update_the_history_does_not_offer() {
        // The page holds a 'static port; leaking the fake is fine in a test.
        let f: &'static Fake = Box::leak(Box::new(Fake::new(0, "")));
        let u = Updates::with_port(Rc::new(SnapupPort::new(f)));
        assert_eq!(u.rollback("u300").unwrap_err(), NO_SUCH_UPDATE);
        assert!(changes(f).is_empty(), "nothing ran");
    }
}
