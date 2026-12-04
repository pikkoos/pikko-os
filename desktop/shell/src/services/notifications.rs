//! The shell's `org.freedesktop.Notifications` server (spec 1.2) at
//! `/org/freedesktop/Notifications`, on the session bus, served by GIO on
//! the main loop. Apps' notifications go into the in-memory
//! [`NotificationStore`] (never saved, never sent to agentd); its closings
//! go back out as `NotificationClosed(id, reason)`, and actions the user
//! picks as `ActionInvoked(id, key)`.
//!
//! - `GetCapabilities` is exactly `actions`, `body`, `persistence`: no
//!   `body-markup`, `body-hyperlinks` or `body-images`, so apps send plain
//!   text, and anything that looks like markup is shown as those
//!   characters. `app_icon` and every hint but `desktop-entry` are ignored
//!   (no image is ever read or loaded).
//! - Outside text is made plain and short by the store; here it is only
//!   bounded before it is copied ([`MAX_TEXT_BYTES`], [`MAX_ACTION_PAIRS`]).
//! - Holds: Focus (GSettings `focus`, followed by the host) and the lock:
//!   the lock service's own hold ([`Server::lock_service_hold`]) and
//!   logind's `LockedHint` on this session ([`logind::watch_locked`]),
//!   which can add a hold but never clear the lock service's
//!   ([`LockedHold`]).
//!
//! Every change is reported to the host ([`Server::on_change`]), which
//! draws the banners and the history panel from [`Server::banners`] and
//! [`Server::history`] (plain text only) and sends the user's dismissals
//! and actions back through [`Server::dismiss`] and [`Server::invoke`].

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use pikko_bridge::Event;
use pikko_shell_core::lock::LockedHold;
use pikko_shell_core::notify::{
    CloseReason, HoldReason, Incoming, NotificationStore, banners_event, history_event,
};

use crate::services::logind;

pub const NAME: &str = "org.freedesktop.Notifications";
pub const PATH: &str = "/org/freedesktop/Notifications";
pub const INTERFACE: &str = "org.freedesktop.Notifications";
/// What Pikko supports, exactly.
pub const CAPABILITIES: [&str; 3] = ["actions", "body", "persistence"];
/// `GetServerInformation`: name, vendor, version, spec version.
pub const SERVER_NAME: &str = "Pikko";
pub const VENDOR: &str = "Pikko OS";
pub const SPEC_VERSION: &str = "1.2";
/// Each string is cut to this many bytes (on a character boundary) before
/// it is copied: far more than the store keeps, so its "…" still shows.
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
/// Action pairs read from `Notify`; the store keeps fewer.
pub const MAX_ACTION_PAIRS: usize = 16;

const XML: &str = r#"<node>
  <interface name="org.freedesktop.Notifications">
    <method name="GetCapabilities">
      <arg name="capabilities" type="as" direction="out"/>
    </method>
    <method name="Notify">
      <arg name="app_name" type="s" direction="in"/>
      <arg name="replaces_id" type="u" direction="in"/>
      <arg name="app_icon" type="s" direction="in"/>
      <arg name="summary" type="s" direction="in"/>
      <arg name="body" type="s" direction="in"/>
      <arg name="actions" type="as" direction="in"/>
      <arg name="hints" type="a{sv}" direction="in"/>
      <arg name="expire_timeout" type="i" direction="in"/>
      <arg name="id" type="u" direction="out"/>
    </method>
    <method name="CloseNotification">
      <arg name="id" type="u" direction="in"/>
    </method>
    <method name="GetServerInformation">
      <arg name="name" type="s" direction="out"/>
      <arg name="vendor" type="s" direction="out"/>
      <arg name="version" type="s" direction="out"/>
      <arg name="spec_version" type="s" direction="out"/>
    </method>
    <signal name="NotificationClosed">
      <arg name="id" type="u"/>
      <arg name="reason" type="u"/>
    </signal>
    <signal name="ActionInvoked">
      <arg name="id" type="u"/>
      <arg name="action_key" type="s"/>
    </signal>
  </interface>
</node>"#;

/// What the host does after each change (draws banners and history).
type OnChange = Box<dyn Fn()>;
/// What the shell does when the user picks an action on one of its own
/// notifications (the action's key).
type OnAction = Rc<dyn Fn(&str)>;

/// The server: the store, the bus connection its signals go out on, the
/// timer for the store's next deadline, and who to tell about changes.
#[derive(Default)]
pub struct Server {
    store: RefCell<NotificationStore>,
    conn: RefCell<Option<gio::DBusConnection>>,
    timer: RefCell<Option<glib::SourceId>>,
    on_change: RefCell<Option<OnChange>>,
    /// The shell's own notifications (a saved screenshot) and what their
    /// actions do; forgotten when they close.
    own: RefCell<std::collections::HashMap<u32, OnAction>>,
    /// Who holds notifications for the lock.
    locked: RefCell<LockedHold>,
}

impl Server {
    pub fn new() -> Rc<Server> {
        Rc::new(Server::default())
    }

    /// Serves the interface on `conn` and takes the name (replacing a
    /// server that allows it), then follows logind's lock state.
    pub fn start(self: &Rc<Self>, conn: &gio::DBusConnection) -> Result<(), glib::Error> {
        let node = gio::DBusNodeInfo::for_xml(XML)?;
        let iface = node
            .lookup_interface(INTERFACE)
            .expect("the interface is in XML");
        let server = Rc::downgrade(self);
        // GDBus checks each call's arguments against the XML first.
        conn.register_object(PATH, &iface)
            .method_call(move |_, _, _, _, method, params, invocation| {
                let Some(server) = server.upgrade() else {
                    invocation.return_dbus_error(
                        "org.freedesktop.DBus.Error.Failed",
                        "the shell is stopping",
                    );
                    return;
                };
                match method {
                    "GetCapabilities" => {
                        invocation.return_value(Some(&(CAPABILITIES.to_vec(),).to_variant()));
                    }
                    "GetServerInformation" => invocation.return_value(Some(
                        &(SERVER_NAME, VENDOR, env!("CARGO_PKG_VERSION"), SPEC_VERSION)
                            .to_variant(),
                    )),
                    "Notify" => {
                        let id = server.notify(incoming(&params));
                        invocation.return_value(Some(&(id,).to_variant()));
                    }
                    "CloseNotification" => {
                        let id = params.child_value(0).get::<u32>().unwrap_or(0);
                        server.close(id, CloseReason::ClosedByCall);
                        invocation.return_value(None);
                    }
                    _ => invocation.return_dbus_error(
                        "org.freedesktop.DBus.Error.UnknownMethod",
                        &format!("no method {method}"),
                    ),
                }
            })
            .build()?;
        *self.conn.borrow_mut() = Some(conn.clone());
        gio::bus_own_name_on_connection(
            conn,
            NAME,
            gio::BusNameOwnerFlags::REPLACE,
            |_, _| {},
            |_, name| eprintln!("pikko-shell: another notification server has {name}"),
        );

        let server = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            logind::watch_locked(|locked| {
                let Some(server) = server.upgrade() else {
                    return false;
                };
                let held = server.locked.borrow_mut().hint(locked);
                server.set_hold(HoldReason::Locked, held);
                true
            })
            .await;
        });
        Ok(())
    }

    /// A notification arrived: stored, and its id returned.
    pub fn notify(self: &Rc<Self>, n: Incoming) -> u32 {
        let id = self.store.borrow_mut().notify(n, Instant::now());
        self.changed();
        id
    }

    /// One of the shell's own notifications: its actions run `on_action`
    /// in the shell (no `ActionInvoked` goes out for it).
    pub fn notify_own(self: &Rc<Self>, n: Incoming, on_action: impl Fn(&str) + 'static) -> u32 {
        let id = self.store.borrow_mut().notify(n, Instant::now());
        self.own.borrow_mut().insert(id, Rc::new(on_action));
        self.changed();
        id
    }

    /// Closes `id` (nothing if it isn't open).
    pub fn close(self: &Rc<Self>, id: u32, reason: CloseReason) {
        self.store.borrow_mut().close(id, reason);
        self.changed();
    }

    /// `f` runs after every change (a notification arrives, closes, leaves
    /// the screen or is held). It must not call back into the server's
    /// changing methods; reading ([`banners`](Self::banners),
    /// [`history`](Self::history)) is fine.
    pub fn on_change(&self, f: impl Fn() + 'static) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    /// The banners on screen, as the `banners` event.
    pub fn banners(&self) -> Event {
        banners_event(&self.store.borrow())
    }

    /// Every notification in memory, as the `history` event.
    pub fn history(&self) -> Event {
        history_event(&self.store.borrow())
    }

    /// Whether any banner is on screen.
    pub fn has_banners(&self) -> bool {
        !self.store.borrow().banners().is_empty()
    }

    /// The user dismissed `id`.
    pub fn dismiss(self: &Rc<Self>, id: u32) {
        self.close(id, CloseReason::Dismissed);
    }

    /// The history panel's Clear all: every notification is dismissed.
    pub fn clear_all(self: &Rc<Self>) {
        self.store.borrow_mut().clear_all();
        self.changed();
    }

    /// The user picked the action `key` of `id`: `ActionInvoked(id, key)`
    /// (or, for the shell's own, what it does), then it is dismissed. False
    /// (nothing sent or done) unless `id` is open and has that action.
    pub fn invoke(self: &Rc<Self>, id: u32, key: &str) -> bool {
        if !self.store.borrow().has_action(id, key) {
            return false;
        }
        let own = self.own.borrow().get(&id).cloned();
        match own {
            Some(f) => f(key),
            None => self.emit("ActionInvoked", &(id, key).to_variant()),
        }
        self.dismiss(id);
        true
    }

    /// Turns a hold on or off.
    pub fn set_hold(self: &Rc<Self>, reason: HoldReason, on: bool) {
        self.store.borrow_mut().set_hold(reason, on);
        self.changed();
    }

    /// Whether the hold `reason` is on.
    pub fn holding(&self, reason: HoldReason) -> bool {
        self.store.borrow().holding(reason)
    }

    /// The lock service holds notifications (from before swaylock starts
    /// until the user unlocks) or lets go. Only it clears its own hold:
    /// logind's `LockedHint` going false doesn't.
    pub fn lock_service_hold(self: &Rc<Self>, on: bool) {
        let held = self.locked.borrow_mut().service(on);
        self.set_hold(HoldReason::Locked, held);
    }

    /// Banners on screen, notifications held, and notifications in
    /// memory (test hooks).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn counts(&self) -> (u32, u32, u32) {
        let store = self.store.borrow();
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let all = store.history().iter().map(|(_, items)| items.len()).sum();
        (count(store.banners().len()), store.held(), count(all))
    }

    /// Brings the store up to now, sends its closings, and sets the timer
    /// for its next deadline.
    fn changed(self: &Rc<Self>) {
        let now = Instant::now();
        let (closed, next) = {
            let mut store = self.store.borrow_mut();
            let closed = store.tick(now);
            (closed, store.next_deadline())
        };
        for (id, reason) in closed {
            self.own.borrow_mut().remove(&id);
            self.emit("NotificationClosed", &(id, reason.code()).to_variant());
        }
        if let Some(source) = self.timer.borrow_mut().take() {
            source.remove();
        }
        if let Some(at) = next {
            let server = Rc::downgrade(self);
            let source =
                glib::timeout_add_local_once(at.saturating_duration_since(now), move || {
                    if let Some(server) = server.upgrade() {
                        // This source is done; don't remove it again.
                        server.timer.borrow_mut().take();
                        server.changed();
                    }
                });
            *self.timer.borrow_mut() = Some(source);
        }
        // Last: the host may take a while (opening the banners' view).
        if let Some(f) = self.on_change.borrow().as_ref() {
            f();
        }
    }

    fn emit(&self, signal: &str, args: &glib::Variant) {
        if let Some(conn) = self.conn.borrow().as_ref()
            && let Err(e) = conn.emit_signal(None, PATH, INTERFACE, signal, Some(args))
        {
            eprintln!("pikko-shell: {signal} not sent: {e}");
        }
    }
}

/// `Notify`'s arguments (GDBus has checked them against the XML).
fn incoming(params: &glib::Variant) -> Incoming {
    let text = |i: usize| {
        params
            .try_child_value(i)
            .and_then(|v| v.str().map(|s| bounded(s).to_owned()))
            .unwrap_or_default()
    };
    let mut strings = params
        .try_child_value(5)
        .map(|v| {
            v.array_iter_str()
                .map(|it| {
                    it.take(MAX_ACTION_PAIRS * 2)
                        .map(|s| bounded(s).to_owned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
        .into_iter();
    let mut actions = Vec::new();
    while let (Some(key), Some(label)) = (strings.next(), strings.next()) {
        actions.push((key, label));
    }
    let desktop_entry = params.try_child_value(6).and_then(|hints| {
        glib::VariantDict::new(Some(&hints))
            .lookup_value("desktop-entry", Some(glib::VariantTy::STRING))
            .and_then(|v| v.str().map(|s| bounded(s).to_owned()))
    });
    Incoming {
        app_name: text(0),
        replaces_id: params
            .try_child_value(1)
            .and_then(|v| v.get::<u32>())
            .unwrap_or(0),
        summary: text(3),
        body: text(4),
        actions,
        expire_timeout: params
            .try_child_value(7)
            .and_then(|v| v.get::<i32>())
            .unwrap_or(-1),
        desktop_entry,
    }
}

/// At most [`MAX_TEXT_BYTES`] of `s`, cut on a character boundary.
fn bounded(s: &str) -> &str {
    if s.len() <= MAX_TEXT_BYTES {
        return s;
    }
    let mut end = MAX_TEXT_BYTES;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
