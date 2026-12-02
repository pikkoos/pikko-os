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

/// Which AI indicator state to draw. The UI switches on it exhaustively
/// for the colour; the label always comes with it (see [`IndicatorView`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum IndicatorKind {
    /// Dim sky.
    Device,
    /// Half sky, half coral.
    DeviceAndCloud,
    /// Pulsing sky.
    WorkingDevice,
    /// Pulsing coral (held 3 s after it ends).
    UsingCloud,
    /// Grey, before agentd names the route.
    Thinking,
    /// Hollow: agentd is down or too old.
    Off,
}

impl IndicatorKind {
    /// The exact words shown (and read out) for this state.
    pub fn label(&self) -> &'static str {
        match self {
            IndicatorKind::Device => "AI on device",
            IndicatorKind::DeviceAndCloud => "AI: device + cloud",
            IndicatorKind::WorkingDevice => "Working on this device",
            IndicatorKind::UsingCloud => "Using the cloud",
            IndicatorKind::Thinking => "Thinking…",
            IndicatorKind::Off => "Assistant off",
        }
    }

    /// This state as the `Indicator` event carries it.
    pub fn view(&self) -> IndicatorView {
        IndicatorView::of(*self)
    }
}

/// The AI indicator as agentd last reported it (kind for the colour, label as
/// shown). Built only from a kind, so the label always matches it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct IndicatorView {
    kind: IndicatorKind,
    label: String,
}

impl IndicatorView {
    pub fn of(kind: IndicatorKind) -> Self {
        IndicatorView {
            kind,
            label: kind.label().to_owned(),
        }
    }

    pub fn kind(&self) -> IndicatorKind {
        self.kind
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}

impl From<IndicatorKind> for IndicatorView {
    fn from(kind: IndicatorKind) -> Self {
        IndicatorView::of(kind)
    }
}

/// The text scale sent to surfaces: always a number from 0.5 to 3.0 (GNOME's
/// `text-scaling-factor` range). NaN becomes 1.0; JSON can't carry NaN, and
/// serde_json would send `null`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(from = "f32", into = "f32")]
pub struct TextScale(f32);

impl TextScale {
    pub const MIN: f32 = 0.5;
    pub const MAX: f32 = 3.0;

    pub fn new(scale: f64) -> Self {
        if scale.is_nan() {
            return TextScale(1.0);
        }
        TextScale(scale.clamp(f64::from(Self::MIN), f64::from(Self::MAX)) as f32)
    }

    pub fn get(&self) -> f32 {
        self.0
    }
}

impl From<f32> for TextScale {
    fn from(scale: f32) -> Self {
        TextScale::new(f64::from(scale))
    }
}

impl From<TextScale> for f32 {
    fn from(scale: TextScale) -> Self {
        scale.0
    }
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

/// The Wi-Fi network in use, for the menu bar. `ssid` is outside text (any
/// bytes a network names itself with), already made plain and short by the
/// host; the UI still shows it as a text node only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct WifiView {
    pub ssid: String,
    /// Signal strength, 0 to 100.
    pub strength: u8,
}

/// The connection in use, for the menu bar (NetworkManager's primary one).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum NetworkKind {
    /// No connection at all.
    #[default]
    Offline,
    Wifi,
    /// Ethernet.
    Cable,
    /// Anything else in use (mobile broadband, Bluetooth, a bridge, a VPN…).
    Other,
}

/// The battery, for the menu bar (none on a computer without one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct BatteryView {
    /// 0 to 100.
    pub percent: u8,
    pub charging: bool,
}

/// One app in the dock: a pinned app (running or not) or a running app
/// that isn't pinned. `name` and `detail` are outside text, made plain and
/// short by the host; the UI shows them as text nodes only, and neither is
/// ever sent to agentd.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct DockApp {
    /// The `.desktop` id (for `AppsLaunch`); `None` for windows no
    /// installed app matches.
    pub desktop_id: Option<String>,
    /// The installed app's name (or the window's app id's last part).
    pub name: String,
    /// The real app id and title of its windows, for hover only.
    pub detail: Option<String>,
    /// Its open windows' ids, in the order they were first seen (empty:
    /// not running).
    pub windows: Vec<u32>,
    /// The one of them that has the keyboard, if any (a click minimises it).
    pub active_window: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum Event {
    Indicator {
        state: IndicatorView,
    },
    /// The answer to the user's own ask (or the work on it).
    AgentCard(AgentCard),
    /// A card of agentd's own: an approval it asks for by itself (computer
    /// control), safe mode, or an agentd too old. The dock queues these, so
    /// they never replace the answer to the user's ask, nor it them.
    AgentCardPushed(AgentCard),
    A11y {
        high_contrast: bool,
        reduce_motion: bool,
        #[ts(inline)]
        text_scale: TextScale,
    },
    /// Everything the menu bar shows besides the indicator. `front_app` is
    /// the name of the app in front (`None`: the desktop); `front_detail`
    /// its real app id and window title, for hover only. Both are outside
    /// text, made plain and short by the host, and never sent to agentd.
    /// `network`: the kind of connection in use; `wifi` names the access
    /// point when it is Wi-Fi and the access point is known.
    MenuBar {
        front_app: Option<String>,
        front_detail: Option<String>,
        clock: String,
        wifi: Option<WifiView>,
        network: NetworkKind,
        battery: Option<BatteryView>,
    },
    /// The wallpaper was drawn again: glass slices
    /// (`pikko://shell/glass/<output>/<region>.png`) are new. `version`
    /// only grows; surfaces load their slice with `?v=<version>`.
    Glass {
        version: u32,
    },
    /// The dock's apps: pinned ones in the user's order, then running
    /// apps that aren't pinned, in the order their windows first opened.
    Dock {
        pinned: Vec<DockApp>,
        running: Vec<DockApp>,
    },
    /// Put the keyboard in the ask bar (a Super tap, the menu bar's "Ask to
    /// change"), showing `placeholder` until the user types.
    AskBarFocus {
        placeholder: String,
    },
    /// The host took back the keyboard it gave the dock (Esc, a second
    /// Super tap): the page stops holding it.
    KeyboardReleased,
    /// What the lock screen's password check is doing or came to. It never
    /// says why a password was wrong, and never carries the text.
    LockAuth {
        state: LockAuthState,
    },
    /// Caps Lock changed (the lock page shows a plain warning).
    LockCaps {
        on: bool,
    },
    /// What the lock page shows besides the password: the clock, the "While
    /// you slept" cards and, when the shell holds notifications back, one
    /// count sentence (`held`). Never any notification text.
    LockView {
        time: String,
        date: String,
        cards: Vec<SleptCardView>,
        held: Option<String>,
    },
    /// The answer to an ask made on the lock page.
    LockReply(LockCard),
    /// Everything the greeter page shows: the people, who is picked, what
    /// the password check is doing, notices, the menu-bar-style status, the
    /// greeter's own accessibility switches and the "Forgot password?" steps.
    /// Never any password or why one was wrong.
    Greeter(GreeterState),
}

/// The password check on the greeter: the same states as the lock screen.
pub type GreeterAuth = LockAuthState;

/// One person on the greeter. `avatar` is a `pikko://` address the host
/// issued (never a path); `display` is outside text, made plain and short.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct UserTile {
    pub uid: u32,
    pub display: String,
    pub avatar: Option<String>,
    pub signed_in: bool,
}

/// The greeter's own accessibility switches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct AccessView {
    pub screen_reader: bool,
    pub bigger_text: bool,
    pub high_contrast: bool,
}

/// The greeter's whole state, sent whenever any of it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct GreeterState {
    pub users: Vec<UserTile>,
    /// The uid whose password is being asked for, if any.
    pub selected: Option<u32>,
    pub auth: GreeterAuth,
    /// One plain sentence (no one can sign in, a crash notice, a refused
    /// power action), or none.
    pub notice: Option<String>,
    pub wifi: Option<WifiView>,
    pub battery: Option<BatteryView>,
    pub access: AccessView,
    /// The "Forgot password?" steps when they are open.
    pub forgot_steps: Option<Vec<String>>,
    /// The keyboard layout name, when known.
    pub layout: Option<String>,
    /// How many keyboard layouts are set up (the page shows the
    /// "Alt+Shift changes the keyboard layout" hint only for two or more).
    pub layout_count: u32,
}

/// What kind of "While you slept" card this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum SleptKind {
    Updates,
    Unfinished,
    Weather,
}

/// One "While you slept" card: the host's own sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/")]
pub struct SleptCardView {
    pub kind: SleptKind,
    pub text: String,
}

/// The answer to a lock-screen ask. There is no where-tag (nothing runs in
/// the cloud while locked) and no approval card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum LockCard {
    Working,
    Done { message: String },
    Refused { message: String },
}

/// The lock screen's password check, as the page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum LockAuthState {
    Idle,
    Checking,
    /// `attempts` counts the wrong passwords since the screen was locked.
    Wrong {
        attempts: u32,
    },
    TooManyTries,
    NeedsNewPassword,
    Unavailable,
}
