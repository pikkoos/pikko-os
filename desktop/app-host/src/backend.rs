//! What an app's Rust side is: a backend that answers the calls its page may
//! make (beyond the ones every app has, which the host answers itself:
//! `app_ready`, `app_set_title`, `app_request_close`, `app_save_state`), and
//! the context it answers in.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use async_trait::async_trait;
use pikko_app_bridge::roots::Roots;
use pikko_app_bridge::token::TokenTable;
use pikko_app_bridge::{AppCall, AppId, PasteMode};
use pikko_shell_core::agent::AgentClient;
use pikko_web_host::scheme::{Dynamic, Ranged};

use crate::apps::calculator::Calculator;
use crate::apps::files::Files;
use crate::apps::notes::Notes;
use crate::apps::viewer::Viewer;
use crate::window::{Launch, WindowHandle};

/// Every app's policy unless its backend says otherwise: everything from
/// `pikko:` only, and no fetch, XHR, WebSocket or EventSource at all.
pub const DEFAULT_CSP: &str = pikko_web_host::scheme::CSP;

/// What a token stands for. Pages never see these, only the token.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TokenTarget {
    Path(PathBuf),
    Uri(String),
    /// A place Files shows (`home`, `recent`, `bin`, or a drive's name).
    Place(String),
}

/// What Files cut, copied or is dragging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEntry {
    pub targets: Vec<TokenTarget>,
    pub mode: PasteMode,
}

/// Shared by every window of the process (ruling 20): the Files cut/copy/drag
/// payload (filled by Files' backend).
#[derive(Debug, Default)]
pub struct AppShared {
    pub clipboard: RefCell<Option<ClipEntry>>,
    pub drag: RefCell<Option<ClipEntry>>,
    /// The mounted drives and network folders Files may look in (added to
    /// the home folder to make each call's `Roots`). Kept by Files' drive
    /// code; empty until it has looked.
    pub drives: RefCell<Vec<PathBuf>>,
}

/// What a backend answers in.
#[allow(dead_code)] // read by the apps' backends (Tasks 6, 10, 22)
pub struct AppCtx {
    pub window: WindowHandle,
    /// This window's tokens.
    pub tokens: Rc<RefCell<TokenTable<TokenTarget>>>,
    /// This process's.
    pub shared: Rc<AppShared>,
    pub roots: Roots,
    pub agent: AgentClient,
    /// What this window was launched with (the Viewer's one file): the user's
    /// own act, never named by a page.
    pub launch: Vec<TokenTarget>,
}

#[async_trait(?Send)]
pub trait AppBackend {
    fn app(&self) -> AppId;

    /// One call from the page that the host did not answer itself. Errors are
    /// plain words for the person; they become the reply's `err`.
    async fn handle(&self, call: AppCall, ctx: &AppCtx) -> Result<serde_json::Value, String>;

    /// The policy the app's pages are served with.
    fn csp(&self) -> &'static str {
        DEFAULT_CSP
    }

    /// The policy for the page or file with this key (`<app>/<path>`). The
    /// default is [`AppBackend::csp`] for every key; only the Viewer's PDF
    /// page is served with another.
    fn csp_for(&self, _key: &str) -> &'static str {
        self.csp()
    }

    /// The folder of the page a window launched with `launch` shows, when it
    /// is not the app's own (the Viewer's PDF page); `None` for the default.
    fn page_for(&self, _launch: &Launch) -> Option<String> {
        None
    }

    /// Big bodies served a range at a time at `pikko://app/<key>` (the PDF's
    /// bytes); `None` for none.
    fn ranged(&self) -> Option<Ranged> {
        None
    }

    /// Pages and files the backend serves itself from memory at
    /// `pikko://app/<key>` (Files' thumbnails); `None` for none.
    fn dynamic(&self) -> Option<Dynamic> {
        None
    }

    /// The window is closing (`closing_last`: it is the last one) or the app
    /// is being hidden (`false`): keep what the person has typed.
    fn flush(&self, _closing_last: bool) {}
}

/// An app whose backend could not start: every call answers with the reason.
pub struct NoCalls(pub AppId, pub Option<String>);

impl NoCalls {
    fn because(app: AppId, why: String) -> NoCalls {
        NoCalls(app, Some(why))
    }
}

#[async_trait(?Send)]
impl AppBackend for NoCalls {
    fn app(&self) -> AppId {
        self.0
    }

    async fn handle(&self, _call: AppCall, _ctx: &AppCtx) -> Result<serde_json::Value, String> {
        Err(self
            .1
            .clone()
            .unwrap_or_else(|| "That isn't in this preview of Pikko yet.".into()))
    }
}

pub fn backend_for(app: AppId) -> Rc<dyn AppBackend> {
    match app {
        AppId::Calculator => Rc::new(Calculator::new()),
        AppId::Notes => match Notes::new() {
            Ok(n) => Rc::<Notes>::new(n) as Rc<dyn AppBackend>,
            Err(e) => Rc::<NoCalls>::new(NoCalls::because(AppId::Notes, e)) as Rc<dyn AppBackend>,
        },
        AppId::Files => Rc::new(Files::new()),
        AppId::Viewer => Rc::new(Viewer::new()),
    }
}
