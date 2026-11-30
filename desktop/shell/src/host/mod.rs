//! The shell host: every open surface, its window and its web view. Views
//! come from one [`ShellViews`] (one context, one web process); pages come
//! from the embedded UI over `pikko://`. Surfaces exist only while open.
//!
//! The web hosting itself lives in the `pikko-web-host` crate (shared with
//! the lock screen and the greeter); it is re-exported here as `host::scheme`,
//! `host::view` and `host::layer`.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use futures_util::FutureExt;
use gtk4::prelude::*;
use gtk4::{gio, glib};
use pikko_bridge::{Call, Surface};
use pikko_shell_core::test_state::SurfaceInfo;
use pikko_shell_core::toplevel::Toplevels;
use serde_json::{Value, json};
use webkit6::WebView;
use webkit6::prelude::*;

pub use pikko_web_host::{layer, scheme, view};

use crate::native::wallpaper::{WallpaperSurface, Wallpapers};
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
        view::bridge_attach(&view, surface, handler(surface, Some(window.downgrade())));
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

    /// Keeps one wallpaper on every screen: attaches the screens there are
    /// now, then follows plugging and unplugging.
    pub fn watch_outputs(self: &Rc<Self>) {
        let Some(display) = gtk4::gdk::Display::default() else {
            return;
        };
        let monitors = display.monitors();
        self.sync_wallpapers(&monitors);
        let host = Rc::downgrade(self);
        monitors.connect_items_changed(move |list, _, _, _| {
            if let Some(host) = host.upgrade() {
                host.sync_wallpapers(list);
            }
        });
    }

    fn sync_wallpapers(&self, monitors: &gio::ListModel) {
        let current: Vec<gtk4::gdk::Monitor> = monitors
            .iter::<gtk4::gdk::Monitor>()
            .filter_map(Result::ok)
            .collect();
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
                .any(|w| w.monitor() == &monitor)
            {
                let w = Wallpapers::attach(&self.app, &monitor);
                self.wallpapers.borrow_mut().push(w);
            }
        }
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
                    WlEvent::Toplevel(ev) => host.windows.borrow_mut().apply(ev),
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
    pub fn handler_for(&self, surface: Surface) -> Handler {
        let window = self
            .open
            .borrow()
            .iter()
            .find(|o| o.surface == surface)
            .map(|o| o.window.downgrade());
        handler(surface, window)
    }

    /// What is open, for the test hooks.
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
/// window (weak: the handler must not keep it alive).
pub fn handler(surface: Surface, window: Option<glib::WeakRef<gtk4::Window>>) -> Handler {
    Rc::new(move |envelope| {
        let window = window.as_ref().and_then(glib::WeakRef::upgrade);
        async move { handle(surface, envelope.body, window) }.boxed_local()
    })
}

const NOT_OPEN: &str = "This surface isn't open.";

fn handle(_surface: Surface, call: Call, window: Option<gtk4::Window>) -> Result<Value, String> {
    match call {
        Call::SurfaceReady => Ok(json!(true)),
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
    }
}
