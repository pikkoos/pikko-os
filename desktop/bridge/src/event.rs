//! What the host sends to surfaces: replies to calls, and events.
//! Text in here is shown by the UI as text nodes only, never as markup.

use pikko_ipc::Where;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// The answer to one envelope, with its id. `err` is null on success; on
/// failure `ok` is null and `err` says why in plain words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct Reply {
    pub id: u32,
    #[ts(type = "unknown")]
    pub ok: Option<serde_json::Value>,
    pub err: Option<String>,
}

impl Reply {
    pub fn ok(id: u32, value: serde_json::Value) -> Self {
        Reply {
            id,
            ok: Some(value),
            err: None,
        }
    }

    pub fn err(id: u32, message: impl Into<String>) -> Self {
        Reply {
            id,
            ok: None,
            err: Some(message.into()),
        }
    }
}

/// The AI indicator as agentd last reported it (kind for the colour, label as shown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct IndicatorView {
    pub kind: String,
    pub label: String,
}

/// The button text on an approval card when agentd gives none.
pub const DEFAULT_APPROVE_LABEL: &str = "Go ahead";

fn default_approve_label() -> String {
    DEFAULT_APPROVE_LABEL.to_owned()
}

/// `pikko_ipc::Where` as TypeScript sees it. pikko-ipc stays free of ts-rs,
/// so the bridge declares the type for TypeScript; a test checks it lists
/// exactly the strings serde writes for `Where`. Rust code uses `Where`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, TS)]
#[ts(
    export,
    export_to = "../../ui/src/gen/",
    rename = "Where",
    rename_all = "snake_case"
)]
pub enum WhereTs {
    Device,
    Cloud,
}

impl From<Where> for WhereTs {
    fn from(w: Where) -> Self {
        match w {
            Where::Device => WhereTs::Device,
            Where::Cloud => WhereTs::Cloud,
        }
    }
}

/// The assistant's card under the dock or in the command bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum AgentCard {
    Working {
        #[ts(as = "Option<WhereTs>")]
        place: Option<Where>,
    },
    Done {
        message: String,
        #[ts(as = "Option<WhereTs>")]
        place: Option<Where>,
        /// Set when the change can be undone (shows Undo).
        change_id: Option<Uuid>,
    },
    /// Asks-first: shows agentd's exact lists; one approve per click.
    NeedsApproval {
        id: Uuid,
        summary: String,
        details: Vec<String>,
        not_run: Vec<String>,
        #[serde(default = "default_approve_label")]
        approve_label: String,
        #[ts(as = "Option<WhereTs>")]
        place: Option<Where>,
    },
    Refused {
        message: String,
    },
    Error {
        message: String,
    },
    /// agentd isn't running (shows Start it), or is in safe mode.
    AssistantOff {
        safe_mode: Option<String>,
    },
    /// agentd is too old for what was asked (for example undo by id).
    AssistantTooOld,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum Event {
    Indicator {
        state: IndicatorView,
    },
    AgentCard(AgentCard),
    A11y {
        high_contrast: bool,
        reduce_motion: bool,
        text_scale: f32,
    },
}
