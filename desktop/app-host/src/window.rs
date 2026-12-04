//! One app window: an undecorated `gtk::ApplicationWindow` (the compositor
//! draws the 40 px title bar) with one web view at `pikko://app/<page>/`,
//! a title the page sets, and a focus that returns to the page.
//!
//! The window shows only after `LoadEvent::Finished` (no white flash). While
//! the app is hidden its view is destroyed (the web process exits with the
//! last one); the window keeps its size, and the state the page kept with
//! `app_save_state`, which the page's next `app_ready` gets back.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use futures_util::FutureExt;
use gtk4::glib;
use gtk4::prelude::*;
use pikko_app_bridge::roots::Roots;
use pikko_app_bridge::token::TokenTable;
use pikko_app_bridge::{AppCall, AppEnvelope, AppId, Reply, decode};
use pikko_shell_core::agent::AgentClient;
use pikko_web_host::scheme;
use pikko_web_host::view::{self, ShellViews, bridge_attach_raw, refused_with};
use serde_json::{Value, json};
use webkit6::prelude::*;

use crate::backend::{AppBackend, AppCtx, AppShared, TokenTarget};
use crate::cli::Place;

/// What a page may not do is refused with these words, and a page that is
/// gone gets no answer worth giving.
const GONE: &str = "This window is closing.";

/// A window as a backend sees it: enough to close it, or send its page an
/// event, and nothing that keeps it alive.
#[derive(Clone)]
pub struct WindowHandle {
    window: glib::WeakRef<gtk4::ApplicationWindow>,
    view: Rc<RefCell<Option<webkit6::WebView>>>,
}

impl WindowHandle {
    /// Closes the window once the current call has been answered.
    pub fn close(&self) {
        let window = self.window.clone();
        glib::idle_add_local_once(move || {
            if let Some(w) = window.upgrade() {
                w.close();
            }
        });
    }

    /// The window itself, for a dialog that must sit above it (the native
    /// password prompt).
    pub fn parent(&self) -> Option<gtk4::Window> {
        self.window.upgrade().map(|w| w.upcast())
    }

    /// An event for the page (JSON text, see `view::emit_json`); nothing when
    /// the page is not loaded (the app is hidden).
    #[allow(dead_code)] // the apps' backends push events (Tasks 6, 10, 22)
    pub fn emit(&self, json: &str) {
        if let Some(v) = self.view.borrow().as_ref() {
            view::emit_json(v, json);
        }
    }
}

/// How this window was asked for.
#[derive(Debug, Clone, Default)]
pub struct Launch {
    pub place: Option<Place>,
    pub targets: Vec<TokenTarget>,
}

/// Everything one `pikko-app` process shares.
pub struct AppEnv {
    pub app: AppId,
    /// The folder of the page, `pikko://app/<page>/` (the app's name; in test
    /// builds PIKKO_APP_TEST_PAGE may name another).
    pub page: String,
    pub backend: Rc<dyn AppBackend>,
    pub views: RefCell<ShellViews>,
    pub shared: Rc<AppShared>,
    pub roots: Roots,
    pub agent: AgentClient,
    pub windows: RefCell<Vec<Rc<AppWindow>>>,
    pub hidden: Cell<bool>,
    /// The window that was active last: the menu bar holds the keyboard
    /// while an item is chosen, so no window is active then.
    last_active: RefCell<Weak<AppWindow>>,
    next_id: Cell<u32>,
}

impl AppEnv {
    pub fn new(
        app: AppId,
        page: String,
        backend: Rc<dyn AppBackend>,
        views: ShellViews,
        roots: Roots,
        agent: AgentClient,
    ) -> Rc<AppEnv> {
        debug_assert_eq!(backend.app(), app);
        Rc::new(AppEnv {
            app,
            page,
            backend,
            views: RefCell::new(views),
            shared: Rc::new(AppShared::default()),
            roots,
            agent,
            windows: RefCell::new(Vec::new()),
            hidden: Cell::new(false),
            last_active: RefCell::new(Weak::new()),
            next_id: Cell::new(1),
        })
    }

    /// A new window, its view loading. It is shown when the page has loaded.
    pub fn open_window(self: &Rc<Self>, app: &gtk4::Application, launch: Launch) -> Rc<AppWindow> {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let (w, h) = default_size(self.app);
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title(title_of(self.app))
            .decorated(false)
            .default_width(w)
            .default_height(h)
            .build();
        let mut tokens = TokenTable::new();
        if let Some(p) = launch.place {
            tokens.issue(TokenTarget::Place(p.name().to_owned()));
        }
        for t in &launch.targets {
            tokens.issue(t.clone());
        }
        let page = self
            .backend
            .page_for(&launch)
            .unwrap_or_else(|| self.page.clone());
        let win = Rc::new(AppWindow {
            id,
            page,
            window,
            view: Rc::new(RefCell::new(None)),
            state: RefCell::new(None),
            tokens: Rc::new(RefCell::new(tokens)),
            launch,
            shown: Cell::new(false),
        });
        // The page owns the keyboard: whenever the window becomes active (or
        // Esc has moved focus off the page) focus goes back to the view.
        let weak = Rc::downgrade(&win);
        let env_weak = Rc::downgrade(self);
        win.window.connect_is_active_notify(move |w| {
            if w.is_active()
                && let Some(win) = weak.upgrade()
            {
                if let Some(env) = env_weak.upgrade() {
                    *env.last_active.borrow_mut() = Rc::downgrade(&win);
                }
                win.focus_page();
            }
        });
        let env = Rc::downgrade(self);
        let weak = Rc::downgrade(&win);
        win.window.connect_close_request(move |_| {
            if let (Some(env), Some(win)) = (env.upgrade(), weak.upgrade()) {
                win.release_view(false);
                env.windows.borrow_mut().retain(|w| !Rc::ptr_eq(w, &win));
                // What was typed is kept; with no window left, so is the
                // rule that nothing nobody typed into stays.
                env.backend.flush(env.windows.borrow().is_empty());
            }
            glib::Propagation::Proceed
        });
        self.windows.borrow_mut().push(win.clone());
        if !self.hidden.get() {
            win.attach_view(self);
        }
        win
    }

    /// The window an item chosen in the menu bar is for: the one that was
    /// active last, else the newest.
    fn menu_target(&self) -> Option<Rc<AppWindow>> {
        self.last_active
            .borrow()
            .upgrade()
            .filter(|w| self.windows.borrow().iter().any(|x| Rc::ptr_eq(x, w)))
            .or_else(|| self.windows.borrow().last().cloned())
    }

    /// An item of this app's menu was chosen in the menu bar. "New window" and
    /// the close items are the host's own; every other item goes to the page
    /// of the window it is for, as `{"event":"menu","data":{"item":…}}`,
    /// and the page does what the same key would do.
    pub fn menu_activate(self: &Rc<Self>, app: &gtk4::Application, item: &str) {
        match item {
            "file.new_window" => {
                self.set_hidden(false);
                self.open_window(app, Launch::default());
            }
            "file.close" | "file.close_window" => {
                if let Some(w) = self.menu_target() {
                    w.handle().close();
                }
            }
            _ => {
                if let Some(w) = self.menu_target() {
                    w.window.present();
                    w.handle()
                        .emit(&json!({"event": "menu", "data": {"item": item}}).to_string());
                }
            }
        }
    }

    /// The app is hidden (`true`): each window's view is destroyed, so the
    /// web process exits; or shown again (`false`): each view comes back and
    /// its page gets its kept state at `app_ready`.
    pub fn set_hidden(self: &Rc<Self>, hidden: bool) {
        if self.hidden.replace(hidden) == hidden {
            return;
        }
        if hidden {
            self.backend.flush(false);
        }
        let windows: Vec<_> = self.windows.borrow().clone();
        for w in windows {
            if hidden {
                w.release_view(true);
            } else {
                w.attach_view(self);
            }
        }
        if hidden {
            // Views that are gone hold no process; the next one starts a new one.
            self.views.borrow_mut().process_died();
        }
    }
}

fn title_of(app: AppId) -> &'static str {
    match app {
        AppId::Calculator => "Calculator",
        AppId::Notes => "Notes",
        AppId::Files => "Files",
        AppId::Viewer => "Viewer",
    }
}

fn default_size(app: AppId) -> (i32, i32) {
    match app {
        AppId::Calculator => (380, 600),
        _ => (960, 640),
    }
}

pub struct AppWindow {
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))] // the test hooks list it
    pub id: u32,
    /// The folder of this window's page: the app's own, or the one its
    /// backend chose for how the window was launched (the Viewer's PDF page).
    page: String,
    pub window: gtk4::ApplicationWindow,
    view: Rc<RefCell<Option<webkit6::WebView>>>,
    /// What the page last kept (`app_save_state`).
    state: RefCell<Option<String>>,
    pub tokens: Rc<RefCell<TokenTable<TokenTarget>>>,
    #[allow(dead_code)] // read by the test hooks, and by Files (Task 10)
    pub launch: Launch,
    shown: Cell<bool>,
}

impl AppWindow {
    pub fn handle(&self) -> WindowHandle {
        WindowHandle {
            window: self.window.downgrade(),
            view: self.view.clone(),
        }
    }

    pub fn has_view(&self) -> bool {
        self.view.borrow().is_some()
    }

    pub fn focus_page(&self) {
        if let Some(v) = self.view.borrow().as_ref() {
            v.grab_focus();
        }
    }

    /// Makes the page's view (a new one after the app was hidden) and loads it.
    fn attach_view(self: &Rc<Self>, env: &Rc<AppEnv>) {
        if self.has_view() {
            return;
        }
        let prefix = scheme::app_prefix(&self.page);
        let web = env.views.borrow_mut().create_in(prefix.clone());
        let weak_env = Rc::downgrade(env);
        let weak_win = Rc::downgrade(self);
        bridge_attach_raw(
            &web,
            Rc::new(move |raw| {
                let weak_env = weak_env.clone();
                let weak_win = weak_win.clone();
                async move {
                    match (raw, weak_env.upgrade(), weak_win.upgrade()) {
                        (Some(raw), Some(env), Some(win)) => {
                            handle_message(&env, &win, env.app, &raw).await
                        }
                        (None, ..) => refused_with(0, "I didn't understand that request.".into()),
                        _ => Reply::err(0, GONE.to_owned()),
                    }
                }
                .boxed_local()
            }),
        );
        let weak = Rc::downgrade(self);
        web.connect_load_changed(move |v, event| {
            if event == webkit6::LoadEvent::Finished
                && let Some(win) = weak.upgrade()
            {
                // First time only: a page that comes back after the app was
                // hidden does not raise a window the person put away.
                if !win.shown.replace(true) {
                    win.window.present();
                }
                v.grab_focus();
            }
        });
        web.load_uri(&format!("{prefix}index.html"));
        self.window.set_child(Some(&web));
        *self.view.borrow_mut() = Some(web);
    }

    /// Destroys the view; the window stays. `terminate`: every view of the
    /// app is going (the app is hidden), so the shared web process is ended
    /// now instead of when the last view's last reference is dropped.
    fn release_view(&self, terminate: bool) {
        self.window.set_child(None::<&gtk4::Widget>);
        if let Some(v) = self.view.borrow_mut().take()
            && terminate
        {
            v.terminate_web_process();
        }
    }
}

/// One message from a page of `win` through decode, app `as_app`'s
/// permissions and the handler. A refused message is counted and replies
/// `{err}`. The test hooks' `CallAs` uses this same path.
pub async fn handle_message(
    env: &Rc<AppEnv>,
    win: &Rc<AppWindow>,
    as_app: AppId,
    raw: &str,
) -> Reply {
    let AppEnvelope { id, body } = match decode(as_app, raw) {
        Ok(e) => e,
        Err(e) => {
            glib::g_debug!("pikko-app", "refused: {e}");
            return refused_with(view::id_of(raw), e.words());
        }
    };
    match body {
        AppCall::AppReady => {
            let mut reply = json!({ "state": win.state.borrow().clone() });
            // Files also learns how its window was asked for (--place, a
            // folder argument), as tokens and words, never paths.
            if env.app == AppId::Files {
                let roots = env.roots.with_drives(env.shared.drives.borrow().clone());
                reply["launch"] = crate::apps::files::launch_view(&win.launch, &roots, &win.tokens);
            }
            Reply::ok(id, reply)
        }
        AppCall::AppSetTitle { title } => {
            win.window.set_title(Some(&title));
            Reply::ok(id, Value::Null)
        }
        AppCall::AppRequestClose => {
            win.handle().close();
            Reply::ok(id, Value::Null)
        }
        AppCall::AppSaveState { state } => {
            *win.state.borrow_mut() = Some(state);
            Reply::ok(id, Value::Null)
        }
        other => {
            let ctx = AppCtx {
                window: win.handle(),
                tokens: win.tokens.clone(),
                shared: env.shared.clone(),
                // Home, plus the drives and network folders that are open now.
                roots: env.roots.with_drives(env.shared.drives.borrow().clone()),
                agent: env.agent.clone(),
                launch: win.launch.targets.clone(),
            };
            match env.backend.handle(other, &ctx).await {
                Ok(value) => Reply::ok(id, value),
                Err(message) => Reply::err(id, message),
            }
        }
    }
}
