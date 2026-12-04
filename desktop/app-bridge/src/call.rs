//! What an app page may ask its host to do.
//!
//! Rules for every call added here (and in later tasks), the same as SP1's:
//! no field names a command, program, path or URL (files are tokens); no field
//! carries a secret; the variant name starts with its namespace and
//! `namespace()` maps it; integers only (no f32/f64); no u64 in a call.

use pikko_bridge::{AgentCard, WhereTs};
use pikko_ipc::Where;
pub use pikko_syscore::prefs::PrefKey;
use pikko_syscore::prefs::PrefValue as SysValue;

use crate::apps::{DefaultKind, PermTable};
use crate::ai::{AiEvent, AiPrefChoice, AiTierChoice};
use crate::displays::DisplayHeadView;
use crate::language::LangSource;
use crate::files::SmartFolder;
use crate::net::{HiddenSecurity, ProxyMode};
use crate::notify::NotifyRule;
use crate::updates::UpdateMode;
use pikko_syscore::shortcuts::ShortcutId;
use crate::power::Profile;
use crate::sound::AlertSound;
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
    /// Settings (the backend library is `pikko-settings`).
    Settings,
}

impl AppId {
    /// The app's id on the bus and in its `.desktop` file.
    pub fn app_id(&self) -> &'static str {
        match self {
            AppId::Calculator => "org.pikkoos.Calculator",
            AppId::Notes => "org.pikkoos.Notes",
            AppId::Files => "org.pikkoos.Files",
            AppId::Viewer => "org.pikkoos.Viewer",
            AppId::Settings => "org.pikkoos.Settings",
        }
    }
}

/// The pages of Settings, by id, in the order the sidebar shows them. The
/// command line (`pikko-app settings --page <id>`) and the `open-page` action
/// accept only these.
pub const SETTINGS_PAGES: [&str; 20] = [
    "wifi",
    "bluetooth",
    "displays",
    "sound",
    "power",
    "printers",
    "appearance",
    "notifications",
    "ai",
    "accounts",
    "language",
    "accessibility",
    "input",
    "apps",
    "storage",
    "updates",
    "security",
    "time",
    "about",
    "developers",
];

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
    /// Calculator: work out `expr` in Rust. The page never evaluates. The
    /// reply is a [`CalcEvalReply`]; a good answer is also added to the
    /// history the backend keeps.
    CalcEval {
        expr: String,
        mode: EvalMode,
        angle: Angle,
    },
    /// Calculator: convert a typed number. The reply is `{ text, error }`
    /// ([`CalcEvalReply`] with no history change).
    CalcConvert {
        category: ConvCategory,
        from: String,
        to: String,
        value: String,
    },
    /// Calculator: what was saved last (a [`CalcLoadReply`]). Asked at start
    /// and again after the app was hidden.
    CalcLoadState,
    /// Calculator: keep this (written to the app's state file). The history
    /// the page sends replaces the backend's, so Clear is one save.
    CalcSaveState {
        state: CalcState,
    },
    /// Calculator: how numbers are grouped here (a [`CalcGroupingReply`]).
    CalcGrouping,
    /// Notes: every note's title, pinned first (a [`NotesListReply`]). The
    /// first one after the app starts also says what start-up recovery kept.
    NotesList,
    /// Notes: one note's text (a [`NoteView`]).
    NotesGet {
        id: Uuid,
    },
    /// Notes: a new, empty note, written to disk at once so a draft always
    /// names a file that exists (a [`NoteView`]).
    NotesNew,
    /// Notes: the text as typed so far, kept in a draft (the page sends at
    /// most one every 300 ms). The host commits it to the note after 2 s
    /// without another, and says so with a [`NotesEvent::Saved`].
    NotesDraft {
        id: Uuid,
        body: String,
    },
    /// Notes: commit now (blur, pinning). The reply is a [`NoteView`].
    NotesSave {
        id: Uuid,
        body: String,
        pinned: bool,
    },
    /// Notes: move the note to the bin.
    NotesDelete {
        id: Uuid,
    },
    /// Notes: take a note back out of the bin (the 10 seconds Undo).
    NotesRestore {
        id: Uuid,
    },
    /// Notes: ask the assistant for a short summary of this note, once, when
    /// the person presses Summarise (a [`NotesSummary`]).
    NotesSummarise {
        id: Uuid,
    },
    /// Notes: flip the check box on this line of the note (a [`NoteView`]).
    NotesToggleItem {
        id: Uuid,
        line: u32,
    },
    /// Files: the sidebar (a `Vec<Place>`).
    FilesPlaces,
    /// Files: one page of 500 entries of a folder (a [`Listing`]).
    FilesList {
        token: String,
        offset: u32,
    },
    /// Files: open a file with its default program; a folder is for the page
    /// to show (an [`OpenReply`]).
    FilesOpen {
        token: String,
    },
    /// Files: the programs that can open this file (a `Vec<OpenWithApp>`).
    FilesOpenWithList {
        token: String,
    },
    /// Files: open it with one of the programs `FilesOpenWithList` gave.
    FilesOpenWith {
        token: String,
        desktop_id: String,
    },
    /// Files: a new folder in `parent` (the new [`Entry`]).
    FilesNewFolder {
        parent: String,
        name: String,
    },
    /// Files: rename in place (the renamed [`Entry`]).
    FilesRename {
        token: String,
        name: String,
    },
    /// Files: Ctrl+C / Ctrl+X. Replaces what was held.
    FilesClipboardSet {
        items: Vec<String>,
        mode: PasteMode,
    },
    /// Files: paste what was held into `dest` (a [`FilesDone`]).
    FilesPaste {
        dest: String,
    },
    /// Files: a drag starts (the same payload as the clipboard's, held by the
    /// host so a drag between two Files windows works).
    FilesDragStart {
        items: Vec<String>,
        mode: PasteMode,
    },
    /// Files: dropped on `dest`. With no drag in progress it does nothing.
    FilesDrop {
        dest: String,
        copy: bool,
    },
    FilesDragEnd,
    /// Files: move to the Bin (a [`FilesDone`]).
    FilesTrash {
        tokens: Vec<String>,
    },
    /// Files: delete for good. Only in the Bin, or on a drive with no Bin.
    FilesDeleteForever {
        tokens: Vec<String>,
    },
    /// Files: take back the last thing done (a [`FilesDone`]).
    FilesUndo,
    /// Files: the Bin and "Moved by Pikko" (a [`BinListReply`]).
    FilesBinList,
    /// Files: put a Bin item back where it came from.
    FilesBinRestore {
        token: String,
    },
    /// Files: how many items Empty Bin would delete (a [`BinEmptyAsk`]).
    FilesBinEmptyRequest,
    /// Files: delete the items the last request counted.
    FilesBinEmptyConfirm,
    /// Files: the start of a file, or a small picture of it (a [`Preview`]).
    FilesPreview {
        token: String,
    },
    /// Files: names under this folder that contain `text` (a [`Listing`]).
    FilesSearch {
        token: String,
        text: String,
    },
    /// Files: a smart folder (a [`Listing`]).
    FilesSmart {
        which: SmartFolder,
    },
    /// Files: the drives and network folders (a `Vec<DriveView>`).
    FilesDrives,
    /// Files: mount a drive that is plugged in but not open yet (a
    /// [`DriveView`]). `token` is the one `FilesDrives` gave.
    FilesMount {
        token: String,
    },
    /// Files: eject a drive, or disconnect a network folder (a [`FilesDone`]).
    FilesEject {
        token: String,
    },
    /// Files: connect to a network folder (a [`DriveView`]). The one call
    /// that takes text the person typed: an `smb://`, `sftp://` or `davs://`
    /// address, without a password (the host asks for that in its own
    /// window, never in the page).
    FilesConnect {
        address: String,
    },
    /// Settings: one setting's value (a [`PrefValue`]). `pref` (not `key`: the
    /// bridge test bans secret-sounding field names) is one of the
    /// closed list; the page never names a schema or a key string.
    PrefsGet {
        pref: PrefKey,
    },
    /// Settings: change one setting. The host checks the value against the
    /// key's type and range before writing.
    PrefsSet {
        pref: PrefKey,
        value: PrefValue,
    },
    /// Settings, Wi-Fi: Wi-Fi on or off, the networks in range (a
    /// [`WifiListReply`]).
    NetWifiList,
    NetWifiSetEnabled {
        on: bool,
    },
    /// Join a network from the latest list. A password, if one is needed,
    /// is asked by the desktop's own prompt, never by the page.
    NetWifiConnect {
        token: String,
    },
    NetWifiForget {
        token: String,
    },
    /// Join a network that does not announce its name.
    NetWifiHidden {
        ssid: String,
        security: HiddenSecurity,
    },
    /// Wired links (a `Vec<LinkView>`).
    NetWiredList,
    /// Share this computer's connection. Turning it on asks for the
    /// password in the host's own window (8 characters or more).
    NetHotspotSet {
        on: bool,
        ssid: String,
    },
    /// VPN connections (a `Vec<LinkView>`).
    NetVpnList,
    NetVpnSet {
        token: String,
        on: bool,
    },
    /// The proxy setting now (a [`ProxyMode`]).
    NetProxyGet,
    NetProxySet {
        mode: ProxyMode,
    },
    /// Mark a saved network or a wired link as metered (or not).
    NetMeteredSet {
        token: String,
        on: bool,
    },
    /// Settings, Displays: the screens plugged in and how they are laid out
    /// (a [`DisplaysReply`]).
    DisplaysList,
    /// A screen's top left corner after it was dragged. The host snaps it so
    /// the screens touch and never overlap.
    DisplaysSetLayout {
        head: String,
        x: i32,
        y: i32,
    },
    DisplaysMakeMain {
        head: String,
    },
    /// `mode_id` is one of the ids `DisplaysList` gave for that screen.
    DisplaysSetMode {
        head: String,
        mode_id: String,
    },
    /// The scale in thousandths (1500 is 1.5): 500 to 3000 in steps of 250.
    DisplaysSetScale {
        head: String,
        scale_milli: u32,
    },
    /// Settings, Sound: the outputs, inputs and apps playing sound (a
    /// [`SoundReply`]).
    SoundList,
    /// The volume of the output in use, 0 to 100.
    SoundSetVolume {
        percent: u8,
    },
    /// `node` is an output the last `SoundList` gave.
    SoundSetOutput {
        node: u32,
    },
    /// `node` is an input the last `SoundList` gave.
    SoundSetInput {
        node: u32,
    },
    /// `node` is an app the last `SoundList` gave.
    SoundSetAppVolume {
        node: u32,
        percent: u8,
    },
    /// Starts or stops the microphone level meter. The host sends `mic_level`
    /// events while it is on, keeps no audio, and stops it after 10 seconds.
    SoundMicTest {
        on: bool,
    },
    /// Plays one alert sound once.
    SoundPlayAlert {
        which: AlertSound,
    },
    /// Settings, Power: the battery, the power profiles and whether
    /// "Restart into Windows" is offered (a [`PowerReply`]).
    PowerInfo,
    /// Switches to one of the profiles the last `PowerInfo` listed.
    PowerSetProfile {
        profile: Profile,
    },
    /// Restarts the computer into Windows. The page asks first; the host
    /// refuses when the boot loader has no Windows entry.
    PowerRestartIntoWindows,
    /// Settings, Accessibility: what this computer offers (an
    /// [`AccessReply`](crate::access::AccessReply)): whether the running
    /// compositor has sticky keys. Everything else on the page is a `PrefsSet`.
    AccessInfo,
    /// Settings, Appearance: the host opens its own picture chooser; the
    /// picture is checked, shrunk and copied into Pikko's wallpapers folder.
    /// Replies with the kept photo's host-issued name, or null when the
    /// person cancelled.
    WallpaperPickPhoto,
    /// The kept photos' host-issued names, in name order.
    WallpaperList,
    /// Deletes one kept photo (a name from `WallpaperList`).
    WallpaperRemovePhoto {
        name: String,
    },
    /// Saves the current look as a theme pack through the host's own save
    /// dialog. Replies with the saved file's name, or null on cancel.
    ThemeExport,
    /// Applies a theme pack the person picks in the host's own open dialog.
    /// Replies with the pack's name, or null on cancel.
    ThemeImport,
    /// Settings, AI & privacy: the assistant's state, saved choices, spend and
    /// tiers in one answer (an [`AiOverviewReply`](crate::ai::AiOverviewReply)).
    AiOverview,
    /// Moves one kind of action to a tier the page offers. agentd refuses a
    /// move of a user-only action and the page shows its words.
    AiSetTier {
        action: String,
        tier: AiTierChoice,
    },
    /// The "This device only" switch.
    AiSetDeviceOnly {
        on: bool,
    },
    /// Opens the host's own key window and sends what is typed straight to
    /// agentd. Replies with an [`AiKeyReply`](crate::ai::AiKeyReply) only.
    AiSetKey,
    /// Changes one saved choice.
    AiSetPref {
        pref: AiPrefChoice,
    },
    /// Opens the host's folder chooser; the folder picked is added to the
    /// folders the assistant may send to the cloud.
    AiAddCloudFolder,
    /// Takes the folder at this place in the last list away.
    AiRemoveCloudFolder {
        index: u32,
    },
    /// The never-show list (an [`AiNeverShowReply`](crate::ai::AiNeverShowReply)).
    AiNeverShowList,
    /// Saves the apps to add to the never-show list: ids of installed apps
    /// only. The built-in apps always stay.
    AiNeverShowSet {
        apps: Vec<String>,
    },
    /// The cloud log and what is using the camera and microphone now (an
    /// [`AiPrivacyReply`](crate::ai::AiPrivacyReply)).
    AiPrivacyDashboard,
    /// Settings, Notifications & Focus: the apps that can have a rule and
    /// each one's rule (a [`NotifyRulesReply`](crate::notify::NotifyRulesReply)):
    /// installed apps that have posted this session, pinned apps, and apps
    /// that already have a rule.
    NotifyRulesList,
    /// Gives one installed app a rule (the id comes from the last
    /// `NotifyRulesList`). Replies like `NotifyRulesList`.
    NotifyRuleSet {
        desktop_id: String,
        rule: NotifyRule,
    },
    /// Plays the alert sound that is chosen now, once.
    NotifyAlertPreview,
    /// Settings, Keyboard: the shortcuts that can be changed and their keys
    /// (an [`InputShortcutsReply`](crate::input::InputShortcutsReply)).
    InputShortcuts,
    /// Gives one shortcut new keys, in display form ("Super+Shift+L").
    /// Refused in plain words when another shortcut already uses them.
    /// Replies like `InputShortcuts`.
    InputSetShortcut {
        #[ts(type = "string")]
        id: ShortcutId,
        key: String,
    },
    /// Puts one shortcut back to its shipped keys. Replies like `InputShortcuts`.
    InputResetShortcut {
        #[ts(type = "string")]
        id: ShortcutId,
    },
    /// Puts every shortcut back to its shipped keys. Replies like `InputShortcuts`.
    InputResetAll,
    /// Settings, Apps: the default app for each kind and the apps that can
    /// be it (an [`AppsDefaultsReply`](crate::apps::AppsDefaultsReply)).
    AppsDefaultsList,
    /// Makes one of the listed apps the default for a kind. Replies like
    /// `AppsDefaultsList`.
    AppsDefaultSet {
        kind: DefaultKind,
        desktop_id: String,
    },
    /// The apps that start at sign-in (an
    /// [`AppsStartupReply`](crate::apps::AppsStartupReply)).
    AppsStartupList,
    /// Turns one installed app's start at sign-in on or off. Replies like
    /// `AppsStartupList`.
    AppsStartupSet {
        desktop_id: String,
        on: bool,
    },
    /// What each app may use: camera, microphone, location, notifications,
    /// screenshots (an [`AppsPermissionsReply`](crate::apps::AppsPermissionsReply)).
    AppsPermissions,
    /// Takes one app's permission away (never grants one). Replies like
    /// `AppsPermissions`.
    AppsRevoke {
        app_id: String,
        table: PermTable,
    },
    /// Settings, Language & region: the page as it stands (a
    /// [`LangInfoReply`](crate::language::LangInfoReply)).
    LangInfo,
    /// Sets the language of the person's own account (a locale from the
    /// installed list). Takes effect at the next sign-in. Replies like `LangInfo`.
    LangSetLanguage {
        locale: String,
    },
    /// Sets the region for dates, numbers and money (a locale from the
    /// installed list). Replies like `LangInfo`.
    LangSetRegion {
        locale: String,
    },
    /// Sets the keyboard layouts in order (layouts from the offered list;
    /// at least one). Replies like `LangInfo`.
    LangSetLayouts {
        sources: Vec<LangSource>,
    },
    /// Turns on exactly these installed input methods (none turns typing by
    /// sound off). Replies like `LangInfo`.
    LangSetIms {
        ids: Vec<String>,
    },
    /// Settings, Date & time: the page as it stands (a `TimeInfoReply`).
    TimeInfo,
    /// Sets the clock from the network or not (polkit asks through the
    /// session's agent). Replies like `TimeInfo`.
    TimeSetAuto {
        on: bool,
    },
    /// Sets the time zone (only a zone `zone1970.tab` lists). Replies like
    /// `TimeInfo`.
    TimeSetZone {
        zone: String,
    },
    /// Settings, About: an `AboutInfoReply`.
    AboutInfo,
    /// Settings, For developers: a `DevInfoReply`.
    DevInfo,
    /// Turns remote login (`ssh.service`) on or off; the page asks first.
    /// Replies like `DevInfo`.
    DevSetSsh {
        on: bool,
    },
    /// Sends the assistant the fixed ask "set up developer tools" through the
    /// ask bar. Carries no text.
    DevAskTools,
    /// Settings, Printers & scanners: the printers with their state and ink
    /// (a `PrintListReply`).
    PrintList,
    /// Makes a printer from the latest list the default. Replies like
    /// `PrintList`.
    PrintSetDefault {
        name: String,
    },
    /// Sets a printer from the latest list to A4 paper. Replies like
    /// `PrintList`.
    PrintSetA4 {
        name: String,
    },
    /// Looks for printers on the network (a `PrintDiscoverReply`).
    PrintDiscover,
    /// Adds a printer from the latest discovery (the page asks first).
    /// Replies like `PrintList`.
    PrintAdd {
        token: String,
    },
    /// Removes a printer from the latest list (the page asks first). Replies
    /// like `PrintList`.
    PrintRemove {
        name: String,
    },
    /// The scanners the computer can reach (a `ScanListReply`).
    ScanList,
    /// Scans one page from a scanner of the latest list and saves it as a PDF
    /// in Documents (a `ScanDoneReply`).
    ScanToPdf {
        token: String,
    },
    /// Settings, Storage & Bin: the disk, the drives and the old desktop row
    /// (a `StorageInfoReply`).
    StorageInfo,
    /// Asks the assistant to free up space, as the fixed ask "free up space"
    /// through the dock. Carries no text; the assistant asks first.
    StorageFreeUp,
    /// The Bin's item count and size (a `BinInfoReply`).
    StorageBinInfo,
    /// How many items Empty Bin would delete, with the exact question (a
    /// `BinEmptyAsk`). Remembers which, so nothing binned later is lost.
    StorageBinEmptyRequest,
    /// Deletes the items the last request counted (a `BinEmptyDone`).
    StorageBinEmptyConfirm,
    /// Settings, Security: firewall, disk encryption and Secure Boot, read
    /// only (a `SecurityInfoReply`).
    SecurityInfo,
    /// Settings, Updates & recovery: the page as it stands (an
    /// `UpdatesReply`).
    UpdatesInfo,
    /// Chooses how updates are installed. Replies like `UpdatesInfo`.
    UpdatesSetMode {
        mode: UpdateMode,
    },
    /// Sets the overnight window, whole hours; the start must be at least an
    /// hour before the end. Replies like `UpdatesInfo`.
    UpdatesSetWindow {
        from_hour: u8,
        to_hour: u8,
    },
    /// Goes back to before an installed update from the latest history (the
    /// page asks first; the computer restarts once). Replies like
    /// `UpdatesInfo`.
    UpdatesRollback {
        id: String,
    },
    /// Settings, Accounts: the people on this computer (an
    /// `AccountsListReply`).
    AccountsList,
    /// Changes the signed-in person's own full name (an `AccountsListReply`).
    AccountsSetName { name: String },
    /// Opens the host's file chooser for a picture and sets it as the
    /// signed-in person's picture (an `AccountsListReply`; `null` if the
    /// person cancelled). The page never names a path.
    AccountsPickPicture,
    /// Opens the host's own three-field password window (current, new,
    /// repeat). The page carries no password and learns only a
    /// `PasswordChangeReply`; `null` if the person cancelled.
    AccountsChangePassword,
}

/// A setting's value on the wire. Numbers with a fraction travel as whole
/// thousandths (`Milli(1250)` is 1.25), because a call carries integers only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum PrefValue {
    Bool(bool),
    #[ts(type = "number")]
    Int(i64),
    /// Thousandths of the real value.
    #[ts(type = "number")]
    Milli(i64),
    Str(String),
}

impl PrefValue {
    /// The typed value the prefs library works with.
    pub fn to_sys(&self) -> SysValue {
        match self {
            PrefValue::Bool(b) => SysValue::Bool(*b),
            PrefValue::Int(n) => SysValue::Int(*n),
            PrefValue::Milli(m) => SysValue::Double(*m as f64 / 1000.0),
            PrefValue::Str(s) => SysValue::Str(s.clone()),
        }
    }

    pub fn from_sys(v: &SysValue) -> PrefValue {
        match v {
            SysValue::Bool(b) => PrefValue::Bool(*b),
            SysValue::Int(n) => PrefValue::Int(*n),
            SysValue::Double(x) => PrefValue::Milli((x * 1000.0).round() as i64),
            SysValue::Str(s) => PrefValue::Str(s.clone()),
        }
    }
}

/// What the host tells a Settings page on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum SettingsEvent {
    /// A setting changed somewhere other than this page.
    Pref { key: PrefKey, value: PrefValue },
    /// agentd told the AI & privacy page something: list again.
    Ai(AiEvent),
    /// Networks appeared, went, or Wi-Fi changed: list again.
    Wifi,
    Wired,
    Vpn,
    Proxy,
    /// The screens or their layout changed: the new list.
    Displays {
        heads: Vec<DisplayHeadView>,
        main: Option<String>,
    },
    /// How loud the microphone is now, 0 to 100 (while the mic test is on).
    MicLevel { percent: u8 },
}

/// One line of Notes' list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct NoteRow {
    pub id: Uuid,
    /// The first line of the note, at most 80 characters (empty for a blank note).
    pub title: String,
    /// Unix seconds; plain number on the wire.
    #[ts(type = "number")]
    pub updated: i64,
    pub pinned: bool,
}

/// What start-up recovery did for one note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct Recovered {
    pub id: Uuid,
    /// The title of the text that was replaced; empty when there was none
    /// (the note's file was gone and was made again from the draft).
    pub earlier_title: String,
    /// Whether `NotesGet` on this id carries the earlier text as `backup`.
    pub has_backup: bool,
}

/// The reply to `NotesList`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct NotesListReply {
    pub notes: Vec<NoteRow>,
    pub recovered: Vec<Recovered>,
}

/// One note, as the editor shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct NoteView {
    pub id: Uuid,
    pub body: String,
    pub pinned: bool,
    #[ts(type = "number")]
    pub updated: i64,
    /// The text a start-up recovery replaced, for a read-only look.
    pub backup: Option<String>,
}

/// The reply to `NotesSummarise`. The words are the host's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum NotesSummary {
    /// The assistant's text and where it was worked out.
    Done {
        message: String,
        #[ts(as = "Option<WhereTs>")]
        place: Option<Where>,
    },
    /// The assistant wanted to do something instead; nothing was changed.
    Stopped { message: String },
    /// The assistant isn't running.
    Down { message: String },
}

/// What the host tells a Notes page on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum NotesEvent {
    /// The draft of this note was committed to its file (at Unix seconds).
    Saved {
        id: Uuid,
        #[ts(type = "number")]
        at: i64,
    },
}

/// The Calculator's tabs. There is no currency tab (ruling 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum CalcTab {
    Standard,
    Scientific,
    Convert,
}

/// How `CalcEval` reads `%` and which functions it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum EvalMode {
    Standard,
    Scientific,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum Angle {
    Degrees,
    Radians,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum ConvCategory {
    Length,
    Mass,
    Temperature,
    Volume,
    Area,
    Speed,
    Data,
}

/// One line of the Calculator's history, as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct HistoryRow {
    pub expr: String,
    pub result: String,
}

/// What the Convert tab shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct ConvertState {
    pub category: ConvCategory,
    pub from: String,
    pub to: String,
    /// What was typed in the `from` field.
    pub value: String,
}

/// Everything the Calculator keeps between runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct CalcState {
    pub mode: CalcTab,
    pub angle: Angle,
    /// Newest first, at most 30.
    pub history: Vec<HistoryRow>,
    pub convert: Option<ConvertState>,
}

/// The reply to `CalcEval` and `CalcConvert`: the answer as the person reads
/// it, or the plain words for what went wrong (then `text` is empty).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct CalcEvalReply {
    pub text: String,
    pub error: Option<String>,
    /// The backend's history after this call, newest first.
    pub history: Vec<HistoryRow>,
}

/// One unit the Convert tab offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct UnitView {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct UnitGroup {
    pub category: ConvCategory,
    pub units: Vec<UnitView>,
}

/// The reply to `CalcLoadState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct CalcLoadReply {
    /// `None` the first time (or when the file can't be read).
    pub state: Option<CalcState>,
    /// What each category offers; the units come from the engine, not the page.
    pub units: Vec<UnitGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum GroupingView {
    Western,
    Indian,
}

/// The reply to `CalcGrouping`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct CalcGroupingReply {
    pub grouping: GroupingView,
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
    /// Settings' own calls, and the namespaces each of its pages uses (every
    /// later Settings task adds its calls inside one of these).
    Settings,
    Prefs,
    Net,
    Bt,
    Sound,
    Display,
    Power,
    Notify,
    Apps,
    Lang,
    Wallpaper,
    Ai,
    Print,
    Storage,
    Account,
    Sys,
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
            AppCall::CalcEval { .. }
            | AppCall::CalcConvert { .. }
            | AppCall::CalcLoadState
            | AppCall::CalcSaveState { .. }
            | AppCall::CalcGrouping => AppNs::Calc,
            AppCall::NotesList
            | AppCall::NotesGet { .. }
            | AppCall::NotesNew
            | AppCall::NotesDraft { .. }
            | AppCall::NotesSave { .. }
            | AppCall::NotesDelete { .. }
            | AppCall::NotesRestore { .. }
            | AppCall::NotesSummarise { .. }
            | AppCall::NotesToggleItem { .. } => AppNs::Notes,
            AppCall::FilesPlaces
            | AppCall::FilesList { .. }
            | AppCall::FilesOpen { .. }
            | AppCall::FilesOpenWithList { .. }
            | AppCall::FilesOpenWith { .. }
            | AppCall::FilesNewFolder { .. }
            | AppCall::FilesRename { .. }
            | AppCall::FilesClipboardSet { .. }
            | AppCall::FilesPaste { .. }
            | AppCall::FilesDragStart { .. }
            | AppCall::FilesDrop { .. }
            | AppCall::FilesDragEnd
            | AppCall::FilesTrash { .. }
            | AppCall::FilesDeleteForever { .. }
            | AppCall::FilesUndo
            | AppCall::FilesBinList
            | AppCall::FilesBinRestore { .. }
            | AppCall::FilesBinEmptyRequest
            | AppCall::FilesBinEmptyConfirm
            | AppCall::FilesPreview { .. }
            | AppCall::FilesSearch { .. }
            | AppCall::FilesSmart { .. }
            | AppCall::FilesDrives
            | AppCall::FilesMount { .. }
            | AppCall::FilesEject { .. }
            | AppCall::FilesConnect { .. } => AppNs::Files,
            AppCall::PrefsGet { .. }
            | AppCall::PrefsSet { .. }
            | AppCall::AccessInfo
            | AppCall::InputShortcuts
            | AppCall::InputSetShortcut { .. }
            | AppCall::InputResetShortcut { .. }
            | AppCall::InputResetAll => AppNs::Prefs,
            AppCall::NetWifiList
            | AppCall::NetWifiSetEnabled { .. }
            | AppCall::NetWifiConnect { .. }
            | AppCall::NetWifiForget { .. }
            | AppCall::NetWifiHidden { .. }
            | AppCall::NetWiredList
            | AppCall::NetHotspotSet { .. }
            | AppCall::NetVpnList
            | AppCall::NetVpnSet { .. }
            | AppCall::NetProxyGet
            | AppCall::NetProxySet { .. }
            | AppCall::NetMeteredSet { .. } => AppNs::Net,
            AppCall::DisplaysList
            | AppCall::DisplaysSetLayout { .. }
            | AppCall::DisplaysMakeMain { .. }
            | AppCall::DisplaysSetMode { .. }
            | AppCall::DisplaysSetScale { .. } => AppNs::Display,
            AppCall::SoundList
            | AppCall::SoundSetVolume { .. }
            | AppCall::SoundSetOutput { .. }
            | AppCall::SoundSetInput { .. }
            | AppCall::SoundSetAppVolume { .. }
            | AppCall::SoundMicTest { .. }
            | AppCall::SoundPlayAlert { .. } => AppNs::Sound,
            AppCall::PowerInfo
            | AppCall::PowerSetProfile { .. }
            | AppCall::PowerRestartIntoWindows => AppNs::Power,
            AppCall::WallpaperPickPhoto
            | AppCall::WallpaperList
            | AppCall::WallpaperRemovePhoto { .. }
            | AppCall::ThemeExport
            | AppCall::ThemeImport => AppNs::Wallpaper,
            AppCall::AiOverview
            | AppCall::AiSetTier { .. }
            | AppCall::AiSetDeviceOnly { .. }
            | AppCall::AiSetKey
            | AppCall::AiSetPref { .. }
            | AppCall::AiAddCloudFolder
            | AppCall::AiRemoveCloudFolder { .. }
            | AppCall::AiNeverShowList
            | AppCall::AiNeverShowSet { .. }
            | AppCall::AiPrivacyDashboard => AppNs::Ai,
            AppCall::AppsDefaultsList
            | AppCall::AppsDefaultSet { .. }
            | AppCall::AppsStartupList
            | AppCall::AppsStartupSet { .. }
            | AppCall::AppsPermissions
            | AppCall::AppsRevoke { .. } => AppNs::Apps,
            AppCall::LangInfo
            | AppCall::LangSetLanguage { .. }
            | AppCall::LangSetRegion { .. }
            | AppCall::LangSetLayouts { .. }
            | AppCall::LangSetIms { .. } => AppNs::Lang,
            AppCall::NotifyRulesList
            | AppCall::NotifyRuleSet { .. }
            | AppCall::NotifyAlertPreview => AppNs::Notify,
            AppCall::TimeInfo
            | AppCall::TimeSetAuto { .. }
            | AppCall::TimeSetZone { .. }
            | AppCall::AboutInfo
            | AppCall::DevInfo
            | AppCall::DevSetSsh { .. }
            | AppCall::DevAskTools
            | AppCall::SecurityInfo
            | AppCall::UpdatesInfo
            | AppCall::UpdatesSetMode { .. }
            | AppCall::UpdatesSetWindow { .. }
            | AppCall::UpdatesRollback { .. } => AppNs::Sys,
            AppCall::AccountsList
            | AppCall::AccountsSetName { .. }
            | AppCall::AccountsPickPicture
            | AppCall::AccountsChangePassword => AppNs::Account,
            AppCall::StorageInfo
            | AppCall::StorageFreeUp
            | AppCall::StorageBinInfo
            | AppCall::StorageBinEmptyRequest
            | AppCall::StorageBinEmptyConfirm => AppNs::Storage,
            AppCall::PrintList
            | AppCall::PrintSetDefault { .. }
            | AppCall::PrintSetA4 { .. }
            | AppCall::PrintDiscover
            | AppCall::PrintAdd { .. }
            | AppCall::PrintRemove { .. }
            | AppCall::ScanList
            | AppCall::ScanToPdf { .. } => AppNs::Print,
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
        AppId::Settings => matches!(
            ns,
            AppNs::App
                | AppNs::Agent
                | AppNs::Settings
                | AppNs::Prefs
                | AppNs::Net
                | AppNs::Bt
                | AppNs::Sound
                | AppNs::Display
                | AppNs::Power
                | AppNs::Notify
                | AppNs::Apps
                | AppNs::Lang
                | AppNs::Wallpaper
                | AppNs::Ai
                | AppNs::Print
                | AppNs::Storage
                | AppNs::Account
                | AppNs::Sys
        ),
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
