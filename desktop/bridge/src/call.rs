//! What a web surface may ask the host to do.
//!
//! Rules for every call added here (and in later tasks):
//! - no field names a command, program, path or URL; files and apps are
//!   referred to only by tokens or desktop ids the host issued;
//! - no field carries a secret (passwords and keys are typed into native
//!   fields that never touch web code);
//! - the variant name starts with its namespace, and `namespace()` maps it;
//! - integers only: no f32/f64 in Call (browsers send 10.0 as 10);
//! - no u64 in Call or Event (ts-rs maps it to bigint, which JSON.stringify
//!   cannot send); ids are u32 or host-issued string tokens;
//! - an `Option` field may be sent as `null` or left out (JSON.stringify
//!   drops `undefined`); every other field must be present.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::surface::Namespace;

/// One request from a surface: `{"id": 1, "body": {"call": "...", "args": {...}}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct Envelope {
    /// Chosen by the surface; the reply carries it back.
    pub id: u32,
    pub body: Call,
}

/// A rectangle in surface-local logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "call",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum Call {
    /// The page has drawn its first frame and may be shown.
    SurfaceReady,
    /// Where the surface takes clicks; elsewhere clicks go through.
    SurfaceSetInputRects {
        rects: Vec<Rect>,
    },
    /// The height the content needs (panels that grow with their content).
    SurfaceRequestHeight {
        px: u32,
    },
    /// The surface asks to be closed (Escape, a Done button).
    SurfaceClose,
    /// The surface gives back the keyboard the host gave it (a Super tap
    /// puts it in the dock's ask bar until Esc or a click elsewhere). A page
    /// can only give the keyboard up, never take it.
    SurfaceReleaseKeyboard,
    /// Where the page wants a native field drawn over it (the password or the
    /// key). The host draws and places the widget; the page never sees what
    /// is typed into it. The rectangle is clamped into the window.
    SurfaceSetNativeSlot {
        slot: NativeSlot,
        rect: Rect,
    },

    /// Ask the assistant. agentd decides whether it runs, asks first or refuses.
    AgentAsk {
        text: String,
    },
    /// One click on an approval card's button: one approve, for this id only.
    AgentApprove {
        id: Uuid,
    },
    AgentDecline {
        id: Uuid,
    },
    /// Undo one named change. The host sends it to agentd only when agentd
    /// can undo by id (`Status.protocol >= 2`).
    AgentUndo {
        change_id: Uuid,
    },
    /// "Start it" on the "assistant isn't running" card.
    AgentStartAssistant,
    /// The "This device only" switch.
    AgentSetDeviceOnly {
        on: bool,
    },
    AgentTiers,
    AgentHistory,

    /// Open (or focus) one of the shell's own things. `AskBar` from the menu
    /// bar's "Ask to change": the host names the front app in the ask bar's
    /// placeholder itself; the app's name is never part of the call.
    ShellOpen {
        target: ShellTarget,
    },

    /// Log out, lock, restart, shut down or sleep. The host decides how
    /// (confirmations, apps asked to close); the page only names the action.
    PowerRequest {
        action: PowerAction,
    },

    /// The apps the dock may open: `[{desktop_id, name}]`, from the host's
    /// own reading of the installed `.desktop` entries.
    AppsList,
    /// Opens an installed app by a desktop id the host listed (anything
    /// else is refused), in a systemd scope of its own.
    AppsLaunch {
        desktop_id: String,
    },

    /// Acts on one app window, by the id the host reported for it.
    WindowsAct {
        id: u32,
        action: WindowAction,
    },

    /// The lock page asks the host to put the keyboard back in its password
    /// field (after a click on the page). It names no field and carries no text.
    LockFocusPassword,
    /// The lock page's ask box: what the person typed while locked. agentd
    /// limits what it will do then (no cloud, no approval cards); the answer
    /// comes back as `Event::LockReply`.
    LockAsk {
        text: String,
    },

    /// The greeter page picks a person's tile. `uid` must be one the host
    /// listed; anything else is refused. No name or text is sent.
    GreeterSelect {
        uid: u32,
    },
    /// Back from the password step to the list of people (cancels the
    /// half-open sign-in).
    GreeterBack,
    /// Sleep, restart or shut down from the sign-in screen. logind decides;
    /// a refusal comes back as a notice in the greeter's state.
    GreeterPower {
        action: GreeterPowerAction,
    },
    /// One of the greeter's own accessibility switches. Applies to the
    /// greeter only; the person's own settings apply after sign-in.
    GreeterAccess {
        setting: AccessSetting,
        on: bool,
    },
    /// Show or hide the "Forgot password?" steps.
    GreeterForgot {
        open: bool,
    },
    /// Put the keyboard back in the native password field (after a click on
    /// the page). Names no field and carries no text.
    GreeterFocusPassword,
}

/// What [`Call::GreeterPower`] may ask for: a closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum GreeterPowerAction {
    Sleep,
    Restart,
    ShutDown,
}

/// The greeter's accessibility switches: a closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum AccessSetting {
    ScreenReader,
    BiggerText,
    HighContrast,
}

/// The native fields a page may ask the host to place over it: a closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum NativeSlot {
    Password,
    Key,
}

/// What [`Call::WindowsAct`] may do to a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum WindowAction {
    /// Raise and focus it (brought back first if minimised).
    Activate,
    Minimise,
    Maximise,
    Close,
}

/// What [`Call::ShellOpen`] may open: a closed list, nothing free-form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum ShellTarget {
    AskBar,
    ControlCentre,
    Notifications,
    CommandBar,
    About,
    BinWindow,
    WallpaperPicker,
}

/// What [`Call::PowerRequest`] may ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum PowerAction {
    LogOut,
    Restart,
    ShutDown,
    Lock,
    Sleep,
}

impl Call {
    pub fn namespace(&self) -> Namespace {
        match self {
            Call::SurfaceReady
            | Call::SurfaceSetInputRects { .. }
            | Call::SurfaceRequestHeight { .. }
            | Call::SurfaceClose
            | Call::SurfaceReleaseKeyboard
            | Call::SurfaceSetNativeSlot { .. } => Namespace::Surface,
            Call::AgentAsk { .. }
            | Call::AgentApprove { .. }
            | Call::AgentDecline { .. }
            | Call::AgentUndo { .. }
            | Call::AgentStartAssistant
            | Call::AgentSetDeviceOnly { .. }
            | Call::AgentTiers
            | Call::AgentHistory => Namespace::Agent,
            Call::ShellOpen { .. } => Namespace::Shell,
            Call::PowerRequest { .. } => Namespace::Power,
            Call::AppsList | Call::AppsLaunch { .. } => Namespace::Apps,
            Call::WindowsAct { .. } => Namespace::Windows,
            Call::LockFocusPassword | Call::LockAsk { .. } => Namespace::Lock,
            Call::GreeterSelect { .. }
            | Call::GreeterBack
            | Call::GreeterPower { .. }
            | Call::GreeterAccess { .. }
            | Call::GreeterForgot { .. }
            | Call::GreeterFocusPassword => Namespace::Greeter,
        }
    }
}
