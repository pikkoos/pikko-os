//! What an app page may ask its host to do.
//!
//! Rules for every call added here (and in later tasks), the same as SP1's:
//! no field names a command, program, path or URL (files are tokens); no field
//! carries a secret; the variant name starts with its namespace and
//! `namespace()` maps it; integers only (no f32/f64); no u64 in a call.

use pikko_bridge::{AgentCard, WhereTs};
use pikko_ipc::Where;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A built-in app with a web page. The Terminal is native and has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum AppId {
    Calculator,
    Notes,
    Files,
    Viewer,
}

impl AppId {
    /// The app's id on the bus and in its `.desktop` file.
    pub fn app_id(&self) -> &'static str {
        match self {
            AppId::Calculator => "org.pikkoos.Calculator",
            AppId::Notes => "org.pikkoos.Notes",
            AppId::Files => "org.pikkoos.Files",
            AppId::Viewer => "org.pikkoos.Viewer",
        }
    }
}

/// One request from an app page: `{"id": 1, "body": {"call": "...", "args": {...}}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct AppEnvelope {
    /// Chosen by the page; the reply carries it back.
    pub id: u32,
    pub body: AppCall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "call",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum AppCall {
    /// The page has drawn its first frame and may be shown. The reply is
    /// `{"state": <text or null>}`: what `app_save_state` last kept for this
    /// window.
    AppReady,
    /// The window title (at most 120 characters).
    AppSetTitle {
        title: String,
    },
    /// The page asks to close its window.
    AppRequestClose,
    /// The page's state as text (at most 32 KB), kept by the host with the
    /// window. When the window's web process is released (the app is hidden)
    /// the page is gone, and the next `app_ready` reply hands this text back.
    AppSaveState {
        state: String,
    },
    /// Ask the assistant (Files only).
    AgentAsk {
        text: String,
    },
    /// Approve the card agentd showed, once.
    AgentApprove {
        id: Uuid,
    },
    AgentDecline {
        id: Uuid,
    },
    AgentUndo {
        change_id: Uuid,
    },
}

/// The group a call belongs to; permissions are granted per app and namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum AppNs {
    App,
    Calc,
    Notes,
    Files,
    Viewer,
    Agent,
}

impl AppCall {
    pub fn namespace(&self) -> AppNs {
        match self {
            AppCall::AppReady
            | AppCall::AppSetTitle { .. }
            | AppCall::AppRequestClose
            | AppCall::AppSaveState { .. } => AppNs::App,
            AppCall::AgentAsk { .. }
            | AppCall::AgentApprove { .. }
            | AppCall::AgentDecline { .. }
            | AppCall::AgentUndo { .. } => AppNs::Agent,
        }
    }
}

/// Whether app `a` may call namespace `ns`.
pub fn allowed(a: AppId, ns: AppNs) -> bool {
    match a {
        AppId::Calculator => matches!(ns, AppNs::App | AppNs::Calc),
        AppId::Notes => matches!(ns, AppNs::App | AppNs::Notes),
        AppId::Files => matches!(ns, AppNs::App | AppNs::Files | AppNs::Agent),
        AppId::Viewer => matches!(ns, AppNs::App | AppNs::Viewer),
    }
}

/// How Files pastes what was copied or cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum PasteMode {
    Copy,
    Move,
}

/// The reply to `AgentAsk`. Every app shows `Card` as the dock does; only
/// Files ever receives `Files`. (Adjacent tagging: `AgentCard` has its own
/// `kind` tag, which an internal tag here would collide with.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum AppAgentReply {
    Card(AgentCard),
    Files {
        message: String,
        #[ts(as = "Option<WhereTs>")]
        place: Option<Where>,
        results: Vec<FileResultView>,
        /// Results dropped because they were outside home and drives.
        hidden: u32,
    },
}

/// One file agentd found, as Files shows it: a host-issued token, never a path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct FileResultView {
    pub token: String,
    pub name: String,
    pub folder: String,
    // u64/i64 in Rust; plain numbers on the wire (sizes and times fit in 2^53),
    // and `bigint` would break JSON.stringify in the page (ruling P10).
    #[ts(type = "number | null")]
    pub size: Option<u64>,
    #[ts(type = "number | null")]
    pub modified: Option<i64>,
}
