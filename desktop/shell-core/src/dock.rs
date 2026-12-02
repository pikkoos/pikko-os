//! The dock's pure logic (GTK-free, tested on any host):
//!
//! - which apps it shows: pinned apps that are installed, with their open
//!   windows, then running apps that aren't pinned ([`dock_apps`]);
//! - the card for each of agentd's answers ([`card_for`]), with agentd's
//!   words and lists made plain but kept whole;
//! - [`DockAgent`]: one approve or decline per approval card (and only for
//!   cards the host put on the dock) and one undo per change, whatever the
//!   page sends; which ask is newest, so a late answer never replaces a
//!   newer one; and whether a card's change is still the latest one
//!   reported (P4: an old agentd can only undo its latest).
//!
//! Window titles and app ids are outside text: they reach the dock only
//! through [`plain_text`] and are never sent to agentd.

use std::collections::HashSet;

use pikko_bridge::{AgentCard, DEFAULT_APPROVE_LABEL, DockApp};
use pikko_ipc::Response;
use uuid::Uuid;

use crate::agent::{AgentDown, AgentSignal, UNREADABLE_REPLY};
use crate::appmatch::{AppEntry, match_app};
use crate::menubar::{MAX_APP_NAME, MAX_DETAIL, cut_graphemes, plain_text};
use crate::toplevel::Toplevel;

/// The height the dock reserves along the bottom of the main screen
/// (its exclusive zone), in logical pixels.
pub const DOCK_HEIGHT: u32 = 96;

/// `org.pikkoos.shell pinned-apps` by default. Ids that aren't installed
/// are skipped (Firefox is one or the other of the first two).
pub const DEFAULT_PINNED: [&str; 4] = [
    "firefox_firefox.desktop",
    "firefox.desktop",
    "org.gnome.Nautilus.desktop",
    "org.gnome.Ptyxis.desktop",
];

/// A card's message (graphemes).
pub const MAX_CARD_MESSAGE: usize = 2000;
/// An approval card's summary and each item of its lists (graphemes).
pub const MAX_CARD_ITEM: usize = 500;
/// The approve button's text (graphemes).
pub const MAX_APPROVE_LABEL: usize = 60;
/// How many windows' details an app's hover lists.
const MAX_DETAIL_LINES: usize = 3;

/// The words when a page answers an approval card a second time.
pub const ALREADY_ANSWERED: &str = "You already answered this.";
/// The words when a page asks to undo a change a second time.
pub const ALREADY_UNDONE: &str = "That's already being put back.";

/// The dock's apps: `(pinned, running)`.
///
/// - `pinned`: the user's list, in order, each id once, only ids in
///   `launchable` (installed entries that may be shown); each with its
///   open windows.
/// - `running`: windows of apps that aren't pinned, grouped by app, in the
///   order their first window opened. A window is named after its
///   installed app (`apps`, as [`match_app`] finds it), else its app id's
///   last part, never its title; `desktop_id` is set only when that app is
///   in `launchable`.
pub fn dock_apps(
    pinned: &[String],
    apps: &[AppEntry],
    launchable: &[String],
    windows: &[Toplevel],
) -> (Vec<DockApp>, Vec<DockApp>) {
    let can_launch = |id: &str| launchable.iter().any(|l| l == id);
    let name_of = |id: &str| {
        apps.iter()
            .find(|a| a.id == id)
            .map(|a| plain_text(&a.name, MAX_APP_NAME))
            .filter(|n| !n.is_empty())
    };

    let mut pins: Vec<Group> = Vec::new();
    for id in pinned {
        if !can_launch(id) || pins.iter().any(|g| g.key == Key::App(id.clone())) {
            continue;
        }
        let Some(name) = name_of(id) else { continue };
        pins.push(Group::new(Key::App(id.clone()), name, Some(id.clone())));
    }

    let mut running: Vec<Group> = Vec::new();
    for w in windows {
        let app_id = w.app_id.trim();
        let matched = match_app(app_id, apps);
        let key = match &matched {
            Some(id) => Key::App(id.clone()),
            None => Key::Raw(app_id.to_owned()),
        };
        if let Some(g) = pins.iter_mut().find(|g| g.key == key) {
            g.add(w);
            continue;
        }
        if let Some(g) = running.iter_mut().find(|g| g.key == key) {
            g.add(w);
            continue;
        }
        let name = matched
            .as_deref()
            .and_then(name_of)
            .unwrap_or_else(|| fallback_name(app_id));
        let launch = matched.filter(|id| can_launch(id));
        let mut g = Group::new(key, name, launch);
        g.add(w);
        running.push(g);
    }

    (
        pins.into_iter().map(Group::into_app).collect(),
        running.into_iter().map(Group::into_app).collect(),
    )
}

/// A window's name when no installed app matches: its app id's last
/// dotted part ("org.example.TestApp" → "TestApp").
pub(crate) fn fallback_name(app_id: &str) -> String {
    let last = app_id.rsplit('.').next().unwrap_or_default();
    let name = plain_text(last, MAX_APP_NAME);
    if name.is_empty() {
        "Window".to_owned()
    } else {
        name
    }
}

/// What a window's line in its app's hover says: its real app id and title.
fn window_detail(w: &Toplevel) -> Option<String> {
    let id = plain_text(&w.app_id, MAX_DETAIL);
    let title = plain_text(&w.title, MAX_DETAIL);
    let line = match (id.is_empty(), title.is_empty()) {
        (true, true) => return None,
        (false, true) => id,
        (true, false) => title,
        (false, false) => format!("{id} · {title}"),
    };
    Some(plain_text(&line, MAX_DETAIL))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Key {
    /// An installed app, by desktop id.
    App(String),
    /// Windows no installed app matches, by their app id.
    Raw(String),
}

struct Group {
    key: Key,
    name: String,
    desktop_id: Option<String>,
    windows: Vec<u32>,
    active: Option<u32>,
    details: Vec<String>,
}

impl Group {
    fn new(key: Key, name: String, desktop_id: Option<String>) -> Group {
        Group {
            key,
            name,
            desktop_id,
            windows: Vec::new(),
            active: None,
            details: Vec::new(),
        }
    }

    fn add(&mut self, w: &Toplevel) {
        self.windows.push(w.id);
        if w.activated {
            self.active = Some(w.id);
        }
        if let Some(d) = window_detail(w) {
            self.details.push(d);
        }
    }

    fn into_app(self) -> DockApp {
        let more = self.details.len().saturating_sub(MAX_DETAIL_LINES);
        let mut lines: Vec<String> = self.details.into_iter().take(MAX_DETAIL_LINES).collect();
        if more > 0 {
            lines.push(format!("and {more} more"));
        }
        DockApp {
            desktop_id: self.desktop_id,
            name: self.name,
            detail: (!lines.is_empty()).then(|| lines.join("\n")),
            windows: self.windows,
            active_window: self.active,
        }
    }
}

/// The transient scope an app the dock starts runs in:
/// `app-pikko-<id>-<rand>.scope`, `<id>` being the desktop id without
/// `.desktop`, with `-` and every character systemd doesn't allow in a
/// unit name written as `\xNN`; `<rand>` 8 hex digits.
pub fn app_scope_name(desktop_id: &str, rand: u32) -> String {
    let id = desktop_id.strip_suffix(".desktop").unwrap_or(desktop_id);
    let mut escaped = String::new();
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':') {
            escaped.push(char::from(b));
        } else {
            escaped.push_str(&format!("\\x{b:02x}"));
        }
    }
    format!("app-pikko-{escaped}-{rand:08x}.scope")
}

/// agentd's words as a card shows them: each line made plain
/// ([`plain_text`]: no control or bidi characters), line breaks kept,
/// white space around trimmed, and cut with "…" after `max` graphemes.
pub fn card_text(s: &str, max: usize) -> String {
    let lines: Vec<String> = s.split('\n').map(|l| plain_text(l, usize::MAX)).collect();
    cut_graphemes(lines.join("\n").trim(), max)
}

/// The card for an answer to an ask, an approve or an undo. agentd's lists
/// are kept whole and in order (asks-first shows exactly what changes);
/// only each item's text is made plain.
pub fn card_for(r: Result<Response, AgentDown>) -> AgentCard {
    let item = |s: &String| card_text(s, MAX_CARD_ITEM);
    match r {
        Err(AgentDown) => AgentCard::AssistantOff { safe_mode: None },
        Ok(Response::Done {
            message,
            place,
            change_id,
        }) => AgentCard::Done {
            message: card_text(&message, MAX_CARD_MESSAGE),
            place,
            change_id,
        },
        Ok(Response::NeedsApproval {
            id,
            summary,
            details,
            not_run,
            approve_label,
            place,
        }) => {
            let label = approve_label
                .map(|l| plain_text(&l, MAX_APPROVE_LABEL))
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| DEFAULT_APPROVE_LABEL.to_owned());
            AgentCard::NeedsApproval {
                id,
                summary: card_text(&summary, MAX_CARD_ITEM),
                details: details.iter().map(item).collect(),
                not_run: not_run.iter().map(item).collect(),
                approve_label: label,
                place,
            }
        }
        Ok(Response::Refused { message, .. }) => AgentCard::Refused {
            message: card_text(&message, MAX_CARD_MESSAGE),
        },
        Ok(Response::Error { message }) => AgentCard::Error {
            message: card_text(&message, MAX_CARD_MESSAGE),
        },
        Ok(_) => AgentCard::Error {
            message: UNREADABLE_REPLY.to_owned(),
        },
    }
}

/// The dock's side of agentd: what was put on the dock, what was answered.
///
/// Only the user's asks are a sequence: every ask ([`begin`]) gets a
/// number, only the newest one's answer is shown ([`finish`]), and its
/// `Working` lines only until then ([`show_working`]). Nothing else touches
/// that sequence: an approve's or an undo's answer is the answer to the
/// card clicked ([`settle`]), a decline has none, and agentd's own cards
/// (pushed approvals, safe mode, an agentd too old) come on their own
/// ([`on_signal`]); the dock queues them, so no card is ever lost.
///
/// [`begin`]: DockAgent::begin
/// [`finish`]: DockAgent::finish
/// [`show_working`]: DockAgent::show_working
/// [`settle`]: DockAgent::settle
/// [`on_signal`]: DockAgent::on_signal
#[derive(Debug, Default)]
pub struct DockAgent {
    seq: u64,
    settled: bool,
    /// Approval ids put on the dock (an ask's answer, an approve's answer,
    /// or pushed by agentd): the only ones the dock may answer.
    offered: HashSet<Uuid>,
    /// Approval ids already approved or declined from this shell.
    answered: HashSet<Uuid>,
    /// Change ids an undo was already sent for.
    undone: HashSet<Uuid>,
    /// The latest change agentd reported (a `Done` with a change id, or a
    /// `Changed` event).
    latest_change: Option<Uuid>,
    safe_mode: Option<String>,
    too_old: bool,
}

/// [`DockAgent::chat`]'s answer: the chat's card, and the card the dock
/// queues (an approval), if any.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatAnswer {
    pub reply: AgentCard,
    pub queue: Option<AgentCard>,
}

/// The words when an approval that was never on the dock is answered.
pub const NOT_OFFERED: &str = "That question isn't on the dock.";

impl DockAgent {
    pub fn new() -> Self {
        DockAgent::default()
    }

    /// A new ask: its answer replaces the answer to any older ask.
    pub fn begin(&mut self) -> u64 {
        self.seq += 1;
        self.settled = false;
        self.seq
    }

    /// Whether a `Working` line of ask `seq` may be shown: it is the newest
    /// ask and has no answer yet.
    pub fn show_working(&self, seq: u64) -> bool {
        seq == self.seq && !self.settled
    }

    /// Ask `seq` ended: its card, or `None` when a newer ask started since
    /// (or it already ended). What it says is noted either way.
    pub fn finish(&mut self, seq: u64, r: Result<Response, AgentDown>) -> Option<AgentCard> {
        self.note_change(&r);
        if seq != self.seq || self.settled {
            // Never shown, so its question (if any) is never on the dock.
            return None;
        }
        self.settled = true;
        Some(self.settle(r))
    }

    fn note_change(&mut self, r: &Result<Response, AgentDown>) {
        if let Ok(Response::Done {
            change_id: Some(c), ..
        }) = r
        {
            self.latest_change = Some(*c);
        }
    }

    /// The card for an approve's or an undo's answer, noting a change it
    /// made (the latest one) or a new question it asks (now on the dock).
    pub fn settle(&mut self, r: Result<Response, AgentDown>) -> AgentCard {
        self.note_change(&r);
        let card = card_for(r);
        if let AgentCard::NeedsApproval { id, .. } = &card {
            self.offered.insert(*id);
        }
        card
    }

    fn answer(&mut self, id: Uuid) -> Result<(), &'static str> {
        if !self.offered.contains(&id) {
            return Err(NOT_OFFERED);
        }
        if !self.answered.insert(id) {
            return Err(ALREADY_ANSWERED);
        }
        Ok(())
    }

    /// Approve approval `id`: allowed once per id, ever (a double-click,
    /// Enter twice, Approve then Not now), and only for one on the dock.
    pub fn approve(&mut self, id: Uuid) -> Result<(), &'static str> {
        self.answer(id)
    }

    /// Decline approval `id` (Not now, Esc): as for [`approve`](Self::approve).
    pub fn decline(&mut self, id: Uuid) -> Result<(), &'static str> {
        self.answer(id)
    }

    /// Undo `change_id`: allowed once per change, ever. `Ok` says whether
    /// the change is still the latest one reported (for an agentd too old
    /// to undo by id).
    pub fn undo(&mut self, change_id: Uuid) -> Result<bool, &'static str> {
        if !self.undone.insert(change_id) {
            return Err(ALREADY_UNDONE);
        }
        Ok(self.latest_change == Some(change_id))
    }

    /// The answer to an ask from the command bar's AI chat: the card for
    /// the chat, and the card to queue on the dock when it asks first
    /// (approvals are answered on the dock only). It goes through the
    /// queue, like agentd's own cards, never in front of or in place of the
    /// dock's own card, and never touches the dock's asks' sequence: an ask
    /// running on the dock still shows its answer, and an older one never
    /// does. What it says is noted (the latest change; the approval offered).
    pub fn chat(&mut self, r: Result<Response, AgentDown>) -> ChatAnswer {
        let reply = self.settle(r);
        let queue = matches!(reply, AgentCard::NeedsApproval { .. }).then(|| reply.clone());
        ChatAnswer { reply, queue }
    }

    /// What agentd's event stream means for the dock: a card of agentd's
    /// own to queue (a pushed approval; safe mode or an agentd too old,
    /// each said once when it starts), or `None`. `Changed` events keep the
    /// latest change. Never touches the asks' sequence.
    pub fn on_signal(&mut self, s: &AgentSignal) -> Option<AgentCard> {
        match s {
            AgentSignal::Up(info) => {
                self.too_old = false;
                let was = std::mem::replace(&mut self.safe_mode, info.safe_mode.clone());
                match (&info.safe_mode, was) {
                    (Some(msg), None) => Some(AgentCard::AssistantOff {
                        safe_mode: Some(card_text(msg, MAX_CARD_MESSAGE)),
                    }),
                    _ => None,
                }
            }
            AgentSignal::Down => None,
            AgentSignal::TooOld => {
                if std::mem::replace(&mut self.too_old, true) {
                    None
                } else {
                    Some(AgentCard::AssistantTooOld)
                }
            }
            AgentSignal::Event(Response::Changed {
                change_id: Some(c), ..
            }) => {
                self.latest_change = Some(*c);
                None
            }
            AgentSignal::Event(r @ Response::NeedsApproval { .. }) => {
                Some(self.settle(Ok(r.clone())))
            }
            AgentSignal::Event(_) => None,
        }
    }
}
