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
use pikko_bridge::{Call, Event, IndicatorKind, PowerAction, ShellTarget, Surface};
use pikko_shell_core::menubar::{ABOUT_NAME, ask_placeholder};
use pikko_shell_core::test_state::SurfaceInfo;
use pikko_shell_core::toplevel::Toplevels;
use serde_json::{Value, json};
use webkit6::WebView;
use webkit6::prelude::*;

pub use pikko_web_host::{layer, scheme, view};

use crate::assistant::{self, Assistant};
use crate::native::wallpaper::{MENU_BAR_HEIGHT, WallpaperSurface, Wallpapers};
use crate::services::clock::{self, ClockNews};
use crate::services::{logind, status};
use crate::surfaces::menubar::{self, MenuBarState};
use crate::wl::{Toplevel, WlCommand, WlEvent, Worker, WorkerHandle};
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
    /// Screens whose connector name hasn't arrived yet (their menu bar
    /// opens when it does).
    unnamed: RefCell<Vec<gdk::Monitor>>,
    /// What every menu bar shows, and the AI indicator.
    menubar: RefCell<MenuBarState>,
    indicator: Cell<IndicatorKind>,
    /// agentd's client and its runtime.
    assistant: RefCell<Option<Assistant>>,
    /// The ask bar's placeholder: "Ask to change {app}" after the menu bar's
    /// "Ask to change". It stays in the shell; agentd never sees it.
    ask_placeholder: RefCell<String>,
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
            unnamed: RefCell::new(Vec::new()),
            menubar: RefCell::new(MenuBarState::default()),
            indicator: Cell::new(IndicatorKind::Off),
            assistant: RefCell::new(None),
            ask_placeholder: RefCell::new(ask_placeholder(None)),
            clock_settings: RefCell::new(None),
            clock_zone: RefCell::new(None),
            clock_timer: RefCell::new(None),
            app_monitor: RefCell::new(None),
            glass_version: Cell::new(0),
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
        let view = self.views.borrow_mut().create(surface);
        view::bridge_attach(
            &view,
            surface,
            handler(Rc::downgrade(self), surface, Some(window.downgrade())),
        );
        window.set_child(Some(&view));
        view::present_when_loaded(&view, &window);

        let host: Weak<Host> = Rc::downgrade(self);
        window.connect_close_request(move |w| {
            if let Some(host) = host.upgrade() {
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

    /// Keeps a wallpaper (`wallpapers`) and a menu bar (`menubars`) on
    /// every screen: attaches them to the screens there are now, then
    /// follows plugging and unplugging.
    pub fn watch_outputs(self: &Rc<Self>, wallpapers: bool, menubars: bool) {
        self.wallpapers_on.set(wallpapers);
        self.menubars_on.set(menubars);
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
                    self.open_web(
                        Surface::MenuBar,
                        &menubar::spec(monitor),
                        (width, MENU_BAR_HEIGHT as i32),
                        &menubar::query(&connector),
                    );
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
            }
        });

        let host = Rc::downgrade(self);
        let apps = gio::AppInfoMonitor::get();
        apps.connect_changed(move |_| {
            if let Some(host) = host.upgrade() {
                host.menubar.borrow_mut().forget_apps();
                host.front_changed();
            }
        });
        *self.app_monitor.borrow_mut() = Some(apps);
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

    /// Starts following agentd for the AI indicator (and keeps the one
    /// agentd client for later use).
    pub fn start_assistant(self: &Rc<Self>) {
        let host = Rc::downgrade(self);
        let assistant = assistant::start(move |kind| {
            if let Some(host) = host.upgrade() {
                host.set_indicator(kind);
            }
        });
        *self.assistant.borrow_mut() = assistant;
    }

    fn set_indicator(&self, kind: IndicatorKind) {
        if self.indicator.replace(kind) != kind {
            let ev = Event::Indicator { state: kind.view() };
            self.emit_to(Surface::MenuBar, &ev);
        }
    }

    /// The indicator's label as shown.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn indicator_label(&self) -> &'static str {
        self.indicator.get().label()
    }

    /// The ask bar's placeholder now (the dock shows it, Task 13).
    #[allow(dead_code)]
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
        let (handle, events) = Worker::spawn(&display);
        *self.wl.borrow_mut() = Some(handle);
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
                    }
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
        self.front_changed();
    }

    /// The app windows open now, in the order they were first seen.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub fn toplevels(&self) -> Vec<Toplevel> {
        self.windows.borrow().all().to_vec()
    }

    /// Asks the compositor to act on a window (ignored while there is no
    /// worker, or for a window that is gone).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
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
/// For things a later part of Pikko adds.
const NOT_YET: &str = "That isn't in this preview of Pikko yet.";

async fn handle(
    host: Option<Rc<Host>>,
    surface: Surface,
    call: Call,
    window: Option<gtk4::Window>,
) -> Result<Value, String> {
    match call {
        Call::SurfaceReady => {
            if let (Some(host), Some(w), Surface::MenuBar) = (&host, &window, surface) {
                host.menubar_ready(w);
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
            let height = i32::try_from(px.clamp(1, 4096)).unwrap_or(4096);
            w.set_default_size(w.default_width(), height);
            Ok(json!(true))
        }
        Call::SurfaceClose => {
            let w = window.ok_or(NOT_OPEN)?;
            w.close();
            Ok(json!(true))
        }
        // The agentd client is pikko_shell_core::agent (Task 9); the dock wires
        // these calls to it (Task 13).
        Call::AgentAsk { .. }
        | Call::AgentApprove { .. }
        | Call::AgentDecline { .. }
        | Call::AgentUndo { .. }
        | Call::AgentStartAssistant
        | Call::AgentSetDeviceOnly { .. }
        | Call::AgentTiers
        | Call::AgentHistory => Err("Pikko's assistant isn't connected yet.".to_owned()),
        Call::ShellOpen { target } => shell_open(host.as_deref(), target),
        Call::PowerRequest { action } => match action {
            // Task 29 puts the full flow (apps asked to close, a
            // confirmation) in front of this.
            PowerAction::LogOut => logind::log_out()
                .await
                .map(|()| json!(true))
                .map_err(str::to_owned),
            PowerAction::Restart
            | PowerAction::ShutDown
            | PowerAction::Lock
            | PowerAction::Sleep => Err(NOT_YET.to_owned()),
        },
    }
}

fn shell_open(host: Option<&Host>, target: ShellTarget) -> Result<Value, String> {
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
            *host.ask_placeholder.borrow_mut() = placeholder;
            Ok(json!(true))
        }
        ShellTarget::ControlCentre
        | ShellTarget::Notifications
        | ShellTarget::CommandBar
        | ShellTarget::BinWindow
        | ShellTarget::WallpaperPicker => Err(NOT_YET.to_owned()),
    }
}
