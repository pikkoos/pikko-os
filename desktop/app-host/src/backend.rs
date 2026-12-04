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

use crate::apps::calculator::Calculator;
use crate::window::WindowHandle;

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
#[allow(dead_code)] // read by Files' backend (Task 10)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEntry {
    pub targets: Vec<TokenTarget>,
    pub mode: PasteMode,
}

/// Shared by every window of the process (ruling 20): the Files cut/copy/drag
/// payload. Task 10 fills it.
#[allow(dead_code)] // read by Files' backend (Task 10)
#[derive(Debug, Default)]
pub struct AppShared {
    pub clipboard: RefCell<Option<ClipEntry>>,
    pub drag: RefCell<Option<ClipEntry>>,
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
}

/// An app with no calls of its own yet: Notes, Files and Viewer each get
/// theirs in their own task (6, 10, 22), which replace this.
pub struct NoCalls(pub AppId);

#[async_trait(?Send)]
impl AppBackend for NoCalls {
    fn app(&self) -> AppId {
        self.0
    }

    async fn handle(&self, _call: AppCall, _ctx: &AppCtx) -> Result<serde_json::Value, String> {
        Err("That isn't in this preview of Pikko yet.".into())
    }
}

pub fn backend_for(app: AppId) -> Rc<dyn AppBackend> {
    match app {
        AppId::Calculator => Rc::new(Calculator::new()),
        other => Rc::new(NoCalls(other)),
    }
}
