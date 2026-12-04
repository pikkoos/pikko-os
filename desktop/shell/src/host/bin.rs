//! The Bin's side of the host (design 9.2.2): the purge pass (at start and
//! daily) and opening the Bin, which lives in Files (the Bin window is
//! gone). The file work itself is [`pikko_shell_core::bin`]'s, run off the
//! main loop; the list, Restore, Empty Bin and "Moved by Pikko" are Files'
//! own calls over the same `bin.rs`.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use pikko_shell_core::bin::{self, DAY, Journal, TrashDir};

use super::Host;
use crate::services::apps;

/// `$XDG_STATE_HOME` (`~/.local/state` by default).
pub fn state_home() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
}

/// The user's trash folders, as Files lists them and the Bin icon counts
/// them: the home trash, and `.Trash-$UID` at the top of each mounted drive
/// GIO lists (each checked by `bin::user_trash_dirs`). The shared
/// `.Trash/$UID` form is in neither.
pub fn trash_dirs() -> Vec<TrashDir> {
    let mounts: Vec<PathBuf> = gio::VolumeMonitor::get()
        .mounts()
        .iter()
        .filter_map(|m| m.root().path())
        .collect();
    bin::user_trash_dirs(&glib::user_data_dir().join("Trash"), &mounts)
}

/// How many items Files' Bin lists (off the main loop).
pub async fn item_count() -> u64 {
    let dirs = trash_dirs();
    gio::spawn_blocking(move || bin::list(&dirs).len() as u64)
        .await
        .unwrap_or(0)
}

/// Pikko's journal of items being removed.
fn journal() -> Journal {
    Journal::in_state(&state_home())
}

/// Whether systemd says the clock is synchronised.
fn clock_synced() -> bool {
    std::path::Path::new(bin::TIME_SYNCED_FILE).exists()
}

/// When Pikko first started, while the clock is trusted (`None`: purging
/// is held, and no item says when it goes).
fn trusted_first_start(now: SystemTime) -> Option<SystemTime> {
    let synced = clock_synced();
    if !bin::clock_trusted(now, synced) {
        return None;
    }
    bin::first_start(&state_home(), now, synced)
}

impl Host {
    /// The purge pass now, then once a day.
    pub fn start_bin_purge(self: &Rc<Self>) {
        self.bin_purge();
        let host = Rc::downgrade(self);
        let every = u32::try_from(DAY).unwrap_or(u32::MAX);
        glib::timeout_add_seconds_local(every, move || match host.upgrade() {
            Some(host) => {
                host.bin_purge();
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
    }

    /// Deletes for good the items binned since Pikko first started and more
    /// than 30 days ago (see `pikko_shell_core::bin`), off the main loop.
    /// Held until the clock is trusted (the daily pass tries again).
    fn bin_purge(self: &Rc<Self>) {
        let dirs = trash_dirs();
        glib::MainContext::default().spawn_local(async move {
            let gone = gio::spawn_blocking(move || {
                let now = SystemTime::now();
                match trusted_first_start(now) {
                    Some(first) => bin::purge(&dirs, first, now, &journal()),
                    None => {
                        eprintln!("pikko-shell: the clock isn't trusted yet; the Bin isn't purged");
                        0
                    }
                }
            })
            .await
            .unwrap_or(0);
            if gone > 0 {
                eprintln!("pikko-shell: {gone} item(s) older than 30 days left the Bin");
            }
        });
    }

    /// Opens the Bin: Files' **Bin** desktop action
    /// (`pikko-app files --place bin`). Files has the question for Empty
    /// Bin; this never deletes anything.
    pub fn open_bin_window(self: &Rc<Self>) {
        glib::MainContext::default().spawn_local(async move {
            if let Err(e) = apps::launch_action("org.pikkoos.Files.desktop", "Bin").await {
                eprintln!("pikko-shell: the Bin didn't open: {e:?}");
            }
        });
        self.open.borrow_mut().push(OpenSurface {
            surface: Surface::BinWindow,
            window,
            view: Some(view.clone()),
            native: None,
        });
        view.load_uri(&uri);
    }

    /// Lists the Bin again for the Bin window: its items with fresh tokens
    /// and "Moved by Pikko" from agentd's history (empty while agentd is
    /// down). Sent as `Event::Bin` and given back as the reply.
    pub(super) async fn bin_refresh(self: &Rc<Self>) -> Result<Value, String> {
        let dirs = trash_dirs();
        let listed = dirs.clone();
        let (entries, first) = gio::spawn_blocking(move || {
            let now = SystemTime::now();
            (bin::list(&listed), trusted_first_start(now))
        })
        .await
        .map_err(|_| NOT_LISTED.to_owned())?;
        let history = match self.agent_request(Request::History).await {
            Ok(Response::History(items)) => items,
            _ => Vec::new(),
        };
        let moved = bin::moved_by_pikko(&history, unix_now());
        let (items, tokens) =
            BinTokens::issue(dirs, entries, &glib::home_dir(), first, SystemTime::now());
        {
            let mut st = self.bin.borrow_mut();
            st.tokens = tokens;
            st.moved = moved.iter().map(|m| m.change_id).collect();
        }
        let ev = Event::Bin { items, moved };
        self.emit_to(Surface::BinWindow, &ev);
        match ev {
            Event::Bin { items, moved } => Ok(json!({ "items": items, "moved": moved })),
            _ => Ok(json!(true)),
        }
    }

    /// The Bin's calls, from the Bin window only.
    pub(super) async fn bin_call(
        self: &Rc<Self>,
        surface: Surface,
        call: Call,
    ) -> Result<Value, String> {
        if surface != Surface::BinWindow {
            return Err(ONLY_IN_BIN_WINDOW.to_owned());
        }
        match call {
            // Listed again (Keep them, Esc): any question asked is over.
            Call::BinList => {
                self.bin.borrow_mut().ask = None;
                self.bin_refresh().await
            }
            Call::BinRestore { token } => self.bin_restore(&token).await,
            Call::BinEmptyRequest => self.bin_empty_request().await,
            Call::BinEmptyConfirm => self.bin_empty_confirm().await,
            _ => Err(ONLY_IN_BIN_WINDOW.to_owned()),
        }
    }

    async fn bin_restore(self: &Rc<Self>, token: &str) -> Result<Value, String> {
        let (dir, name) = self
            .bin
            .borrow()
            .tokens
            .resolve(token)
            .map(|(d, n)| (d.clone(), n.to_os_string()))
            .ok_or(NOT_LISTED)?;
        let home = glib::home_dir();
        let r = gio::spawn_blocking(move || bin::restore(&dir, &name, &home))
            .await
            .map_err(|_| bin::CANT_RESTORE.to_owned())?;
        r.map_err(str::to_owned)?;
        let _ = self.bin_refresh().await;
        Ok(json!(true))
    }

    /// Empty Bin's question: what is in the Bin now, counted and kept.
    async fn bin_empty_request(self: &Rc<Self>) -> Result<Value, String> {
        let dirs = trash_dirs();
        let ask = gio::spawn_blocking(move || EmptyAsk::of(&dirs))
            .await
            .map_err(|_| NOT_EMPTIED.to_owned())?;
        let count = ask.count();
        if count == 0 {
            self.bin.borrow_mut().ask = None;
            return Err(ALREADY_EMPTY.to_owned());
        }
        self.bin.borrow_mut().ask = Some((Instant::now(), ask));
        serde_json::to_value(BinEmptyAsk {
            count: u32::try_from(count).unwrap_or(u32::MAX),
        })
        .map_err(|e| e.to_string())
    }

    /// Delete forever: once per question, never before the question's
    /// buttons arm, never for a question out of date. Exactly the items
    /// asked about go; the reply is how many.
    async fn bin_empty_confirm(self: &Rc<Self>) -> Result<Value, String> {
        let (asked, ask) = self.bin.borrow_mut().ask.take().ok_or(ASK_FIRST)?;
        let waited = asked.elapsed();
        if waited < ARMED_AFTER || waited > ASK_VALID {
            return Err(ASK_AGAIN.to_owned());
        }
        let gone = gio::spawn_blocking(move || ask.delete(&journal()))
            .await
            .map_err(|_| NOT_EMPTIED.to_owned())?;
        let _ = self.bin_refresh().await;
        Ok(json!(gone))
    }

    /// Put back: agentd's undo of `change_id`, only for a change the latest
    /// Bin list showed, once (again only when agentd wasn't running to
    /// answer). agentd's answer is the reply (a card).
    pub(super) async fn bin_put_back(self: &Rc<Self>, change_id: Uuid) -> Result<Value, String> {
        {
            let mut st = self.bin.borrow_mut();
            if !st.moved.contains(&change_id) {
                return Err(NOT_MOVED.to_owned());
            }
            if !st.undone.insert(change_id) {
                return Err(ALREADY_PUT_BACK.to_owned());
            }
        }
        let job = self
            .assistant
            .borrow()
            .as_ref()
            .map(|a| a.undo(change_id, false));
        let r = match job {
            Some(job) => job.await,
            None => Err(AgentDown),
        };
        // A question (putting it back asks first) is answered on the dock,
        // where approvals are, and only there: it waits in the dock's queue
        // (offered there, so the dock may answer it) and the Bin page says
        // so. Anything else is the reply.
        let answer = self.dock_agent.borrow_mut().chat(r);
        if let Some(question) = answer.queue {
            self.card_to_dock(Event::AgentCardQueued(question));
        }
        let card = answer.reply;
        // agentd wasn't there to answer: Put back may be tried again.
        if matches!(card, AgentCard::AssistantOff { .. }) {
            self.bin.borrow_mut().undone.remove(&change_id);
        }
        let _ = self.bin_refresh().await;
        serde_json::to_value(card).map_err(|e| e.to_string())
    }

    /// An agent call the Bin window may not make.
    pub(super) fn bin_agent_refused() -> String {
        NOT_FROM_BIN.to_owned()
    }
}
