//! The shell host: every open surface, its window and its web view. Views
//! come from one [`ShellViews`] (one context, one web process); pages come
//! from the embedded UI over `pikko://`. Surfaces exist only while open.
//!
//! The web hosting itself lives in the `pikko-web-host` crate (shared with
//! the lock screen and the greeter); it is re-exported here as `host::scheme`,
//! `host::view` and `host::layer`.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use futures_util::FutureExt;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{KeyboardMode, LayerShell};
use pikko_bridge::{
    AgentCard, Call, Event, IndicatorKind, OpenWithApp, OsdKind, PlugChoice, PowerAction,
    ResultAction, SearchMode, ShellTarget, SnippetView, Surface, WindowAction, WindowView,
};
use pikko_ipc::{Request, Response};
use pikko_shell_core::agent::{AgentDown, AgentSignal};
use pikko_shell_core::clip as clipboard;
use pikko_shell_core::cmdbar::{ESC_GRACE, EscKeys, Escape, OneSearch, Turn, window_views};
use pikko_shell_core::control::{ControlState, DEFAULT_NIGHT_LIGHT_TEMPERATURE, tier_summary};
use pikko_shell_core::dock::{DOCK_HEIGHT, DockAgent};
use pikko_shell_core::launcher::{self, Act, Candidate, Command, ResultTokens, Sources, Target};
use pikko_shell_core::menubar::{ABOUT_NAME, ask_placeholder, plain_text};
use pikko_shell_core::notify::HoldReason;
use pikko_shell_core::osd::{OSD_SHOWN, osd_event, stepped, volume_kind};
use pikko_shell_core::outputs::{DISPLAYS_FILE, Head, Layout, Screens};
use pikko_shell_core::recent::{self, SearchBudget};
use pikko_shell_core::screenshot;
use pikko_shell_core::snippets::{self, SnippetError};
use pikko_shell_core::test_state::SurfaceInfo;
use pikko_shell_core::toplevel::Toplevels;
use pikko_shell_core::wifi::{WifiTokens, networks};
use serde_json::{Value, json};
use webkit6::WebView;
use webkit6::prelude::*;

pub use pikko_web_host::{layer, scheme, view};

use crate::assistant::{self, Assistant};
use crate::native::secret_prompt;
use crate::native::wallpaper::{MENU_BAR_HEIGHT, WallpaperSurface, Wallpapers};
use crate::services::clock::{self, ClockNews};
use crate::services::notifications::{self, Server as Notifications};
use crate::services::{apps, bluez, brightness, lock, logind, nm, sound, status, systemd};
use crate::surfaces::dock::{self, DockState};
use crate::surfaces::menubar::{self, MenuBarState};
use crate::surfaces::panel::{self, PanelHost};
use crate::surfaces::{banners, cmdbar, dialog, osd};
use crate::wl::{GammaInfo, Toplevel, WlCommand, WlEvent, Worker, WorkerHandle, capture};
use layer::LayerSpec;
use view::{Handler, ShellViews};

/// One open surface.
pub struct OpenSurface {
    pub surface: Surface,
    pub window: gtk4::Window,
    pub view: Option<WebView>,
}

pub struct Host {
    app: gtk4::Application,
    views: RefCell<ShellViews>,
    open: RefCell<Vec<OpenSurface>>,
    wallpapers: RefCell<Vec<WallpaperSurface>>,
    /// App windows, as the Wayland worker reports them.
    windows: RefCell<Toplevels>,
    wl: RefCell<Option<WorkerHandle>>,
    /// Which kinds of per-screen surface [`Host::watch_outputs`] keeps.
    wallpapers_on: Cell<bool>,
    menubars_on: Cell<bool>,
    docks_on: Cell<bool>,
    /// Screens whose connector name hasn't arrived yet (their menu bar
    /// opens when it does).
    unnamed: RefCell<Vec<gdk::Monitor>>,
    /// The screens' remembered layouts and the first-plug card (`None`:
    /// the shell doesn't arrange screens; test builds may turn it off).
    screens: RefCell<Option<Screens>>,
    /// The monitor the first-plug card is about, from the moment it is
    /// asked about until the card closes.
    card_head: RefCell<Option<String>>,
    /// What every menu bar shows, and the AI indicator.
    menubar: RefCell<MenuBarState>,
    indicator: Cell<IndicatorKind>,
    /// agentd's client and its runtime.
    assistant: RefCell<Option<Assistant>>,
    /// The ask bar's placeholder: "Ask to change {app}" after the menu bar's
    /// "Ask to change". It stays in the shell; agentd never sees it.
    ask_placeholder: RefCell<String>,
    /// The dock's apps, and its side of agentd (which card is current,
    /// what was answered or undone).
    dock: RefCell<DockState>,
    dock_agent: RefCell<DockAgent>,
    /// Kept: `pinned-apps` changes are followed while it lives.
    dock_settings: RefCell<Option<gio::Settings>>,
    /// The host gave the dock the keyboard (Exclusive) and hasn't had it
    /// back yet.
    dock_engaged: Cell<bool>,
    /// The menu bar the host gave the keyboard (Super+M), until it is
    /// given back.
    menubar_engaged: RefCell<Option<gtk4::Window>>,
    clock_settings: RefCell<Option<gio::Settings>>,
    /// The system's time zone (timedated); `None`: local time.
    clock_zone: RefCell<Option<glib::TimeZone>>,
    /// The timer for the next turn of the minute.
    clock_timer: RefCell<Option<glib::SourceId>>,
    /// Grows each time a wallpaper is drawn again: surfaces reload their
    /// glass slice with `?v=<it>`.
    glass_version: Cell<u32>,
    /// Kept: its `changed` signal stops when the last reference goes.
    app_monitor: RefCell<Option<gio::AppInfoMonitor>>,
    /// The Wi-Fi tokens each surface was given with its latest list.
    wifi_tokens: RefCell<WifiTokens>,
    /// The panels between opens (a view is freed a while after its panel
    /// closes), and what the control centre shows besides Wi-Fi.
    panel: RefCell<PanelHost>,
    control: RefCell<ControlState>,
    /// Kept: Focus and Night light follow the settings while it lives.
    control_settings: RefCell<Option<gio::Settings>>,
    /// Night light's gamma controls, as the Wayland worker last reported.
    gamma: RefCell<Vec<GammaInfo>>,
    /// The `org.freedesktop.Notifications` server and its store.
    notifications: Rc<Notifications>,
    /// The OSD's last level, whether its page is ready, and the timer
    /// that closes it.
    osd_last: RefCell<Option<Event>>,
    osd_ready: Cell<bool>,
    osd_timer: RefCell<Option<glib::SourceId>>,
    /// Volume and brightness key presses not yet applied.
    volume_steps: Steps,
    brightness_steps: Steps,
    /// The tokens of the command bar's latest results, and the number of
    /// its latest search (an older one's results are never shown).
    results: RefCell<ResultTokens>,
    search_gen: Cell<u32>,
    /// The search reading files now, and those waiting for it (by search
    /// number), told whether to read (true) or that a newer one replaced
    /// them (false).
    file_search: RefCell<OneSearch>,
    file_turns: RefCell<std::collections::HashMap<u32, async_channel::Sender<bool>>>,
    /// The command bar's page said its Actions menu is open; the timer that
    /// closes the bar if the page doesn't close the menu on Esc.
    cmdbar_menu: Cell<bool>,
    esc_timer: RefCell<Option<glib::SourceId>>,
    /// The Esc presses on the command bar since it opened (a second one
    /// within a second always closes it).
    esc_keys: RefCell<EscKeys>,
    /// The command bar's mode and what was typed in it: a list that
    /// changes while that mode shows (clipboard, windows) is sent again.
    cmdbar_query: RefCell<(SearchMode, String)>,
    /// The clipboard history as the Wayland worker last sent it (`None`:
    /// no data control, so no history). Its contents never leave the
    /// shell, except back to the clipboard.
    clip_items: RefCell<Option<Vec<clipboard::Item>>>,
    /// The user's snippets, read when first needed.
    snippets: RefCell<Option<snippets::Store>>,
    /// The installed apps are being read off the main loop (for Windows
    /// mode's names).
    apps_loading: Cell<bool>,
}

/// Key presses that add up while one is being applied.
#[derive(Default)]
struct Steps {
    busy: Cell<bool>,
    pending: Cell<i32>,
}

impl Steps {
    /// Adds `step`; true when nothing is applying them (the caller starts).
    fn add(&self, step: i32) -> bool {
        let max = pikko_shell_core::shellctl::MAX_STEP;
        self.pending
            .set((self.pending.get().saturating_add(step)).clamp(-max, max));
        !self.busy.replace(true)
    }

    /// The steps to apply next, or `None` (and no longer busy) when there
    /// are none.
    fn next(&self) -> Option<i32> {
        let step = self.pending.replace(0);
        if step == 0 {
            self.busy.set(false);
            None
        } else {
            Some(step)
        }
    }
}

impl Host {
    /// The host for `app`, serving `assets` on `pikko://`. Refused while a
    /// WebKit inspector variable is set (builds without test hooks).
    pub fn new(
        app: &gtk4::Application,
        assets: &'static [scheme::Asset],
    ) -> Result<Rc<Host>, view::InspectorEnabled> {
        let views = ShellViews::new()?;
        scheme::register(views.context(), assets, Rc::new(Wallpapers::serve));
        Ok(Rc::new(Host {
            app: app.clone(),
            views: RefCell::new(views),
            open: RefCell::new(Vec::new()),
            wallpapers: RefCell::new(Vec::new()),
            windows: RefCell::new(Toplevels::default()),
            wl: RefCell::new(None),
            wallpapers_on: Cell::new(false),
            menubars_on: Cell::new(false),
            docks_on: Cell::new(false),
            unnamed: RefCell::new(Vec::new()),
            screens: RefCell::new(None),
            card_head: RefCell::new(None),
            menubar: RefCell::new(MenuBarState::default()),
            indicator: Cell::new(IndicatorKind::Off),
            assistant: RefCell::new(None),
            ask_placeholder: RefCell::new(ask_placeholder(None)),
            dock: RefCell::new(DockState::default()),
            dock_agent: RefCell::new(DockAgent::new()),
            dock_settings: RefCell::new(None),
            dock_engaged: Cell::new(false),
            menubar_engaged: RefCell::new(None),
            clock_settings: RefCell::new(None),
            clock_zone: RefCell::new(None),
            clock_timer: RefCell::new(None),
            app_monitor: RefCell::new(None),
            glass_version: Cell::new(0),
            wifi_tokens: RefCell::new(WifiTokens::default()),
            panel: RefCell::new(PanelHost::default()),
            control: RefCell::new(ControlState::default()),
            control_settings: RefCell::new(None),
            gamma: RefCell::new(Vec::new()),
            notifications: Notifications::new(),
            osd_last: RefCell::new(None),
            osd_ready: Cell::new(false),
            osd_timer: RefCell::new(None),
            volume_steps: Steps::default(),
            brightness_steps: Steps::default(),
            results: RefCell::new(ResultTokens::default()),
            search_gen: Cell::new(0),
            file_search: RefCell::new(OneSearch::default()),
            file_turns: RefCell::new(std::collections::HashMap::new()),
            cmdbar_menu: Cell::new(false),
            esc_timer: RefCell::new(None),
            esc_keys: RefCell::new(EscKeys::default()),
            cmdbar_query: RefCell::new((SearchMode::All, String::new())),
            clip_items: RefCell::new(None),
            snippets: RefCell::new(None),
            apps_loading: Cell::new(false),
        }))
    }

    /// Opens `pikko://shell/<dir>/<query>` (the surface's own folder) on a new layer
    /// window of `size`. The window is shown once the page has loaded and is
    /// forgotten when it closes.
    pub fn open_web(
        self: &Rc<Self>,
        surface: Surface,
        spec: &LayerSpec,
        size: (i32, i32),
        query: &str,
    ) -> gtk4::Window {
        let window = layer::layer_window(&self.app, spec);
        window.set_default_size(size.0, size.1);
        let view = self.web_view_in(surface, &window);

        // A panel hides on close (its own handler, after this one) and
        // stays listed; anything else is forgotten.
        let host: Weak<Host> = Rc::downgrade(self);
        window.connect_close_request(move |w| {
            if !panel::is_panel(surface)
                && let Some(host) = host.upgrade()
            {
                host.open.borrow_mut().retain(|o| &o.window != w);
            }
            glib::Propagation::Proceed
        });
        self.open.borrow_mut().push(OpenSurface {
            surface,
            window: window.clone(),
            view: Some(view.clone()),
        });
        view.load_uri(&format!("{}{query}", scheme::surface_prefix(surface)));
        window
    }

    /// A new view for `surface`, the child of `window`, shown once its
    /// page has loaded (the caller loads it).
    fn web_view_in(self: &Rc<Self>, surface: Surface, window: &gtk4::Window) -> WebView {
        let view = self.views.borrow_mut().create(surface);
        view::bridge_attach(
            &view,
            surface,
            handler(Rc::downgrade(self), surface, Some(window.downgrade())),
        );
        window.set_child(Some(&view));
        view::present_when_loaded(&view, window);
        // A page that dies can't give back a keyboard the host gave it.
        let w = window.downgrade();
        view.connect_web_process_terminated(move |_, _| {
            if let Some(w) = w.upgrade() {
                release_keyboard(&w);
            }
        });
        view
    }

    /// A panel's window and view, open or hidden.
    fn panel_entry(&self, surface: Surface) -> Option<(gtk4::Window, Option<WebView>)> {
        self.open
            .borrow()
            .iter()
            .find(|o| o.surface == surface)
            .map(|o| (o.window.clone(), o.view.clone()))
    }

    /// Super+C, or the menu bar's button: the control centre opens on
    /// `monitor` (the compositor's choice when `None`), or closes when it
    /// is open.
    pub fn toggle_control_centre(self: &Rc<Self>, monitor: Option<gdk::Monitor>) {
        self.toggle_panel(Surface::ControlCentre, monitor);
    }

    /// Super+N, or the menu bar's clock: the notification history opens on
    /// `monitor` (the compositor's choice when `None`), or closes when it
    /// is open.
    pub fn toggle_notifications(self: &Rc<Self>, monitor: Option<gdk::Monitor>) {
        self.toggle_panel(Surface::NotificationHistory, monitor);
    }

    /// Super+Space, or the dock's All apps: the command bar opens on the
    /// screen in use (the compositor's choice: the one under the pointer),
    /// or closes when it is open.
    pub fn toggle_command_bar(self: &Rc<Self>) {
        self.toggle_panel(Surface::CommandBar, None);
    }

    fn toggle_panel(self: &Rc<Self>, surface: Surface, monitor: Option<gdk::Monitor>) {
        match self.panel_entry(surface) {
            Some((w, _)) if w.is_visible() => self.hide_panel(&w),
            _ => self.open_panel(surface, monitor),
        }
    }

    fn open_panel(self: &Rc<Self>, surface: Surface, monitor: Option<gdk::Monitor>) {
        // One panel at a time: another one open closes.
        for other in panel::PANELS.into_iter().filter(|s| *s != surface) {
            if let Some((w, _)) = self.panel_entry(other) {
                self.hide_panel(&w);
            }
        }
        // The command bar's view is kept from its first open, not its close.
        if panel::frees_after_close(surface) {
            self.panel.borrow_mut().cancel_free(surface);
        }
        if let Some((w, view)) = self.panel_entry(surface) {
            let here = layer::layer_spec(&w).map(|s| s.monitor);
            if here.as_ref() == Some(&monitor) {
                match view {
                    // Hidden a moment ago: back at once, as it was.
                    Some(_) => {
                        w.present();
                        self.panel_opened(surface);
                    }
                    // Freed: the page loads again in the same window.
                    None => {
                        let view = self.web_view_in(surface, &w);
                        for o in self.open.borrow_mut().iter_mut() {
                            if o.window == w {
                                o.view = Some(view.clone());
                            }
                        }
                        view.load_uri(&scheme::surface_prefix(surface));
                        self.panel_view_created(surface);
                    }
                }
                return;
            }
            // Asked for on another screen: start again there.
            self.panel.borrow_mut().cancel_free(surface);
            self.panel.borrow_mut().take_expired(surface);
            self.open.borrow_mut().retain(|o| o.window != w);
            w.destroy();
        }
        let size = panel::size(monitor.as_ref());
        let window = self.open_web(surface, &panel::spec(surface, monitor.as_ref()), size, "");
        self.panel_view_created(surface);
        let host = Rc::downgrade(self);
        window.connect_close_request(move |w| {
            if let Some(host) = host.upgrade() {
                host.hide_panel(w);
            }
            glib::Propagation::Stop
        });
        // Esc always closes it, even if the page is stuck: seen here first.
        // The command bar's page gets it only while its Actions menu is
        // open, and only for a moment (see `cmdbar_escape`).
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let host = Rc::downgrade(self);
        keys.connect_key_pressed(move |c, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(host) = host.upgrade()
                && let Some(w) = c.widget().and_downcast::<gtk4::Window>()
            {
                if surface == Surface::CommandBar && host.cmdbar_escape(&w) {
                    return glib::Propagation::Proceed;
                }
                host.hide_panel(&w);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        // Each time it shows, the page has the keyboard (Esc, the arrows).
        window.connect_map(|w| {
            if let Some(child) = w.child() {
                child.grab_focus();
            }
        });
    }

    /// A panel's page is ready, or a hidden panel shows again: it gets
    /// what it shows.
    fn panel_opened(self: &Rc<Self>, surface: Surface) {
        match surface {
            Surface::ControlCentre => self.refresh_control(true),
            Surface::NotificationHistory => {
                let ev = self.notifications.history();
                self.emit_to(Surface::NotificationHistory, &ev);
            }
            // Opened: an empty field, and what shows before anything is
            // typed (the most used apps, recent files).
            Surface::CommandBar => {
                let host = self.clone();
                glib::MainContext::default().spawn_local(async move {
                    let _ = host.search(Surface::CommandBar, String::new()).await;
                });
            }
            _ => {}
        }
    }

    /// A panel got a new web view. The command bar's is kept
    /// [`cmdbar::keep`] from now, then freed (at once if it is closed then,
    /// else when it closes).
    fn panel_view_created(self: &Rc<Self>, surface: Surface) {
        if panel::frees_after_close(surface) {
            return;
        }
        self.panel.borrow_mut().take_expired(surface);
        let host = Rc::downgrade(self);
        let timer = glib::timeout_add_local_once(cmdbar::keep(), move || {
            let Some(host) = host.upgrade() else { return };
            // This timer is done; forget it rather than remove it.
            let _done = host.panel.borrow_mut().forget(surface);
            let closed = host
                .panel_entry(surface)
                .is_some_and(|(w, _)| !w.is_visible());
            if closed {
                host.free_panel_view(surface);
            } else {
                host.panel.borrow_mut().set_expired(surface);
            }
        });
        self.panel.borrow_mut().set_free(surface, timer);
    }

    /// The panel closes: hidden now, its view freed after
    /// [`panel::FREE_AFTER`] unless it opens again first.
    fn hide_panel(self: &Rc<Self>, w: &gtk4::Window) {
        if !w.is_visible() {
            return;
        }
        let Some(surface) = self
            .open
            .borrow()
            .iter()
            .find(|o| &o.window == w)
            .map(|o| o.surface)
        else {
            return;
        };
        w.set_visible(false);
        if surface == Surface::CommandBar {
            self.cmdbar_closed();
        }
        if !panel::frees_after_close(surface) {
            // Its time ran out while it was open: freed now.
            if self.panel.borrow_mut().take_expired(surface) {
                self.free_panel_view(surface);
            }
            return;
        }
        let host = Rc::downgrade(self);
        let timer = glib::timeout_add_local_once(panel::FREE_AFTER, move || {
            if let Some(host) = host.upgrade() {
                // This timer is done; forget it rather than remove it.
                let _done = host.panel.borrow_mut().forget(surface);
                host.free_panel_view(surface);
            }
        });
        self.panel.borrow_mut().set_free(surface, timer);
    }

    /// Drops the hidden panel's web view (the window stays, empty).
    fn free_panel_view(&self, surface: Surface) {
        let freed: Vec<WebView> = self
            .open
            .borrow_mut()
            .iter_mut()
            .filter(|o| o.surface == surface && !o.window.is_visible())
            .filter_map(|o| {
                let v = o.view.take()?;
                o.window.set_child(None::<&gtk4::Widget>);
                Some(v)
            })
            .collect();
        // The last references: the views (and their pages) go here.
        drop(freed);
        // Its results go with it.
        self.results.borrow_mut().clear(surface);
    }

    /// The main display: the dock's, the banners' and the OSD's (and the
    /// desktop icons', Task 27).
    fn main_monitor(&self) -> Option<gdk::Monitor> {
        let current: Vec<gdk::Monitor> = gdk::Display::default()?
            .monitors()
            .iter::<gdk::Monitor>()
            .filter_map(Result::ok)
            .collect();
        self.main_of(&current)
    }

    /// The main display among `current`: the one the screens' layout says
    /// (see [`Host::arrange_screens`]), else the first one listed.
    fn main_of(&self, current: &[gdk::Monitor]) -> Option<gdk::Monitor> {
        let main = self.main_name();
        main.and_then(|name| {
            current
                .iter()
                .find(|m| m.connector().is_some_and(|c| c.as_str() == name))
        })
        .or_else(|| current.first())
        .cloned()
    }

    /// The main display's connector, when the shell arranges the screens.
    fn main_name(&self) -> Option<String> {
        self.screens
            .borrow()
            .as_ref()
            .and_then(|s| s.main().map(str::to_owned))
    }

    /// The notification store changed: the banners surface opens while a
    /// banner shows (and closes when none does), and the banners and the
    /// history panel get what they show now.
    fn notifications_changed(self: &Rc<Self>) {
        let showing = self.notifications.has_banners();
        if showing && !self.has_open(Surface::Banners) {
            if let Some(monitor) = self.main_monitor() {
                self.open_web(
                    Surface::Banners,
                    &banners::spec(&monitor),
                    (banners::WIDTH, banners::START_HEIGHT),
                    "",
                );
            }
        } else if !showing {
            self.close_all(Surface::Banners);
        }
        self.emit_to(Surface::Banners, &self.notifications.banners());
        self.emit_to(Surface::NotificationHistory, &self.notifications.history());
    }

    /// Closes (and forgets) every surface of kind `surface`.
    fn close_all(&self, surface: Surface) {
        let windows: Vec<gtk4::Window> = self
            .open
            .borrow()
            .iter()
            .filter(|o| o.surface == surface)
            .map(|o| o.window.clone())
            .collect();
        for w in windows {
            w.close();
        }
    }

    /// A volume or brightness key changed `kind` to `percent`: the OSD
    /// shows it (opening on the main screen if it isn't open) and closes
    /// [`OSD_SHOWN`] after the last change.
    fn show_osd(self: &Rc<Self>, kind: OsdKind, percent: u8) {
        let ev = osd_event(kind, percent);
        *self.osd_last.borrow_mut() = Some(ev.clone());
        if self.has_open(Surface::Osd) {
            // Still loading: it shows the latest level once ready.
            if self.osd_ready.get() {
                self.emit_to(Surface::Osd, &ev);
                self.close_osd_after(OSD_SHOWN);
            }
            return;
        }
        let Some(monitor) = self.main_monitor() else {
            return;
        };
        self.osd_ready.set(false);
        self.open_web(Surface::Osd, &osd::spec(&monitor), osd::SIZE, "");
        // Timed from when its page is ready; closed anyway if it never is.
        self.close_osd_after(osd::LOAD_GRACE);
    }

    /// The OSD's page is ready: the level, and its time starts.
    fn osd_page_ready(self: &Rc<Self>) {
        self.osd_ready.set(true);
        let ev = self.osd_last.borrow().clone();
        if let Some(ev) = ev {
            self.emit_to(Surface::Osd, &ev);
        }
        self.close_osd_after(OSD_SHOWN);
    }

    fn close_osd_after(self: &Rc<Self>, after: std::time::Duration) {
        if let Some(t) = self.osd_timer.take() {
            t.remove();
        }
        let host = Rc::downgrade(self);
        let timer = glib::timeout_add_local_once(after, move || {
            if let Some(host) = host.upgrade() {
                // This timer is done; forget it rather than remove it.
                let _done = host.osd_timer.take();
                host.close_all(Surface::Osd);
            }
        });
        *self.osd_timer.borrow_mut() = Some(timer);
    }

    /// A volume key (`VolumeStep`): the volume moves by `step` points and
    /// the OSD shows it. Presses that come while one is being applied add
    /// up and are applied next, so none is lost.
    pub fn volume_step(self: &Rc<Self>, step: i32) {
        if !self.volume_steps.add(step) {
            return;
        }
        let host = self.clone();
        glib::MainContext::default().spawn_local(async move {
            while let Some(step) = host.volume_steps.next() {
                let Some((now, muted)) = sound::level().await else {
                    continue;
                };
                let level = stepped(now, step);
                if sound::set_volume(level).await.is_err() {
                    continue;
                }
                host.control.borrow_mut().volume = Some(level);
                host.control_changed();
                host.show_osd(volume_kind(muted), level);
            }
        });
    }

    /// The mute key: muted or unmuted, and the OSD shows which.
    pub fn mute_toggle(self: &Rc<Self>) {
        let host = self.clone();
        glib::MainContext::default().spawn_local(async move {
            if sound::toggle_mute().await.is_err() {
                return;
            }
            if let Some((level, muted)) = sound::level().await {
                host.show_osd(volume_kind(muted), level);
            }
        });
    }

    /// A brightness key (`BrightnessStep`): as [`volume_step`](Self::volume_step),
    /// through logind. No backlight: nothing happens.
    pub fn brightness_step(self: &Rc<Self>, step: i32) {
        if !self.brightness_steps.add(step) {
            return;
        }
        let host = self.clone();
        glib::MainContext::default().spawn_local(async move {
            while let Some(step) = host.brightness_steps.next() {
                let Some(b) = brightness::backlight() else {
                    continue;
                };
                // At least one level per press, even on a coarse backlight.
                let value = b.stepped_value(step);
                let Ok(shown) = brightness::set_value(b, value).await else {
                    continue;
                };
                host.control.borrow_mut().brightness = Some(shown);
                host.control_changed();
                host.show_osd(OsdKind::Brightness, shown);
            }
        });
    }

    /// Reads what the control centre shows (Bluetooth, sound, brightness)
    /// and sends it; `opened` when the panel has just opened.
    fn refresh_control(self: &Rc<Self>, opened: bool) {
        let host = self.clone();
        glib::MainContext::default().spawn_local(async move {
            let bt = bluez::powered().await;
            let volume = sound::volume().await;
            let outputs = sound::outputs().await;
            let bright = brightness::backlight().map(|b| b.percent());
            let ev = {
                let mut c = host.control.borrow_mut();
                c.bluetooth = bt;
                c.volume = volume;
                c.outputs = outputs;
                c.brightness = bright;
                c.event(opened)
            };
            host.emit_to(Surface::ControlCentre, &ev);
        });
    }

    /// Sends the control centre what it shows now (nothing read again).
    fn control_changed(&self) {
        let ev = self.control.borrow().event(false);
        self.emit_to(Surface::ControlCentre, &ev);
    }

    /// Focus and Night light from Pikko's settings, followed from now on;
    /// Night light is applied once the Wayland worker runs.
    pub fn start_control_state(self: &Rc<Self>) {
        let settings = panel::settings();
        if let Some(s) = &settings {
            {
                let mut c = self.control.borrow_mut();
                c.focus = s.boolean("focus");
                c.night_light = s.boolean("night-light");
            }
            self.notifications
                .set_hold(HoldReason::Focus, s.boolean("focus"));
            let host = Rc::downgrade(self);
            s.connect_changed(None, move |s, key| {
                let Some(host) = host.upgrade() else { return };
                match key {
                    "focus" => {
                        let on = s.boolean("focus");
                        host.control.borrow_mut().focus = on;
                        host.notifications.set_hold(HoldReason::Focus, on);
                    }
                    "night-light" | "night-light-temperature" => {
                        host.control.borrow_mut().night_light = s.boolean("night-light");
                        host.apply_night_light();
                    }
                    _ => return,
                }
                host.control_changed();
            });
        }
        *self.control_settings.borrow_mut() = settings;
    }

    fn night_light_temperature(&self) -> u32 {
        self.control_settings
            .borrow()
            .as_ref()
            .map_or(DEFAULT_NIGHT_LIGHT_TEMPERATURE, |s| {
                s.uint("night-light-temperature")
            })
    }

    /// Night light as the state says, on every screen.
    fn apply_night_light(&self) {
        let on = self.control.borrow().night_light;
        let temperature = on.then(|| self.night_light_temperature());
        self.window_command(WlCommand::NightLight(temperature));
    }

    fn set_night_light(&self, on: bool) {
        self.control.borrow_mut().night_light = on;
        if let Some(s) = self.control_settings.borrow().as_ref()
            && s.set_boolean("night-light", on).is_err()
        {
            eprintln!("pikko-shell: Night light not saved");
        }
        self.apply_night_light();
    }

    fn set_focus(&self, on: bool) {
        self.control.borrow_mut().focus = on;
        self.notifications.set_hold(HoldReason::Focus, on);
        if let Some(s) = self.control_settings.borrow().as_ref()
            && s.set_boolean("focus", on).is_err()
        {
            eprintln!("pikko-shell: Focus not saved");
        }
    }

    /// "Where the AI may run": agentd's `SetDeviceOnly`.
    async fn set_device_only(&self, on: bool) -> Result<Value, String> {
        match self.agent_request(Request::SetDeviceOnly { on }).await {
            Ok(Response::Done { .. }) => {
                self.control.borrow_mut().device_only = Some(on);
                self.control_changed();
                Ok(json!(true))
            }
            Ok(Response::Refused { message, .. } | Response::Error { message }) => Err(message),
            Ok(_) => Err(NOT_SWITCHED_AI.to_owned()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// The read-only tier summary, from agentd's `Tiers`.
    async fn agent_tiers(&self) -> Result<Value, String> {
        match self.agent_request(Request::Tiers).await {
            Ok(Response::Tiers(items)) => {
                serde_json::to_value(tier_summary(&items)).map_err(|e| e.to_string())
            }
            Ok(Response::Error { message }) => Err(message),
            Ok(_) => Err(NO_TIERS.to_owned()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Serves `org.freedesktop.Notifications` on `conn` (the session bus);
    /// the lock holds notifications from now on, as Focus already does.
    /// Banners and the history panel follow the store from now on.
    pub fn start_notifications(self: &Rc<Self>, conn: &gio::DBusConnection) {
        let host = Rc::downgrade(self);
        self.notifications.on_change(move || {
            if let Some(host) = host.upgrade() {
                host.notifications_changed();
            }
        });
        if let Err(e) = self.notifications.start(conn) {
            eprintln!("pikko-shell: {} not served: {e}", notifications::NAME);
        }
    }

    /// The notification server (the lock's hold; test hooks).
    pub fn notifications(&self) -> &Rc<Notifications> {
        &self.notifications
    }

    /// Night light's gamma controls, as last reported (test hooks).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn gamma(&self) -> Vec<GammaInfo> {
        self.gamma.borrow().clone()
    }

    /// Keeps a wallpaper (`wallpapers`) and a menu bar (`menubars`) on
    /// every screen, and the dock (`docks`) on the main one: attaches them
    /// to the screens there are now, then follows plugging and unplugging.
    pub fn watch_outputs(self: &Rc<Self>, wallpapers: bool, menubars: bool, docks: bool) {
        self.wallpapers_on.set(wallpapers);
        self.menubars_on.set(menubars);
        self.docks_on.set(docks);
        Wallpapers::set_dock_height(DOCK_HEIGHT);
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let monitors = display.monitors();
        self.sync_outputs(&monitors);
        let host = Rc::downgrade(self);
        monitors.connect_items_changed(move |list, _, _, _| {
            if let Some(host) = host.upgrade() {
                host.sync_outputs(list);
            }
        });
    }

    fn sync_outputs(self: &Rc<Self>, monitors: &gio::ListModel) {
        let current: Vec<gdk::Monitor> = monitors
            .iter::<gdk::Monitor>()
            .filter_map(Result::ok)
            .collect();
        // Wallpapers first: a menu bar's glass is cut from its screen's.
        if self.wallpapers_on.get() {
            self.sync_wallpapers(&current);
        }
        if self.menubars_on.get() {
            self.sync_menubars(&current);
        }
        if self.docks_on.get() {
            self.sync_dock(&current);
        }
        self.sync_main_screen_surfaces(&current);
        self.sync_card(&current);
    }

    /// Lays the surfaces out again on the screens there are now (the main
    /// display changed).
    fn resync_outputs(self: &Rc<Self>) {
        if let Some(display) = gdk::Display::default() {
            self.sync_outputs(&display.monitors());
        }
    }

    /// The banners and the OSD live on the main display: when theirs is
    /// gone or no longer main, they close, and banners still showing open
    /// again on the main display.
    fn sync_main_screen_surfaces(self: &Rc<Self>, current: &[gdk::Monitor]) {
        let main = self.main_of(current);
        let main = main.as_ref();
        let stale: Vec<gtk4::Window> = self
            .open
            .borrow()
            .iter()
            .filter(|o| matches!(o.surface, Surface::Banners | Surface::Osd))
            .filter(|o| layer::layer_monitor(&o.window).as_ref() != main)
            .map(|o| o.window.clone())
            .collect();
        if stale.is_empty() {
            return;
        }
        for w in stale {
            w.close();
        }
        self.notifications_changed();
    }

    /// One dock, on the main display. When its screen goes or another one
    /// becomes main, it opens again on the main display.
    fn sync_dock(self: &Rc<Self>, current: &[gdk::Monitor]) {
        let main = self.main_of(current);
        let main = main.as_ref();
        let docks: Vec<gtk4::Window> = self
            .open
            .borrow()
            .iter()
            .filter(|o| o.surface == Surface::Dock)
            .map(|o| o.window.clone())
            .collect();
        let mut kept = false;
        for w in docks {
            let here = layer::layer_monitor(&w);
            if !kept && main.is_some() && here.as_ref() == main {
                kept = true;
            } else {
                w.close();
            }
        }
        let Some(monitor) = main else { return };
        if kept {
            return;
        }
        let width = monitor.geometry().width().max(1);
        let query = monitor
            .connector()
            .map(|c| menubar::query(&c))
            .unwrap_or_default();
        let window = self.open_web(
            Surface::Dock,
            &dock::spec(monitor),
            (width, DOCK_HEIGHT as i32),
            &query,
        );
        // Esc always gives back a keyboard the host gave, even if the page
        // is stuck: seen here first, before the page.
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let host = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(host) = host.upgrade()
            {
                host.release_dock_keyboard();
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        // A dock that closes (its screen went) holds nothing any more.
        let host = Rc::downgrade(self);
        window.connect_close_request(move |_| {
            if let Some(host) = host.upgrade() {
                host.dock_engaged.set(false);
            }
            glib::Propagation::Proceed
        });
        // A dock page that dies gives the keyboard back too.
        if let Some((_, Some(view))) = self.dock_window() {
            let host = Rc::downgrade(self);
            view.connect_web_process_terminated(move |_, _| {
                if let Some(host) = host.upgrade() {
                    host.release_dock_keyboard();
                }
            });
        }
    }

    /// The shell arranges the screens (wlr-output-management): remembered
    /// layouts from `~/.config/pikko/displays.json`, the first-plug card,
    /// and the main display the dock follows. Without it, the main display
    /// is the first screen listed. Call before the Wayland worker starts.
    pub fn arrange_screens(&self, on: bool) {
        *self.screens.borrow_mut() =
            on.then(|| Screens::load(glib::user_config_dir().join(DISPLAYS_FILE)));
    }

    /// The compositor reported the screens connected now: a new set is set
    /// up as remembered (or extended, with the first-plug card for a new
    /// monitor), and the surfaces follow the main display.
    fn heads_changed(self: &Rc<Self>, heads: Vec<Head>) {
        let before = self.main_name();
        let step = {
            let mut screens = self.screens.borrow_mut();
            let Some(screens) = screens.as_mut() else {
                return;
            };
            screens.heads_changed(heads)
        };
        self.log_unsaved();
        if let Some(layout) = step.apply {
            self.window_command(WlCommand::ApplyLayout(layout));
        }
        if step.close_card || step.ask.is_some() {
            // Closed by the host: not an answer, nothing is remembered.
            self.card_head.take();
            self.close_all(Surface::Dialog);
        }
        if let Some(head) = step.ask {
            *self.card_head.borrow_mut() = Some(head);
        }
        if self.main_name() != before {
            self.resync_outputs();
        } else if let Some(display) = gdk::Display::default() {
            let current: Vec<gdk::Monitor> = display
                .monitors()
                .iter::<gdk::Monitor>()
                .filter_map(Result::ok)
                .collect();
            self.sync_card(&current);
        }
    }

    /// The first-plug card shows on its monitor once GTK knows that
    /// screen, and closes when the screen goes.
    fn sync_card(self: &Rc<Self>, current: &[gdk::Monitor]) {
        let Some(head) = self.card_head.borrow().clone() else {
            return;
        };
        let monitor = current
            .iter()
            .find(|m| m.connector().is_some_and(|c| c.as_str() == head));
        let open = self.has_open(Surface::Dialog);
        match monitor {
            Some(m) if !open => self.open_card(m),
            // Its screen went: not an answer, nothing is remembered.
            None if open => {
                self.card_head.take();
                self.close_all(Surface::Dialog);
            }
            _ => {}
        }
    }

    fn open_card(self: &Rc<Self>, monitor: &gdk::Monitor) {
        let window = self.open_web(Surface::Dialog, &dialog::spec(monitor), dialog::SIZE, "");
        // Esc always closes it (keeping the default), seen here first.
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed(|c, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(w) = c.widget().and_downcast::<gtk4::Window>()
            {
                w.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        let host = Rc::downgrade(self);
        window.connect_close_request(move |_| {
            if let Some(host) = host.upgrade() {
                host.card_closed();
            }
            glib::Propagation::Proceed
        });
        window.connect_map(|w| {
            if let Some(child) = w.child() {
                child.grab_focus();
            }
        });
    }

    /// The card closed: unanswered, its default stays and is remembered.
    fn card_closed(&self) {
        let Some(head) = self.card_head.take() else {
            return;
        };
        if let Some(screens) = self.screens.borrow_mut().as_mut()
            && screens.asking() == Some(head.as_str())
        {
            screens.dismiss();
        }
        self.log_unsaved();
    }

    /// Sends the card what it shows now (its page is ready, or a change
    /// was made).
    fn card_changed(&self) {
        let Some(head) = self.card_head.borrow().clone() else {
            return;
        };
        let view = self.screens.borrow().as_ref().and_then(|s| s.view(&head));
        if let Some(view) = view {
            self.emit_to(Surface::Dialog, &Event::FirstPlug(view));
        }
    }

    /// One of the card's changes to the screens: remembered, applied, and
    /// the surfaces follow the main display.
    fn arrange(
        self: &Rc<Self>,
        change: impl FnOnce(&mut Screens) -> Result<Layout, &'static str>,
    ) -> Result<Value, String> {
        let before = self.main_name();
        let layout = {
            let mut screens = self.screens.borrow_mut();
            let screens = screens.as_mut().ok_or(NOT_ARRANGING)?;
            change(screens).map_err(str::to_owned)?
        };
        self.log_unsaved();
        self.window_command(WlCommand::ApplyLayout(layout));
        if self.main_name() != before {
            self.resync_outputs();
        }
        self.card_changed();
        Ok(json!(true))
    }

    /// The first-plug card's answer. Extend keeps the card open for the
    /// main display and left/right; the others close it.
    fn displays_choose(self: &Rc<Self>, head: &str, choice: PlugChoice) -> Result<Value, String> {
        let reply = self.arrange(|s| s.choose(head, choice))?;
        if choice != PlugChoice::Extend {
            // After the reply has gone back to the page.
            let host = Rc::downgrade(self);
            glib::idle_add_local_once(move || {
                if let Some(host) = host.upgrade() {
                    host.close_all(Surface::Dialog);
                }
            });
        }
        Ok(reply)
    }

    fn log_unsaved(&self) {
        if self
            .screens
            .borrow_mut()
            .as_mut()
            .is_some_and(Screens::take_unsaved)
        {
            eprintln!("pikko-shell: the screen layouts couldn't be saved");
        }
    }

    fn sync_wallpapers(&self, current: &[gdk::Monitor]) {
        self.wallpapers.borrow_mut().retain(|w| {
            let here = current.contains(w.monitor());
            if !here {
                w.close();
            }
            here
        });
        for monitor in current {
            if !self
                .wallpapers
                .borrow()
                .iter()
                .any(|w| w.monitor() == monitor)
            {
                let w = Wallpapers::attach(&self.app, monitor);
                self.wallpapers.borrow_mut().push(w);
            }
        }
    }

    /// One menu bar per screen: a screen that went takes its bar with it;
    /// a new screen gets one as soon as its connector name is known.
    fn sync_menubars(self: &Rc<Self>, current: &[gdk::Monitor]) {
        let gone: Vec<gtk4::Window> = self
            .open
            .borrow()
            .iter()
            .filter(|o| o.surface == Surface::MenuBar)
            .filter(|o| !layer::layer_monitor(&o.window).is_some_and(|m| current.contains(&m)))
            .map(|o| o.window.clone())
            .collect();
        for w in gone {
            w.close();
        }
        self.unnamed.borrow_mut().retain(|m| current.contains(m));
        for monitor in current {
            let has_bar = self.open.borrow().iter().any(|o| {
                o.surface == Surface::MenuBar
                    && layer::layer_monitor(&o.window).as_ref() == Some(monitor)
            });
            if has_bar {
                continue;
            }
            match monitor.connector() {
                Some(connector) => {
                    let width = monitor.geometry().width().max(1);
                    let window = self.open_web(
                        Surface::MenuBar,
                        &menubar::spec(monitor),
                        (width, MENU_BAR_HEIGHT as i32),
                        &menubar::query(&connector),
                    );
                    self.guard_menubar_keyboard(&window);
                }
                None if !self.unnamed.borrow().contains(monitor) => {
                    self.unnamed.borrow_mut().push(monitor.clone());
                    let host = Rc::downgrade(self);
                    monitor.connect_connector_notify(move |m| {
                        let Some(host) = host.upgrade() else { return };
                        if host.unnamed.borrow().contains(m) && m.connector().is_some() {
                            host.unnamed.borrow_mut().retain(|x| x != m);
                            if let Some(display) = gdk::Display::default() {
                                host.sync_outputs(&display.monitors());
                            }
                        }
                    });
                }
                None => {}
            }
        }
    }

    /// A keyboard the host gave this menu bar (Super+M) always comes back,
    /// even if its page is stuck: Esc is seen here first (and still reaches
    /// the page, which closes its menu), and a bar that closes or whose
    /// page dies holds nothing.
    fn guard_menubar_keyboard(self: &Rc<Self>, window: &gtk4::Window) {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let host = Rc::downgrade(self);
        keys.connect_key_pressed(move |c, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(host) = host.upgrade()
                && let Some(w) = c.widget().and_downcast::<gtk4::Window>()
                && host.menubar_engaged.borrow().as_ref() == Some(&w)
            {
                host.release_menubar_keyboard();
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        let host = Rc::downgrade(self);
        window.connect_close_request(move |w| {
            if let Some(host) = host.upgrade() {
                host.menubar_released(w);
            }
            glib::Propagation::Proceed
        });
        let view = self
            .open
            .borrow()
            .iter()
            .find(|o| &o.window == window)
            .and_then(|o| o.view.clone());
        if let Some(view) = view {
            let host = Rc::downgrade(self);
            let w = window.downgrade();
            view.connect_web_process_terminated(move |_, _| {
                if let (Some(host), Some(w)) = (host.upgrade(), w.upgrade())
                    && host.menubar_engaged.borrow().as_ref() == Some(&w)
                {
                    host.release_menubar_keyboard();
                }
            });
        }
    }

    /// Keeps the menu bars' clock, Wi-Fi and battery current, and names
    /// the front app again when apps are installed or removed.
    pub fn start_menu_bar_state(self: &Rc<Self>) {
        // The clock: now, at each turn of the minute, and when the clock
        // format changes.
        let settings = menubar::interface_settings();
        if let Some(s) = &settings {
            let host = Rc::downgrade(self);
            s.connect_changed(Some("clock-format"), move |_, _| {
                if let Some(host) = host.upgrade() {
                    host.tick();
                }
            });
        }
        *self.clock_settings.borrow_mut() = settings;
        self.tick();
        // The time zone, and waking from sleep: the minute timer runs on the
        // monotonic clock, which stops while the computer sleeps.
        let host = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            clock::watch(|news| {
                let Some(host) = host.upgrade() else {
                    return false;
                };
                if let ClockNews::Zone(zone) = news {
                    *host.clock_zone.borrow_mut() = menubar::time_zone(zone.as_deref());
                }
                host.tick();
                true
            })
            .await;
        });

        let host = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            status::watch(|s| {
                let Some(host) = host.upgrade() else {
                    return false;
                };
                if host.menubar.borrow_mut().set_status(s) {
                    host.menubar_changed();
                }
                true
            })
            .await;
        });

        // A wallpaper drawn again (a new choice, size or scale): the bars'
        // glass is cut again, so they load it again.
        let host = Rc::downgrade(self);
        Wallpapers::connect_drawn(move || {
            if let Some(host) = host.upgrade() {
                let version = host.glass_version.get().wrapping_add(1);
                host.glass_version.set(version);
                host.emit_to(Surface::MenuBar, &Event::Glass { version });
                host.emit_to(Surface::Dock, &Event::Glass { version });
            }
        });

        let host = Rc::downgrade(self);
        let apps = gio::AppInfoMonitor::get();
        apps.connect_changed(move |_| {
            if let Some(host) = host.upgrade() {
                host.menubar.borrow_mut().forget_apps();
                host.dock.borrow_mut().forget_apps();
                host.front_changed();
            }
        });
        *self.app_monitor.borrow_mut() = Some(apps);

        // The dock's pinned apps follow the setting.
        let settings = dock::settings();
        self.dock.borrow_mut().set_pinned(settings.as_ref());
        if let Some(s) = &settings {
            let host = Rc::downgrade(self);
            s.connect_changed(Some("pinned-apps"), move |s, _| {
                if let Some(host) = host.upgrade() {
                    host.dock.borrow_mut().set_pinned(Some(s));
                    host.dock_changed();
                }
            });
        }
        *self.dock_settings.borrow_mut() = settings;
    }

    /// Redraws the clock and sets the timer for the next turn of the minute
    /// (replacing any timer already set).
    fn tick(self: &Rc<Self>) {
        let format = menubar::clock_format(self.clock_settings.borrow().as_ref());
        let (text, left) = menubar::now(format, self.clock_zone.borrow().as_ref());
        if self.menubar.borrow_mut().set_clock(text) {
            self.menubar_changed();
        }
        if let Some(old) = self.clock_timer.take() {
            old.remove();
        }
        let host = Rc::downgrade(self);
        let id = glib::timeout_add_seconds_local_once(left, move || {
            if let Some(host) = host.upgrade() {
                // This timer is done; forget it rather than remove it.
                let _done = host.clock_timer.take();
                host.tick();
            }
        });
        *self.clock_timer.borrow_mut() = Some(id);
    }

    /// The windows changed: the front app may have.
    fn front_changed(&self) {
        let changed = {
            let windows = self.windows.borrow();
            self.menubar.borrow_mut().set_windows(windows.all())
        };
        if changed {
            self.menubar_changed();
        }
        self.dock_changed();
    }

    /// Sends the dock its apps again, if they changed.
    fn dock_changed(&self) {
        if !self.has_open(Surface::Dock) {
            return;
        }
        let ev = {
            let windows = self.windows.borrow();
            self.dock.borrow_mut().changed(windows.all())
        };
        if let Some(ev) = ev {
            self.emit_to(Surface::Dock, &ev);
        }
    }

    fn has_open(&self, surface: Surface) -> bool {
        self.open.borrow().iter().any(|o| o.surface == surface)
    }

    fn menubar_changed(&self) {
        let ev = self.menubar.borrow().event();
        self.emit_to(Surface::MenuBar, &ev);
    }

    /// Sends `ev` to every open surface of kind `surface`.
    fn emit_to(&self, surface: Surface, ev: &Event) {
        for o in self.open.borrow().iter().filter(|o| o.surface == surface) {
            if let Some(v) = &o.view {
                view::emit(v, ev);
            }
        }
    }

    /// A menu bar's page is ready: give it everything it shows.
    fn menubar_ready(&self, window: &gtk4::Window) {
        let ev = self.menubar.borrow().event();
        let indicator = Event::Indicator {
            state: self.indicator.get().view(),
        };
        let glass = Event::Glass {
            version: self.glass_version.get(),
        };
        for o in self.open.borrow().iter().filter(|o| &o.window == window) {
            if let Some(v) = &o.view {
                view::emit(v, &ev);
                view::emit(v, &indicator);
                view::emit(v, &glass);
            }
        }
    }

    /// The dock's page is ready: its apps, the indicator and its glass.
    fn dock_ready(&self, window: &gtk4::Window) {
        let ev = {
            let windows = self.windows.borrow();
            let mut dock = self.dock.borrow_mut();
            let ev = dock.event(windows.all());
            let _ = dock.changed(windows.all());
            ev
        };
        let indicator = Event::Indicator {
            state: self.indicator.get().view(),
        };
        let glass = Event::Glass {
            version: self.glass_version.get(),
        };
        for o in self.open.borrow().iter().filter(|o| &o.window == window) {
            if let Some(v) = &o.view {
                view::emit(v, &ev);
                view::emit(v, &indicator);
                view::emit(v, &glass);
            }
        }
    }

    /// Starts following agentd for the AI indicator and the dock (and keeps
    /// the one agentd client for the dock's asks).
    pub fn start_assistant(self: &Rc<Self>) {
        let host = Rc::downgrade(self);
        let host2 = Rc::downgrade(self);
        let assistant = assistant::start(
            move |kind| {
                if let Some(host) = host.upgrade() {
                    host.set_indicator(kind);
                }
            },
            move |s| {
                if let Some(host) = host2.upgrade() {
                    host.on_agent_signal(&s);
                }
            },
        );
        *self.assistant.borrow_mut() = assistant;
    }

    fn set_indicator(&self, kind: IndicatorKind) {
        if self.indicator.replace(kind) != kind {
            let ev = Event::Indicator { state: kind.view() };
            self.emit_to(Surface::MenuBar, &ev);
            self.emit_to(Surface::Dock, &ev);
        }
    }

    /// agentd's event stream, for the dock: its own cards (pushed
    /// approvals, safe mode, an agentd too old), which the dock queues
    /// behind the answer to the user's ask, and the latest change.
    fn on_agent_signal(&self, s: &AgentSignal) {
        let device_only = match s {
            AgentSignal::Up(status) => Some(Some(status.device_only)),
            AgentSignal::Down | AgentSignal::TooOld => Some(None),
            AgentSignal::Event(Response::DeviceOnly { on }) => Some(Some(*on)),
            AgentSignal::Event(_) => None,
        };
        if let Some(d) = device_only
            && self.control.borrow().device_only != d
        {
            self.control.borrow_mut().device_only = d;
            self.control_changed();
        }
        let card = self.dock_agent.borrow_mut().on_signal(s);
        if let Some(card) = card {
            self.emit_to(Surface::Dock, &Event::AgentCardPushed(card));
        }
    }

    fn show_card(&self, card: AgentCard) {
        self.emit_to(Surface::Dock, &Event::AgentCard(card));
    }

    /// The dock's ask: "Thinking…" at once, each route agentd names, then
    /// its answer (unless a newer ask started since).
    async fn dock_ask(self: Rc<Self>, text: String) {
        let seq = self.dock_agent.borrow_mut().begin();
        self.show_card(AgentCard::Working { place: None });
        let weak = Rc::downgrade(&self);
        let job = self.assistant.borrow().as_ref().map(|a| {
            a.ask(text, move |place| {
                if let Some(host) = weak.upgrade()
                    && host.dock_agent.borrow().show_working(seq)
                {
                    host.show_card(AgentCard::Working { place });
                }
            })
        });
        let r = match job {
            Some(job) => job.await,
            None => Err(AgentDown),
        };
        let card = self.dock_agent.borrow_mut().finish(seq, r);
        if let Some(card) = card {
            self.show_card(card);
        }
    }

    /// One approve for approval `id` (only one the host put on the dock,
    /// and only once): agentd's answer, as the card that takes its place.
    async fn dock_approve(self: Rc<Self>, id: uuid::Uuid) -> Result<AgentCard, String> {
        self.dock_agent
            .borrow_mut()
            .approve(id)
            .map_err(str::to_owned)?;
        let r = self.agent_request(Request::Approve { id }).await;
        Ok(self.dock_agent.borrow_mut().settle(r))
    }

    /// One decline (Not now, Esc), as for [`dock_approve`](Self::dock_approve).
    /// Its answer isn't shown: the card is already gone.
    async fn dock_decline(self: Rc<Self>, id: uuid::Uuid) -> Result<(), String> {
        self.dock_agent
            .borrow_mut()
            .decline(id)
            .map_err(str::to_owned)?;
        let _ = self.agent_request(Request::Decline { id }).await;
        Ok(())
    }

    async fn agent_request(&self, req: Request) -> Result<pikko_ipc::Response, AgentDown> {
        let job = self.assistant.borrow().as_ref().map(|a| a.request(req));
        match job {
            Some(job) => job.await,
            None => Err(AgentDown),
        }
    }

    /// Undo of the change a card shows, once per change; never cancelled
    /// once sent. agentd's answer is the card that takes its place.
    async fn dock_undo(self: Rc<Self>, change_id: uuid::Uuid) -> Result<AgentCard, String> {
        let latest = self
            .dock_agent
            .borrow_mut()
            .undo(change_id)
            .map_err(str::to_owned)?;
        let job = self
            .assistant
            .borrow()
            .as_ref()
            .map(|a| a.undo(change_id, latest));
        let r = match job {
            Some(job) => job.await,
            None => Err(AgentDown),
        };
        Ok(self.dock_agent.borrow_mut().settle(r))
    }

    fn dock_window(&self) -> Option<(gtk4::Window, Option<WebView>)> {
        self.open
            .borrow()
            .iter()
            .find(|o| o.surface == Surface::Dock)
            .map(|o| (o.window.clone(), o.view.clone()))
    }

    /// A Super tap: the keyboard goes to the dock's ask bar, or, while the
    /// dock holds it, comes back.
    pub fn toggle_ask_bar(&self) {
        if self.dock_engaged.get() {
            self.release_dock_keyboard();
        } else {
            self.focus_ask_bar(None);
        }
    }

    /// Takes back the keyboard the host gave the dock (Esc, a second Super
    /// tap), telling the page. The screen comes back too, without waiting
    /// for the page (it may be stuck): the surface shrinks to the dock's
    /// strip and takes clicks only there; a page that is fine asks again
    /// for whatever room its card needs.
    pub fn release_dock_keyboard(&self) {
        if !self.dock_engaged.replace(false) {
            return;
        }
        if let Some((window, view)) = self.dock_window() {
            release_keyboard(&window);
            let width = window.default_width().max(1);
            window.set_default_size(width, DOCK_HEIGHT as i32);
            layer::set_input_rects(
                &window,
                &[pikko_bridge::Rect {
                    x: 0,
                    y: 0,
                    width: width.unsigned_abs(),
                    height: DOCK_HEIGHT,
                }],
            );
            if let Some(v) = &view {
                view::emit(v, &Event::KeyboardReleased);
            }
        }
    }

    /// Puts the keyboard in the dock's ask bar (a Super tap; "Ask to
    /// change"), with `placeholder` (the default one when `None`).
    pub fn focus_ask_bar(&self, placeholder: Option<String>) {
        let placeholder = placeholder.unwrap_or_else(|| ask_placeholder(None));
        *self.ask_placeholder.borrow_mut() = placeholder.clone();
        let Some((window, view)) = self.dock_window() else {
            return;
        };
        self.release_menubar_keyboard();
        self.dock_engaged.set(true);
        // labwc gives an on-demand surface the keyboard only on a click
        // (and takes it away when a surface goes from exclusive back to on
        // demand): hold it exclusively until the page gives it back
        // (`surface_release_keyboard`: Esc, a click outside the dock, which
        // the page catches while it holds the keyboard, or opening an app)
        // or the host takes it back (Esc seen here, a second Super tap).
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        if let Some(v) = &view {
            v.grab_focus();
            view::emit(v, &Event::AskBarFocus { placeholder });
        }
    }

    /// Super+D: the keyboard goes to the dock's first app (labwc's own
    /// show-desktop isn't bound), or, while the dock holds it, comes back.
    /// Held like the ask bar's: Esc, a click elsewhere or a second Super+D
    /// gives it back.
    pub fn focus_dock(&self) {
        if self.dock_engaged.get() {
            self.release_dock_keyboard();
            return;
        }
        let Some((window, view)) = self.dock_window() else {
            return;
        };
        self.release_menubar_keyboard();
        self.dock_engaged.set(true);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        if let Some(v) = &view {
            v.grab_focus();
            view::emit(v, &Event::KeyboardFocus);
        }
    }

    /// The menu bar the keyboard goes to: the main screen's.
    fn main_menubar(&self) -> Option<(gtk4::Window, Option<WebView>)> {
        let main = self.main_monitor();
        let open = self.open.borrow();
        let bars = || open.iter().filter(|o| o.surface == Surface::MenuBar);
        bars()
            .find(|o| main.is_some() && layer::layer_monitor(&o.window) == main)
            .or_else(|| bars().next())
            .map(|o| (o.window.clone(), o.view.clone()))
    }

    /// Super+M: the keyboard goes to the menu bar's Pikko menu, or, while
    /// the bar holds it, comes back. Until then the page takes every click
    /// on the screen (so a click elsewhere gives it back) and Esc, seen
    /// here first, always gives it back.
    pub fn focus_menu_bar(&self) {
        if self.menubar_engaged.borrow().is_some() {
            self.release_menubar_keyboard();
            return;
        }
        let Some((window, view)) = self.main_menubar() else {
            return;
        };
        self.release_dock_keyboard();
        *self.menubar_engaged.borrow_mut() = Some(window.clone());
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        if let Some(v) = &view {
            v.grab_focus();
            view::emit(v, &Event::KeyboardFocus);
        }
    }

    /// The page gave the keyboard back (`surface_release_keyboard`).
    fn menubar_released(&self, w: &gtk4::Window) {
        let mut engaged = self.menubar_engaged.borrow_mut();
        if engaged.as_ref() == Some(w) {
            *engaged = None;
        }
    }

    /// Takes back the keyboard the host gave the menu bar, telling the
    /// page. The screen comes back without waiting for the page: the bar
    /// shrinks to its strip and takes clicks only there.
    pub fn release_menubar_keyboard(&self) {
        let Some(window) = self.menubar_engaged.borrow_mut().take() else {
            return;
        };
        release_keyboard(&window);
        let width = window.default_width().max(1);
        window.set_default_size(width, MENU_BAR_HEIGHT as i32);
        layer::set_input_rects(
            &window,
            &[pikko_bridge::Rect {
                x: 0,
                y: 0,
                width: width.unsigned_abs(),
                height: MENU_BAR_HEIGHT,
            }],
        );
        let view = self
            .open
            .borrow()
            .iter()
            .find(|o| o.window == window)
            .and_then(|o| o.view.clone());
        if let Some(v) = &view {
            view::emit(v, &Event::KeyboardReleased);
        }
    }

    /// Super+E: the home folder (`file://$HOME`) in the default
    /// `inode/directory` app, started like any app (its own scope, the
    /// apps' socket).
    pub fn open_home(&self) {
        let home = glib::home_dir();
        glib::MainContext::default().spawn_local(async move {
            if let Err(e) = apps::open_file(&home).await {
                eprintln!("pikko-shell: the home folder didn't open: {e:?}");
            }
        });
    }

    /// Print: the main screen, saved to Pictures/Screenshots, and a
    /// notification that says so (its Open opens the file). The capture
    /// and the file are made off the main loop; the picture goes nowhere
    /// else.
    pub fn screenshot(self: &Rc<Self>) {
        let output = self
            .main_monitor()
            .and_then(|m| m.connector())
            .map(|c| c.to_string());
        let pictures = glib::user_special_dir(glib::UserDirectory::Pictures)
            .unwrap_or_else(|| glib::home_dir().join("Pictures"));
        let host = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let saved = gio::spawn_blocking(move || {
                let png = capture::screenshot(output.as_deref()).map_err(|e| e.to_string())?;
                screenshot::save(&pictures, &png, screenshot::now()).map_err(|e| e.to_string())
            })
            .await;
            let Some(host) = host.upgrade() else { return };
            match saved {
                Ok(Ok(path)) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    host.notifications.notify_own(
                        screenshot::saved_notification(&name),
                        move |action| {
                            if action != screenshot::OPEN_ACTION {
                                return;
                            }
                            let path = path.clone();
                            glib::MainContext::default().spawn_local(async move {
                                if let Err(e) = apps::open_file(&path).await {
                                    eprintln!("pikko-shell: the screenshot didn't open: {e:?}");
                                }
                            });
                        },
                    );
                }
                Ok(Err(e)) => {
                    eprintln!("pikko-shell: no screenshot: {e}");
                    host.notifications.notify(screenshot::failed_notification());
                }
                Err(_) => {
                    eprintln!("pikko-shell: no screenshot: the capture stopped");
                    host.notifications.notify(screenshot::failed_notification());
                }
            }
        });
    }

    /// What Esc does inside each surface, as a method (no key is bound to
    /// it): the command bar or panel on top closes; else a keyboard the
    /// host gave the menu bar or the dock comes back.
    pub fn close_top_surface(self: &Rc<Self>) {
        for surface in [
            Surface::CommandBar,
            Surface::ControlCentre,
            Surface::NotificationHistory,
        ] {
            if let Some((w, _)) = self.panel_entry(surface)
                && w.is_visible()
            {
                self.hide_panel(&w);
                return;
            }
        }
        self.release_menubar_keyboard();
        self.release_dock_keyboard();
    }

    /// Acts on a window the dock shows. A minimised window is brought back
    /// before it is raised.
    fn window_act(&self, id: u32, action: WindowAction) -> Result<(), String> {
        let minimised = {
            let windows = self.windows.borrow();
            let w = windows
                .all()
                .iter()
                .find(|w| w.id == id)
                .ok_or("That window is closed.")?;
            w.minimised
        };
        let cmds = match action {
            WindowAction::Activate if minimised => {
                vec![WlCommand::Unminimise(id), WlCommand::Activate(id)]
            }
            WindowAction::Activate => vec![WlCommand::Activate(id)],
            WindowAction::Minimise => vec![WlCommand::Minimise(id)],
            WindowAction::Maximise => vec![WlCommand::Maximise(id)],
            WindowAction::Close => vec![WlCommand::Close(id)],
        };
        for c in cmds {
            self.window_command(c);
        }
        Ok(())
    }

    /// The Wi-Fi networks for `surface`, with fresh tokens (its earlier
    /// ones stop working), sent to it as an `Event::Wifi` and returned as
    /// that event's data.
    async fn wifi_list(&self, surface: Surface) -> Result<Value, String> {
        let (enabled, aps) = nm::list().await?;
        let networks = self.wifi_tokens.borrow_mut().issue(surface, networks(&aps));
        let ev = Event::Wifi { enabled, networks };
        self.emit_to(surface, &ev);
        let mut v = serde_json::to_value(&ev).map_err(|e| e.to_string())?;
        Ok(v["data"].take())
    }

    /// Joins the network `token` stands for in `surface`'s latest list.
    async fn wifi_connect(&self, surface: Surface, token: &str) -> Result<Value, String> {
        let target = self
            .wifi_tokens
            .borrow()
            .resolve(surface, token)
            .cloned()
            .ok_or(STALE_WIFI_LIST)?;
        nm::connect(&target).await?;
        Ok(json!(true))
    }

    /// The command bar's search: what `text` finds in All mode, with fresh
    /// tokens for `surface` (its earlier ones stop working), sent to it as
    /// an `Event::Results` and returned as that event's data. A search
    /// that a newer one overtook shows nothing. Files are read off the main
    /// loop, within the name search's budget, one search at a time (one
    /// waiting at most: the newest). Nothing here goes to agentd or the
    /// network.
    async fn search(self: &Rc<Self>, surface: Surface, text: String) -> Result<Value, String> {
        let generation = match self.search_gen.get().wrapping_add(1) {
            0 => 1,
            n => n,
        };
        self.search_gen.set(generation);
        let query = clip(text.trim(), launcher::MAX_QUERY).to_owned();
        let home = glib::home_dir();
        let xbel = glib::user_data_dir().join("recently-used.xbel");
        if !self.file_turn(generation).await {
            return Err(SUPERSEDED.to_owned());
        }
        let (q, h) = (query.clone(), home.clone());
        let read = gio::spawn_blocking(move || {
            let recent = recent::recent_files(&xbel, RECENT_READ);
            let found = if q.chars().count() >= launcher::MIN_NAME_SEARCH {
                recent::name_search(&h, &q, SearchBudget::DEFAULT)
            } else {
                Vec::new()
            };
            (recent, found)
        })
        .await;
        self.pass_file_turn();
        let (recent, found) = read.unwrap_or_default();
        if self.search_gen.get() != generation {
            return Err(SUPERSEDED.to_owned());
        }
        let files = launcher::rank_files(&query, &recent, &found);
        let apps: Vec<Candidate> = apps::list()
            .into_iter()
            .map(|(id, name)| Candidate {
                id,
                name,
                keywords: Vec::new(),
            })
            .collect();
        let uses = launcher::load_uses(&launch_counts());
        let pinned = self.dock.borrow().pinned();
        let mut groups = launcher::all_groups(&Sources {
            query: &query,
            apps: &apps,
            uses: &uses,
            pinned: &pinned,
            files: &files,
            home: &home,
            answer: pikko_shell_core::calc::evaluate_now(&query),
        });
        // Files: the apps that open them, as GIO lists them.
        for (_, items) in &mut groups {
            for item in items.iter_mut() {
                if let Target::File(p) = &item.target {
                    item.open_with = apps::handlers(p, MAX_OPEN_WITH)
                        .into_iter()
                        .map(|(desktop_id, name)| OpenWithApp {
                            desktop_id,
                            name: plain_text(&name, launcher::MAX_TITLE),
                        })
                        .collect();
                }
            }
        }
        let groups = self.results.borrow_mut().issue(surface, groups);
        let ev = Event::Results {
            query_id: generation,
            groups,
        };
        self.emit_to(surface, &ev);
        let mut v = serde_json::to_value(&ev).map_err(|e| e.to_string())?;
        Ok(v["data"].take())
    }

    /// Opens the result `token` names in `surface`'s latest results.
    async fn search_open(self: &Rc<Self>, surface: Surface, token: &str) -> Result<Value, String> {
        let act = self
            .results
            .borrow()
            .act(surface, token, &ResultAction::Open)
            .map_err(str::to_owned)?;
        self.search_act(act).await
    }

    /// One of the Actions menu's entries on the result `token` names.
    async fn search_action(
        self: &Rc<Self>,
        surface: Surface,
        token: &str,
        action: &ResultAction,
    ) -> Result<Value, String> {
        let act = self
            .results
            .borrow()
            .act(surface, token, action)
            .map_err(str::to_owned)?;
        self.search_act(act).await
    }

    /// Does what a result's action does (already checked against what the
    /// host issued), then closes the bar; pinning keeps it open.
    async fn search_act(self: &Rc<Self>, act: Act) -> Result<Value, String> {
        let words = |e: apps::LaunchError| {
            if let apps::LaunchError::Failed(why) = &e {
                eprintln!("pikko-shell: didn't open: {why}");
            }
            e.words().to_owned()
        };
        match act {
            Act::Open(Target::App(id)) => {
                apps::launch(&id).await.map_err(words)?;
                count_launch(&id);
            }
            Act::Open(Target::File(path)) => apps::open_file(&path).await.map_err(words)?,
            Act::OpenWith(path, id) => apps::open_file_with(&path, &id).await.map_err(words)?,
            // The control centre opens on the bar's screen (and the bar,
            // one panel at a time, closes).
            Act::Open(Target::Setting(_)) => {
                let monitor = self
                    .panel_entry(Surface::CommandBar)
                    .and_then(|(w, _)| layer::layer_monitor(&w));
                self.open_panel(Surface::ControlCentre, monitor);
                return Ok(json!(true));
            }
            // Closed first: nothing of the bar stays over the lock or sleep.
            Act::Open(Target::Command(c)) => {
                self.close_command_bar();
                match c {
                    Command::Lock => lock::lock_now(),
                    Command::Sleep => logind::suspend().await.map_err(str::to_owned)?,
                }
                return Ok(json!(true));
            }
            Act::Open(Target::Answer(answer)) => copy_text(&answer),
            Act::CopyPath(path) => copy_text(&path.to_string_lossy()),
            Act::Pin(id) => {
                dock::pin(self.dock_settings.borrow().as_ref(), &id)?;
                return Ok(json!(true));
            }
        }
        self.close_command_bar();
        Ok(json!(true))
    }

    /// Closes (hides) the command bar, if it is open.
    fn close_command_bar(self: &Rc<Self>) {
        if let Some((w, _)) = self.panel_entry(Surface::CommandBar) {
            self.hide_panel(&w);
        }
    }

    /// Waits until search `generation` may read files: true to read now,
    /// false when a newer search replaced it (it reads nothing).
    async fn file_turn(&self, generation: u32) -> bool {
        let turn = self.file_search.borrow_mut().request(generation);
        match turn {
            Turn::Run => true,
            Turn::Wait { dropped } => {
                if let Some(old) = dropped
                    && let Some(tx) = self.file_turns.borrow_mut().remove(&old)
                {
                    let _ = tx.try_send(false);
                }
                let (tx, rx) = async_channel::bounded(1);
                self.file_turns.borrow_mut().insert(generation, tx);
                rx.recv().await.unwrap_or(false)
            }
        }
    }

    /// The search reading files is done: the one waiting reads next.
    fn pass_file_turn(&self) {
        loop {
            let next = self.file_search.borrow_mut().done();
            let Some(next) = next else { return };
            let tx = self.file_turns.borrow_mut().remove(&next);
            match tx {
                Some(tx) if tx.try_send(true).is_ok() => return,
                // Its search is gone: the turn goes on (never stuck).
                _ => continue,
            }
        }
    }

    /// Esc on the command bar (seen by the host first): true to let the
    /// page have it (its Actions menu or snippet editor is open: it closes
    /// that), with the bar closed anyway [`ESC_GRACE`] later unless the
    /// page says it closed (a held Esc's repeats don't put that off); false
    /// to close the bar now, as for a second Esc within a second.
    fn cmdbar_escape(self: &Rc<Self>, w: &gtk4::Window) -> bool {
        let press = self
            .esc_keys
            .borrow_mut()
            .press(std::time::Instant::now(), self.cmdbar_menu.get());
        match press {
            Escape::CloseNow => false,
            // A held Esc repeats: the first press's timer keeps running.
            Escape::PageFirst { start_timer: false } => true,
            Escape::PageFirst { start_timer: true } => {
                if let Some(t) = self.esc_timer.take() {
                    t.remove();
                }
                let host = Rc::downgrade(self);
                let w = w.downgrade();
                let timer = glib::timeout_add_local_once(ESC_GRACE, move || {
                    let Some(host) = host.upgrade() else { return };
                    // This timer is done; forget it rather than remove it.
                    let _done = host.esc_timer.take();
                    host.esc_keys.borrow_mut().timer_done();
                    if host.cmdbar_menu.get()
                        && let Some(w) = w.upgrade()
                    {
                        host.hide_panel(&w);
                    }
                });
                *self.esc_timer.borrow_mut() = Some(timer);
                true
            }
        }
    }

    /// The command bar's page says its Actions menu (or snippet editor)
    /// opened or closed.
    fn set_cmdbar_menu(&self, open: bool) {
        self.cmdbar_menu.set(open);
        if !open && let Some(t) = self.esc_timer.take() {
            t.remove();
            self.esc_keys.borrow_mut().timer_done();
        }
    }

    /// The command bar closed: no menu is open any more, its results stop
    /// working, and its page empties its field (`Results` with query_id 0)
    /// so it opens empty next time; nothing typed after it opens again is
    /// ever cleared.
    fn cmdbar_closed(&self) {
        self.set_cmdbar_menu(false);
        self.esc_keys.borrow_mut().reset();
        *self.cmdbar_query.borrow_mut() = (SearchMode::All, String::new());
        let groups = self
            .results
            .borrow_mut()
            .issue(Surface::CommandBar, Vec::new());
        self.emit_to(
            Surface::CommandBar,
            &Event::Results {
                query_id: 0,
                groups,
            },
        );
    }

    /// The command bar shows `mode`: a list in it changed (the clipboard,
    /// the windows), so it is sent again, matching what is typed.
    fn cmdbar_list_changed(self: &Rc<Self>, mode: SearchMode) {
        let visible = self
            .panel_entry(Surface::CommandBar)
            .is_some_and(|(w, _)| w.is_visible());
        let (shown, text) = self.cmdbar_query.borrow().clone();
        if !visible || shown != mode {
            return;
        }
        let ev = match mode {
            SearchMode::Clipboard => match self.clip_views(&text) {
                Ok(items) => Event::Clip { items },
                Err(_) => return,
            },
            SearchMode::Windows => Event::Windows {
                windows: self.window_list(&text),
            },
            _ => return,
        };
        self.emit_to(Surface::CommandBar, &ev);
    }

    /// Remembers what the command bar shows (`surface` is the bar).
    fn cmdbar_shows(&self, surface: Surface, mode: SearchMode, text: &str) {
        if surface == Surface::CommandBar {
            *self.cmdbar_query.borrow_mut() = (mode, text.to_owned());
        }
    }

    /// The clipboard items matching `text`, as the command bar shows them.
    fn clip_views(&self, text: &str) -> Result<Vec<pikko_bridge::ClipView>, String> {
        let items = self.clip_items.borrow();
        let items = items.as_ref().ok_or(NO_CLIPBOARD)?;
        Ok(clipboard::matching(items, text)
            .into_iter()
            .map(clipboard::view)
            .collect())
    }

    /// Clipboard mode's list (also the reply to `clip_list`).
    fn clip_list(&self, surface: Surface, text: &str) -> Result<Value, String> {
        self.cmdbar_shows(surface, SearchMode::Clipboard, text);
        let items = self.clip_views(text)?;
        Ok(json!({ "items": items }))
    }

    /// Item `id` of the clipboard history, if it is still there.
    fn clip_known(&self, id: u32) -> Result<(), String> {
        let items = self.clip_items.borrow();
        let items = items.as_ref().ok_or(NO_CLIPBOARD)?;
        if items.iter().any(|i| i.id == id) {
            Ok(())
        } else {
            Err(clipboard::ClipError::Gone.words().to_owned())
        }
    }

    /// Runs `f` on the user's snippets (read from
    /// `$XDG_CONFIG_HOME/pikko/snippets.json` the first time).
    fn with_snippets<T>(&self, f: impl FnOnce(&mut snippets::Store) -> T) -> T {
        let mut store = self.snippets.borrow_mut();
        let store = store.get_or_insert_with(|| {
            snippets::Store::load(glib::user_config_dir().join(snippets::SNIPPETS_FILE))
        });
        f(store)
    }

    /// Snippets mode's list (also the reply to `snippet_list`).
    fn snippet_list(&self, surface: Surface, text: &str) -> Value {
        self.cmdbar_shows(surface, SearchMode::Snippets, text);
        let items: Vec<SnippetView> = self.with_snippets(|s| {
            s.search(text)
                .into_iter()
                .map(|s| SnippetView {
                    id: s.id,
                    short: s.short.clone(),
                    text: s.text.clone(),
                })
                .collect()
        });
        json!({ "items": items })
    }

    /// "Paste": the snippet goes to the clipboard (through data control
    /// when the worker has it, else GTK's clipboard).
    fn snippet_copy(&self, id: u32) -> Result<Value, String> {
        let text = self
            .with_snippets(|s| s.get(id).map(|s| s.text.clone()))
            .ok_or(SnippetError::Gone.words())?;
        if self.clip_items.borrow().is_some() {
            self.window_command(WlCommand::CopyText(text));
        } else {
            copy_text(&text);
        }
        Ok(json!(true))
    }

    /// The app windows matching `text`, as Windows mode shows them, named
    /// after the installed apps the dock already read. Never read here, on
    /// the main loop: until they are (off the main loop, once), windows go
    /// by their app ids, and the list is sent again when the names come.
    fn window_list(self: &Rc<Self>, text: &str) -> Vec<WindowView> {
        let windows = self.windows.borrow();
        let dock = self.dock.borrow();
        if let Some(apps) = dock.cached_installed() {
            return window_views(windows.all(), apps, text);
        }
        drop(dock);
        if !self.apps_loading.replace(true) {
            let host = Rc::downgrade(self);
            glib::MainContext::default().spawn_local(async move {
                let read = gio::spawn_blocking(|| (apps::installed(), apps::launchable())).await;
                let Some(host) = host.upgrade() else { return };
                host.apps_loading.set(false);
                if let Ok(apps) = read {
                    host.dock.borrow_mut().prime(apps);
                    host.cmdbar_list_changed(SearchMode::Windows);
                }
            });
        }
        window_views(windows.all(), &[], text)
    }

    /// The command bar's AI chat: one ask, its answer as the reply (the
    /// page threads them). Where it runs, as agentd names it, goes to the
    /// bar as `agent_card` Working events. Only the text typed in AI chat
    /// is sent. An answer that asks first is queued on the dock too, where
    /// approvals are answered.
    async fn cmdbar_ask(self: Rc<Self>, text: String) -> Result<Value, String> {
        let weak = Rc::downgrade(&self);
        let job = self.assistant.borrow().as_ref().map(|a| {
            a.ask(text, move |place| {
                if let Some(host) = weak.upgrade() {
                    host.emit_to(
                        Surface::CommandBar,
                        &Event::AgentCard(AgentCard::Working { place }),
                    );
                }
            })
        });
        let r = match job {
            Some(job) => job.await,
            None => Err(AgentDown),
        };
        // An approval goes to the dock's queue: never in front of, nor in
        // place of, the card the dock shows, and outside its asks' sequence
        // (no older answer of the dock's can replace it).
        let answer = self.dock_agent.borrow_mut().chat(r);
        if let Some(card) = answer.queue {
            self.emit_to(Surface::Dock, &Event::AgentCardQueued(card));
        }
        serde_json::to_value(answer.reply).map_err(|e| e.to_string())
    }

    /// The web views open now (the test hooks look into them).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn web_views(&self) -> Vec<WebView> {
        self.open
            .borrow()
            .iter()
            .filter_map(|o| o.view.clone())
            .collect()
    }

    /// The indicator's label as shown.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn indicator_label(&self) -> &'static str {
        self.indicator.get().label()
    }

    /// The ask bar's placeholder as last given to the dock.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn ask_placeholder(&self) -> String {
        self.ask_placeholder.borrow().clone()
    }

    /// Starts the Wayland worker on the shell's own display (the session's
    /// trusted socket, from trusted.env) and keeps [`Host::toplevels`]
    /// up to date from its events.
    pub fn start_wayland_worker(self: &Rc<Self>) {
        // Test hooks only: the worker may use another compositor than GTK
        // (the rig kills that one to check the disconnect path).
        #[cfg(feature = "test-hooks")]
        let display = std::env::var("PIKKO_TEST_WL_DISPLAY")
            .ok()
            .filter(|d| !d.is_empty())
            .or_else(|| std::env::var("WAYLAND_DISPLAY").ok());
        #[cfg(not(feature = "test-hooks"))]
        let display = std::env::var("WAYLAND_DISPLAY").ok();
        let display = match display {
            Some(d) if !d.is_empty() => d,
            _ => {
                eprintln!("pikko-shell: WAYLAND_DISPLAY is not set; windows are not tracked");
                return;
            }
        };
        let pins = glib::user_data_dir().join(clipboard::PINS_FILE);
        let (handle, events) = Worker::spawn(&display, Some(pins));
        *self.wl.borrow_mut() = Some(handle);
        // Night light that was on stays on.
        if self.control.borrow().night_light {
            self.apply_night_light();
        }
        let host = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            // Disconnected, or the channel closed (the thread never started
            // or died): either way the worker is gone.
            while let Ok(event) = events.recv().await {
                let Some(host) = host.upgrade() else {
                    return;
                };
                match event {
                    WlEvent::Toplevel(ev) => {
                        host.windows.borrow_mut().apply(ev);
                        host.front_changed();
                        host.cmdbar_list_changed(SearchMode::Windows);
                    }
                    WlEvent::Gamma(infos) => *host.gamma.borrow_mut() = infos,
                    WlEvent::Clip(items) => {
                        *host.clip_items.borrow_mut() = Some(items);
                        host.cmdbar_list_changed(SearchMode::Clipboard);
                    }
                    WlEvent::Heads(heads) => host.heads_changed(heads),
                    WlEvent::Disconnected => break,
                }
            }
            if let Some(host) = host.upgrade() {
                host.wayland_gone();
            }
        });
    }

    /// The worker ended: its windows can no longer be seen or acted on, so
    /// they are forgotten (no ghost windows) and commands go nowhere. The
    /// worker does not come back; the session restarts the shell with the
    /// compositor.
    fn wayland_gone(&self) {
        eprintln!("pikko-shell: Wayland worker disconnected; windows are no longer tracked");
        self.windows.borrow_mut().clear();
        *self.wl.borrow_mut() = None;
        *self.clip_items.borrow_mut() = None;
        self.front_changed();
    }

    /// The app windows open now, in the order they were first seen.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn toplevels(&self) -> Vec<Toplevel> {
        self.windows.borrow().all().to_vec()
    }

    /// Asks the compositor to act on a window (ignored while there is no
    /// worker, or for a window that is gone).
    pub fn window_command(&self, cmd: WlCommand) {
        if let Some(wl) = self.wl.borrow().as_ref() {
            wl.send(cmd);
        }
    }

    /// The bridge handler of the first open surface of this kind, or one
    /// with no window when none is open (the test hooks' `CallAs`).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn handler_for(self: &Rc<Self>, surface: Surface) -> Handler {
        let window = self
            .open
            .borrow()
            .iter()
            .find(|o| o.surface == surface)
            .map(|o| o.window.downgrade());
        handler(Rc::downgrade(self), surface, window)
    }

    /// What is open, for the test hooks.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn surfaces(&self) -> Vec<SurfaceInfo> {
        let wallpapers = self.wallpapers.borrow();
        let wallpapers = wallpapers.iter().map(|w| SurfaceInfo {
            kind: "wallpaper".to_owned(),
            output: w.output(),
            visible: w.window().is_mapped(),
            has_view: false,
        });
        let prompt = secret_prompt::current().map(|w| SurfaceInfo {
            kind: "secret_prompt".to_owned(),
            output: layer::layer_monitor(&w)
                .and_then(|m| m.connector())
                .map(|c| c.to_string())
                .unwrap_or_default(),
            visible: w.is_mapped(),
            has_view: false,
        });
        self.open
            .borrow()
            .iter()
            .map(|o| SurfaceInfo {
                kind: serde_json::to_value(o.surface)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                output: layer::layer_monitor(&o.window)
                    .and_then(|m| m.connector())
                    .map(|c| c.to_string())
                    .unwrap_or_default(),
                visible: o.window.is_mapped(),
                has_view: o.view.is_some(),
            })
            .chain(wallpapers)
            .chain(prompt)
            .collect()
    }
}

/// The bridge handler for one surface's view. `window` is the surface's
/// window (weak: the handler must not keep it, or the host, alive).
pub fn handler(
    host: Weak<Host>,
    surface: Surface,
    window: Option<glib::WeakRef<gtk4::Window>>,
) -> Handler {
    Rc::new(move |envelope| {
        let window = window.as_ref().and_then(glib::WeakRef::upgrade);
        let host = host.upgrade();
        async move { handle(host, surface, envelope.body, window).await }.boxed_local()
    })
}

const NOT_OPEN: &str = "This surface isn't open.";
/// The screens' calls in a shell that doesn't arrange them (test builds).
const NOT_ARRANGING: &str = "Pikko isn't arranging the screens here.";
/// A search that a newer one overtook (its results are never shown).
const SUPERSEDED: &str = "A newer search took its place.";
/// How many recent files are read for a search, and how many apps a file
/// may be opened with.
const RECENT_READ: usize = 50;
const MAX_OPEN_WITH: usize = 6;

/// `s` cut to at most `max` bytes, at a character boundary.
fn clip(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// `$XDG_STATE_HOME/pikko/launch-counts.json` (`~/.local/state` by default).
fn launch_counts() -> std::path::PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
        .join(launcher::COUNTS_FILE)
}

/// One more launch of `desktop_id` from Pikko (the command bar ranks apps
/// by it).
fn count_launch(desktop_id: &str) {
    if let Err(e) = launcher::record_use(&launch_counts(), desktop_id) {
        eprintln!("pikko-shell: launch not counted: {e}");
    }
}

/// `text` to the clipboard (the shell's own surfaces hold the keyboard
/// when this is asked, so the compositor takes it).
fn copy_text(text: &str) {
    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}
/// An approve or decline from anywhere but the dock.
const NOT_ON_DOCK: &str = "Approvals are answered on the dock.";
/// For things a later part of Pikko adds.
const NOT_YET: &str = "That isn't in this preview of Pikko yet.";
/// A Wi-Fi token that isn't in the surface's latest list.
const STALE_WIFI_LIST: &str = "That list of networks is out of date. Look again.";
/// "Where the AI may run" is the control centre's.
const NOT_IN_CONTROL_CENTRE: &str = "That choice is in the control centre.";
const NOT_SWITCHED_AI: &str = "Pikko couldn't change where the AI may run. Try again.";
const NO_TIERS: &str = "Pikko couldn't read what the AI does without asking.";
/// An action on a notification that closed, or that it doesn't have.
const NOTIFICATION_GONE: &str = "That notification is gone.";
/// `surface_menu` from a surface whose menus the host doesn't follow.
const NO_MENU: &str = "Only the command bar tells the shell about its menus.";
/// The compositor gives the shell no data control (or the worker ended).
const NO_CLIPBOARD: &str = "Pikko can't see the clipboard right now.";
/// A search in AI chat mode (the page asks with agent_ask instead).
const ASK_WITH_ENTER: &str = "In AI chat, press Enter to ask.";

async fn handle(
    host: Option<Rc<Host>>,
    surface: Surface,
    call: Call,
    window: Option<gtk4::Window>,
) -> Result<Value, String> {
    match call {
        Call::SurfaceReady => {
            match (&host, &window, surface) {
                (Some(host), Some(w), Surface::MenuBar) => host.menubar_ready(w),
                (Some(host), Some(w), Surface::Dock) => host.dock_ready(w),
                (
                    Some(host),
                    Some(_),
                    Surface::ControlCentre | Surface::NotificationHistory | Surface::CommandBar,
                ) => {
                    host.panel_opened(surface);
                }
                (Some(host), Some(_), Surface::Banners) => {
                    host.emit_to(Surface::Banners, &host.notifications.banners());
                }
                (Some(host), Some(_), Surface::Osd) => host.osd_page_ready(),
                (Some(host), Some(_), Surface::Dialog) => host.card_changed(),
                _ => {}
            }
            Ok(json!(true))
        }
        Call::SurfaceSetInputRects { rects } => {
            let w = window.ok_or(NOT_OPEN)?;
            layer::set_input_rects(&w, &rects);
            Ok(json!(true))
        }
        Call::SurfaceRequestHeight { px } => {
            let w = window.ok_or(NOT_OPEN)?;
            let height = i32::try_from(px.clamp(1, max_height(&w))).unwrap_or(4096);
            w.set_default_size(w.default_width(), height);
            Ok(json!(true))
        }
        Call::SurfaceClose => {
            let w = window.ok_or(NOT_OPEN)?;
            w.close();
            Ok(json!(true))
        }
        // Only the command bar has a menu the host follows.
        Call::SurfaceMenu { .. } if surface != Surface::CommandBar => Err(NO_MENU.to_owned()),
        Call::SurfaceMenu { open } => {
            if let Some(host) = &host {
                host.set_cmdbar_menu(open);
            }
            Ok(json!(true))
        }
        Call::SurfaceReleaseKeyboard => {
            let w = window.ok_or(NOT_OPEN)?;
            release_keyboard(&w);
            match (&host, surface) {
                (Some(host), Surface::Dock) => host.dock_engaged.set(false),
                (Some(host), Surface::MenuBar) => host.menubar_released(&w),
                _ => {}
            }
            Ok(json!(true))
        }
        // The command bar's AI chat: the answer is the reply.
        Call::AgentAsk { text } if surface == Surface::CommandBar => {
            let host = host.ok_or(NOT_OPEN)?;
            host.cmdbar_ask(text).await
        }
        Call::AgentAsk { text } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.dock_ask(text).await;
            Ok(json!(true))
        }
        // Approval cards are the dock's: only the dock answers them.
        Call::AgentApprove { .. } | Call::AgentDecline { .. } if surface != Surface::Dock => {
            Err(NOT_ON_DOCK.to_owned())
        }
        Call::AgentApprove { id } => {
            let host = host.ok_or(NOT_OPEN)?;
            let card = host.dock_approve(id).await?;
            serde_json::to_value(card).map_err(|e| e.to_string())
        }
        Call::AgentDecline { id } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.dock_decline(id).await.map(|()| json!(true))
        }
        Call::AgentUndo { change_id } => {
            let host = host.ok_or(NOT_OPEN)?;
            let card = host.dock_undo(change_id).await?;
            serde_json::to_value(card).map_err(|e| e.to_string())
        }
        Call::AgentStartAssistant => systemd::start_agentd()
            .await
            .map(|()| json!(true))
            .map_err(str::to_owned),
        Call::AgentSetDeviceOnly { .. } if surface != Surface::ControlCentre => {
            Err(NOT_IN_CONTROL_CENTRE.to_owned())
        }
        Call::AgentSetDeviceOnly { on } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.set_device_only(on).await
        }
        Call::AgentTiers => {
            let host = host.ok_or(NOT_OPEN)?;
            host.agent_tiers().await
        }
        // History (Task 28) wires this.
        Call::AgentHistory => Err(NOT_YET.to_owned()),
        Call::AppsList => Ok(Value::Array(
            apps::list()
                .into_iter()
                .map(|(desktop_id, name)| json!({"desktop_id": desktop_id, "name": name}))
                .collect(),
        )),
        Call::AppsLaunch { desktop_id } => apps::launch(&desktop_id)
            .await
            .map(|()| {
                count_launch(&desktop_id);
                json!(true)
            })
            .map_err(|e| {
                if let apps::LaunchError::Failed(why) = &e {
                    eprintln!("pikko-shell: {desktop_id} didn't start: {why}");
                }
                e.words().to_owned()
            }),
        Call::WindowsAct { id, action } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.window_act(id, action)?;
            // Switching from the command bar: the bar gets out of the way.
            if surface == Surface::CommandBar && action == WindowAction::Activate {
                host.close_command_bar();
            }
            Ok(json!(true))
        }
        Call::WindowsList => {
            let host = host.ok_or(NOT_OPEN)?;
            host.cmdbar_shows(surface, SearchMode::Windows, "");
            Ok(json!({ "windows": host.window_list("") }))
        }
        Call::ShellOpen { target } => shell_open(host.as_ref(), target, window.as_ref()),
        Call::PowerRequest { action } => match action {
            // Task 29 puts the full flow (apps asked to close, a
            // confirmation) in front of this.
            PowerAction::LogOut => logind::log_out()
                .await
                .map(|()| json!(true))
                .map_err(str::to_owned),
            // The menu bar's Lock: the same lock as Super+L.
            PowerAction::Lock => {
                lock::lock_now();
                Ok(json!(true))
            }
            PowerAction::Restart | PowerAction::ShutDown | PowerAction::Sleep => {
                Err(NOT_YET.to_owned())
            }
        },
        Call::NetWifiList => {
            let host = host.ok_or(NOT_OPEN)?;
            host.wifi_list(surface).await
        }
        Call::NetWifiSetEnabled { on } => nm::set_enabled(on)
            .await
            .map(|()| json!(true))
            .map_err(str::to_owned),
        Call::NetWifiConnect { ap_token } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.wifi_connect(surface, &ap_token).await
        }
        // The control centre's switches and sliders: the user acting
        // directly. None of these goes to agentd.
        Call::BtSetPowered { on } => {
            let host = host.ok_or(NOT_OPEN)?;
            bluez::set_powered(on).await.map_err(str::to_owned)?;
            host.control.borrow_mut().bluetooth = Some(on);
            host.control_changed();
            Ok(json!(true))
        }
        Call::SoundSetVolume { percent } => {
            let host = host.ok_or(NOT_OPEN)?;
            sound::set_volume(percent).await.map_err(str::to_owned)?;
            host.control.borrow_mut().volume = Some(percent.min(100));
            Ok(json!(true))
        }
        Call::SoundSetOutput { node } => {
            let host = host.ok_or(NOT_OPEN)?;
            let listed = host.control.borrow().outputs.clone();
            sound::set_output(node, &listed)
                .await
                .map_err(str::to_owned)?;
            host.refresh_control(false);
            Ok(json!(true))
        }
        Call::DisplaySetBrightness { percent } => {
            let host = host.ok_or(NOT_OPEN)?;
            let shown = brightness::set(percent).await.map_err(str::to_owned)?;
            host.control.borrow_mut().brightness = Some(shown);
            Ok(json!(shown))
        }
        Call::DisplayNightLight { on } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.set_night_light(on);
            Ok(json!(true))
        }
        Call::FocusSet { on } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.set_focus(on);
            Ok(json!(true))
        }
        // Banners and the history panel: the user acting on a notification
        // by the id the host gave it.
        Call::NotifyDismiss { id } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.notifications.dismiss(id);
            Ok(json!(true))
        }
        Call::NotifyAction { id, action } => {
            let host = host.ok_or(NOT_OPEN)?;
            if host.notifications.invoke(id, &action) {
                Ok(json!(true))
            } else {
                Err(NOTIFICATION_GONE.to_owned())
            }
        }
        Call::NotifyClearAll => {
            let host = host.ok_or(NOT_OPEN)?;
            host.notifications.clear_all();
            Ok(json!(true))
        }
        // The command bar: what is typed stays in the shell (AI chat sends
        // its asks with agent_ask, never as a search).
        Call::SearchQuery { text, mode } => {
            let host = host.ok_or(NOT_OPEN)?;
            let text = clip(text.trim(), launcher::MAX_QUERY).to_owned();
            match mode {
                SearchMode::All => {
                    host.cmdbar_shows(surface, mode, &text);
                    host.search(surface, text).await
                }
                SearchMode::Clipboard => host.clip_list(surface, &text),
                SearchMode::Snippets => Ok(host.snippet_list(surface, &text)),
                SearchMode::Windows => {
                    host.cmdbar_shows(surface, mode, &text);
                    Ok(json!({ "windows": host.window_list(&text) }))
                }
                SearchMode::AiChat => Err(ASK_WITH_ENTER.to_owned()),
            }
        }
        Call::SearchOpen { token } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.search_open(surface, &token).await
        }
        Call::SearchAction { token, action } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.search_action(surface, &token, &action).await
        }
        // Clipboard mode: by the ids of the latest list; the contents
        // never come from (or go back to) the page but as plain text shown.
        Call::ClipList => {
            let host = host.ok_or(NOT_OPEN)?;
            host.clip_list(surface, "")
        }
        Call::ClipPin { id, on } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.clip_known(id)?;
            host.window_command(WlCommand::ClipPin(id, on));
            Ok(json!(true))
        }
        Call::ClipCopy { id } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.clip_known(id)?;
            host.window_command(WlCommand::ClipCopy(id));
            Ok(json!(true))
        }
        Call::SnippetList => {
            let host = host.ok_or(NOT_OPEN)?;
            Ok(host.snippet_list(surface, ""))
        }
        Call::SnippetSave { id, short, text } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.with_snippets(|s| s.save(id, &short, &text))
                .map(|id| json!(id))
                .map_err(|e| e.words().to_owned())
        }
        Call::SnippetDelete { id } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.with_snippets(|s| s.delete(id))
                .map(|()| json!(true))
                .map_err(|e| e.words().to_owned())
        }
        Call::SnippetCopy { id } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.snippet_copy(id)
        }
        // The first-plug card: by the connector name it was given, checked
        // against the screens plugged in now.
        Call::DisplaysChoose { head, choice } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.displays_choose(&head, choice)
        }
        Call::DisplaysMakeMain { head } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.arrange(|s| s.make_main(&head))
        }
        Call::DisplaysSide { head, side } => {
            let host = host.ok_or(NOT_OPEN)?;
            host.arrange(|s| s.set_side(&head, side))
        }
    }
}

/// The tallest a surface may grow: its screen, less the menu bar for a
/// surface along the bottom (the dock grows upwards to it, never over it).
fn max_height(w: &gtk4::Window) -> u32 {
    let Some(screen) = layer::layer_monitor(w).map(|m| m.geometry().height()) else {
        return 4096;
    };
    let spec = layer::layer_spec(w);
    let from_bottom = spec.is_some_and(|s| s.anchors.bottom && !s.anchors.top);
    let reserved = if from_bottom {
        MENU_BAR_HEIGHT as i32
    } else {
        0
    };
    u32::try_from(screen - reserved).unwrap_or(1).clamp(1, 4096)
}

/// The surface goes back to its own keyboard mode (on demand for the
/// dock), so a click on a window takes the keyboard again.
fn release_keyboard(w: &gtk4::Window) {
    if let Some(spec) = layer::layer_spec(w) {
        w.set_keyboard_mode(spec.keyboard);
    }
}

fn shell_open(
    host: Option<&Rc<Host>>,
    target: ShellTarget,
    window: Option<&gtk4::Window>,
) -> Result<Value, String> {
    match target {
        ShellTarget::About => Ok(json!({
            "name": ABOUT_NAME,
            "version": env!("CARGO_PKG_VERSION"),
        })),
        // "Ask to change": the ask bar names the app in front in its
        // placeholder. The name stays in the shell; nothing goes to agentd.
        ShellTarget::AskBar => {
            let host = host.ok_or(NOT_OPEN)?;
            let placeholder = ask_placeholder(host.menubar.borrow().front_name());
            host.focus_ask_bar(Some(placeholder));
            Ok(json!(true))
        }
        // On the screen of the menu bar it was asked from.
        ShellTarget::ControlCentre => {
            let host = host.ok_or(NOT_OPEN)?;
            host.toggle_control_centre(window.and_then(layer::layer_monitor));
            Ok(json!(true))
        }
        // The clock: the history, on its menu bar's screen.
        ShellTarget::Notifications => {
            let host = host.ok_or(NOT_OPEN)?;
            host.toggle_notifications(window.and_then(layer::layer_monitor));
            Ok(json!(true))
        }
        // The dock's All apps: on the screen in use.
        ShellTarget::CommandBar => {
            let host = host.ok_or(NOT_OPEN)?;
            host.toggle_command_bar();
            Ok(json!(true))
        }
        ShellTarget::BinWindow | ShellTarget::WallpaperPicker => Err(NOT_YET.to_owned()),
    }
}
