//! What an app page may ask its host to do.
//!
//! Rules for every call added here (and in later tasks), the same as SP1's:
//! no field names a command, program, path or URL (files are tokens); no field
//! carries a secret; the variant name starts with its namespace and
//! `namespace()` maps it; integers only (no f32/f64); no u64 in a call.

use pikko_bridge::{AgentCard, WhereTs};
use pikko_appsrc::Source;
use pikko_ipc::Where;

use crate::files::SmartFolder;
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
    /// "Make Pikko your desktop" (`pikko-app convert`, started by
    /// `pikko-convert`). Its only permission is the `convert` namespace.
    Convert,
    /// The hardware check (`pikko-app hwcheck`, opened once on the first live
    /// login). Its only permission is the `hw_check` namespace.
    HwCheck,
    // Sub-project 7. None of these may call the `Agent` namespace.
    Store,
    Docs,
    Sheets,
    Slides,
    Photos,
    Music,
    /// The template window every made app runs in (`pikko-app made <id>`).
    MadeApp,
    /// Decoded only by the separate `pikko-camera` binary, never by `pikko-app`.
    Camera,
}

impl AppId {
    /// The app's id on the bus and in its `.desktop` file.
    pub fn app_id(&self) -> &'static str {
        match self {
            AppId::Calculator => "org.pikkoos.Calculator",
            AppId::Notes => "org.pikkoos.Notes",
            AppId::Files => "org.pikkoos.Files",
            AppId::Viewer => "org.pikkoos.Viewer",
            AppId::Convert => "org.pikkoos.Convert",
            AppId::HwCheck => "org.pikkoos.HwCheck",
            AppId::Store => "org.pikkoos.AppStore",
            AppId::Docs => "org.pikkoos.Docs",
            AppId::Sheets => "org.pikkoos.Sheets",
            AppId::Slides => "org.pikkoos.Slides",
            AppId::Photos => "org.pikkoos.Photos",
            AppId::Music => "org.pikkoos.Music",
            AppId::MadeApp => "org.pikkoos.MadeApp",
            AppId::Camera => "org.pikkoos.Camera",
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
    /// "Make Pikko your desktop" (the Convert app only): one of the fixed
    /// [`ConvertCall`]s. None carries a path, a command or a package name.
    Convert {
        call: ConvertCall,
    },
    /// The hardware check (the HwCheck app only): one of the fixed
    /// [`HwCall`]s. None carries a path, a command or any text.
    HwCheck {
        call: HwCall,
    },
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
    /// Store: get the app list ready (`refresh all` in the module). The reply
    /// says which sources could not be reached (`{offline, snap_down}`).
    StoreRefresh,
    /// Store: one search over Ubuntu, the Snap Store, Flathub, made apps and
    /// pinned websites. `query` is at most 100 characters; at most 30 rows
    /// come back, each `{ default, others }`.
    StoreSearch {
        query: String,
    },
    /// Store: sizes, permission lines and whether the Snap service is
    /// installed first. `id` is checked with `AppRef::parse` before anything else.
    StoreDetail {
        #[ts(type = "\"apt\" | \"snap\" | \"flatpak\"")]
        source: Source,
        id: String,
    },
    /// Store: ask to install. The question is shown on the shell's dock, never
    /// in this window; the outcome comes back as a store event.
    StoreInstall {
        #[ts(type = "\"apt\" | \"snap\" | \"flatpak\"")]
        source: Source,
        id: String,
    },
    /// Store: ask to remove an installed app (the same dock question).
    StoreRemove {
        #[ts(type = "\"apt\" | \"snap\" | \"flatpak\"")]
        source: Source,
        id: String,
    },
    /// Store: what is installed, and the pinned websites.
    StoreInstalled,
    /// Store: pin a website as an app. `site` is the one address the person
    /// types (the field is not called `url`); the module validates it.
    StoreWebAppAdd {
        name: String,
        site: String,
    },
    /// Store: remove a pinned website (only a launcher Pikko made).
    StoreWebAppRemove {
        id: String,
    },
    /// Store: the apps Pikko made for the person.
    StoreMadeApps,
    /// Store: ask to remove a made app (a dock question).
    StoreMadeRemove {
        id: String,
    },
    /// Docs: open the document a host token names (a token from the launch
    /// arguments, the open dialog or the Files hand-off, never a path). The
    /// body comes back at `pikko://app/docs/body/<token>` (at most 5 MiB), with
    /// the document's pictures as `pikko://app/docs/asset/<sha256>`. A Word or
    /// other Office file is not imported: the reply says so and names the
    /// OnlyOffice hand-off instead.
    DocsOpen {
        token: String,
    },
    /// Docs: a new, blank, unsaved document (the same reply as `DocsOpen`).
    DocsNew,
    /// Docs: start sending the editor's `Document` JSON up in chunks (the
    /// bridge cap is 64 KB; a chunk is at most 48 KB). `total` is the exact
    /// byte length of the whole text. The reply is `{ upload }`. Over 5 MiB is
    /// refused in plain words.
    DocsSaveBegin {
        total: u32,
    },
    /// Docs: chunk number `seq` (the first is 0) of an upload.
    DocsSaveChunk {
        upload: u32,
        seq: u32,
        text: String,
    },
    /// Docs: the upload is whole. The module assembles, parses, validates and
    /// writes the file the window's document lives in (chosen with
    /// `DocsSaveAs` the first time).
    DocsSaveEnd {
        upload: u32,
    },
    /// Docs: the upload is the autosave text; it goes to the window's draft
    /// slot, never to the document's file.
    DocsDraftEnd {
        upload: u32,
    },
    /// Docs: this window's draft is not needed any more (saved, or the person
    /// chose not to keep the changes).
    DocsDraftClear,
    /// Docs: is there unsaved text kept from an earlier run whose owner is
    /// gone? (`{ found, message }`).
    DocsRecoverFind,
    /// Docs: open that kept text as a new, unsaved document.
    DocsRecoverTake,
    /// Docs: throw the kept text away (the person said so).
    DocsRecoverDrop,
    /// Docs: the native Save As dialog. The place chosen is kept by the host
    /// for the next `DocsSaveEnd`; the reply is `{ name }` or `{ cancelled }`.
    DocsSaveAs,
    /// Docs: the native open dialog for a picture. The module sniffs PNG or
    /// JPEG, keeps it and answers `{ asset, url }`.
    DocsAddImage,
    /// Docs: the native open dialog for a document to open (Pikko's own, or an
    /// Office file, which `DocsOpen` then answers with the hand-off). The reply
    /// is `{ token, name }` for `DocsOpen`, or `{ cancelled }`.
    DocsPickOpen,
    /// Docs: the native open dialog for a file to describe a new document
    /// from; the reply is `{ token, name }` for `DocsMakeFromPrompt`.
    DocsPickSource,
    /// Docs: write a Word or PDF copy beside the saved document (never over
    /// another file). No assistant is involved.
    DocsExport {
        format: ExportFormat,
    },
    /// Docs: heavy editing in OnlyOffice, on a copy (see [`HandoffStep`]).
    DocsEditInOnlyOffice {
        step: HandoffStep,
    },
    /// Docs: ask the assistant to rewrite `selection` as `instruction` says.
    /// The reply is the suggestion as text with where it was worked out, or
    /// the assistant's plain refusal.
    DocsAsk {
        instruction: String,
        selection: String,
    },
    /// Docs: ask the assistant to make a new document from a description and
    /// at most five files, given as host tokens. Sending files to the cloud
    /// asks first, on the shell's dock.
    DocsMakeFromPrompt {
        prompt: String,
        sources: Vec<String>,
    },
    /// Sheets: open the workbook a host token names (launch argument, the open
    /// dialog or the Files hand-off, never a path). The workbook lives in the
    /// module; the reply is `{ name, saved, sheets: [{ name, rows, cols }] }`.
    SheetsOpen {
        token: String,
    },
    /// Sheets: a new, blank, unsaved workbook (the same reply as `SheetsOpen`).
    SheetsNew,
    /// Sheets: the workbook this window already holds, when the page started
    /// again after being hidden (`{ open: false }` when there is none).
    SheetsCurrent,
    /// Sheets: set one cell to what the person typed. The module checks it
    /// again and works the formulas out in Rust. The reply is the list of
    /// cells whose shown value changed (the cell itself first), or
    /// `{ unsupported }` / an error in plain words, with nothing changed.
    SheetsSetCell {
        sheet: u32,
        row: u32,
        col: u32,
        input: String,
    },
    /// Sheets: how a cell's number is shown.
    SheetsSetFormat {
        sheet: u32,
        row: u32,
        col: u32,
        #[ts(
            type = "\"general\" | \"number2\" | \"percent\" | \"rupee\" | \"rupee_lakh\" | \"date\""
        )]
        fmt: SheetFormat,
    },
    /// Sheets: the shown values of one window of cells, at most 60 rows by 30
    /// columns per call (the grid only ever draws what is visible).
    SheetsWindow {
        sheet: u32,
        row0: u32,
        rows: u32,
        col0: u32,
        cols: u32,
    },
    /// Sheets: write the workbook to its file (`SheetsSaveAs` chooses it the
    /// first time).
    SheetsSave,
    /// Sheets: the native Save As dialog; `{ name }` or `{ cancelled }`.
    SheetsSaveAs,
    /// Sheets: the native open dialog; `{ token, name }` or `{ cancelled }`.
    SheetsPickOpen,
    /// Sheets: keep the unsaved workbook in this window's draft slot.
    SheetsAutosave,
    /// Sheets: was a workbook kept from an earlier run (`{ found }`)?
    SheetsRecoverFind,
    /// Sheets: open the kept workbook as a new, unsaved one.
    SheetsRecoverTake,
    /// Sheets: throw the kept workbook away (the person said so).
    SheetsRecoverDrop,
    /// Sheets: write an Excel or PDF copy beside the saved workbook (never
    /// over another file). No assistant is involved.
    SheetsExport {
        #[ts(type = "\"xlsx\" | \"pdf\"")]
        format: SheetExportFormat,
    },
    /// Sheets: heavy editing in OnlyOffice, on a copy (see [`HandoffStep`]).
    SheetsEditInOnlyOffice {
        step: HandoffStep,
    },
    /// Sheets: ask the assistant to change cells. The module sends the range
    /// (at most 20 KB as `row,col: input` lines) and checks every edit that
    /// comes back before the page sees it. The reply is `{ edits: [{ row,
    /// col, input, before }], where }` or `{ refused }`.
    SheetsAsk {
        instruction: String,
        sheet: u32,
        row0: u32,
        rows: u32,
        col0: u32,
        cols: u32,
    },
    /// Sheets: apply a checked list of edits as one step (all or none, at most
    /// 500). The reply is the cells that changed.
    SheetsApply {
        sheet: u32,
        edits: Vec<SheetEdit>,
    },
    /// Sheets: the charts of a sheet with their numbers worked out.
    SheetsCharts {
        sheet: u32,
    },
    /// Sheets: add a chart from A1 ranges typed by the person.
    SheetsChartAdd {
        sheet: u32,
        #[ts(type = "\"bar\" | \"line\" | \"pie\"")]
        kind: SheetChartKind,
        title: String,
        values: String,
        labels: Option<String>,
    },
    /// Slides: open the deck a host token names (launch argument, the open
    /// dialog or the Files hand-off, never a path). The body comes back at
    /// `pikko://app/slides/body/<token>` (at most 5 MiB), with the deck's
    /// pictures as `pikko://app/slides/asset/<sha256>`. A PowerPoint or other
    /// Office file is not imported: the reply names the OnlyOffice hand-off.
    SlidesOpen {
        token: String,
    },
    /// Slides: a new, blank, unsaved deck (the same reply as `SlidesOpen`).
    SlidesNew,
    /// Slides: start sending the editor's `Deck` JSON up in chunks (a chunk is
    /// at most 48 KB). `total` is the exact byte length of the whole text. The
    /// reply is `{ upload }`; over 5 MiB is refused in plain words.
    SlidesSaveBegin {
        total: u32,
    },
    /// Slides: chunk number `seq` (the first is 0) of an upload.
    SlidesSaveChunk {
        upload: u32,
        seq: u32,
        text: String,
    },
    /// Slides: the upload is whole. The module assembles, parses, validates
    /// and writes the file the window's deck lives in (chosen with
    /// `SlidesSaveAs` the first time). The saved deck is also what a
    /// slideshow shows.
    SlidesSaveEnd {
        upload: u32,
    },
    /// Slides: the native Save As dialog; `{ name }` or `{ cancelled }`.
    SlidesSaveAs,
    /// Slides: the native open dialog for a deck; `{ token, name }` or
    /// `{ cancelled }`.
    SlidesPickOpen,
    /// Slides: the native open dialog for a picture (PNG or JPEG); the module
    /// keeps it and answers `{ asset, url }`.
    SlidesAddImage,
    /// Slides: the native open dialog for the document a deck is made from;
    /// the reply is `{ token, name }` for `SlidesFromDocument`.
    SlidesPickDocument,
    /// Slides: write a PowerPoint or PDF copy beside the saved deck (never
    /// over another file). No assistant is involved.
    SlidesExport {
        format: SlideExportFormat,
    },
    /// Slides: heavy editing in OnlyOffice, on a copy (see [`HandoffStep`]).
    SlidesEditInOnlyOffice {
        step: HandoffStep,
    },
    /// Slides: make a new deck from a document, named by a host token. The
    /// module resolves the token to a path only inside the one request to the
    /// assistant (`docs.create { kind: "deck" }`). Sending the document to the
    /// cloud asks first, on the shell's dock; with no model the template deck
    /// with placeholders is made on this device. The reply is `{ state }`:
    /// `done` with `{ token, name }`, or `waiting`, and a `made` event later.
    SlidesFromDocument {
        token: String,
    },
    /// Slides: start the slideshow at slide `from` (0-based) of the saved
    /// deck. The module tells the shell (`Shell1.SetPresenting(true)`) so
    /// notifications are held; the reply says how many slides there are.
    SlidesPresent {
        from: u32,
    },
    /// Slides: the slideshow is over (the shell is told `SetPresenting(false)`).
    SlidesEndPresent,
    /// Photos: the library's groups, newest or biggest first (`{ groups: [{
    /// key, title, count, cover }], scan }`). `by` is place or month; a place
    /// group holds only photos with GPS near a known city, named from the
    /// offline places file.
    PhotosGroups {
        by: PhotoGroupBy,
    },
    /// Photos: one page of a group (`group` is `all` or a key `PhotosGroups`
    /// gave), at most 200 items: `{ items: [{ id, w, h, taken, name, thumb:
    /// "pikko://app/photos/thumb/<id>" }], total, scan }`.
    PhotosList {
        group: String,
        offset: u32,
        limit: u32,
    },
    /// Photos: open one photo in the viewer. The reply names the image the
    /// host serves at `pikko://app/photos/view/<id>` (long edge at most 2,400
    /// px) with its date and place text.
    PhotosOpen {
        #[ts(type = "number")]
        id: i64,
    },
    /// Photos: the edited photo as a small preview, served at
    /// `pikko://app/photos/preview/<id>` (nothing is written).
    PhotosEditPreview {
        #[ts(type = "number")]
        id: i64,
        edits: PhotoEdits,
    },
    /// Photos: write the edits as a new copy beside the photo; the original
    /// is never changed. The reply names the new copy.
    PhotosEditSave {
        #[ts(type = "number")]
        id: i64,
        edits: PhotoEdits,
    },
    /// Photos: move the photo to the Bin (never removes it). The Bin in Files
    /// restores it.
    PhotosDelete {
        #[ts(type = "number")]
        id: i64,
    },
    /// Photos: look through the Pictures folder again.
    PhotosRescan,
    /// Photos: stop the look-through; what was found stays.
    PhotosScanCancel,
    /// Music: the seven mixes, each with how many songs it holds now.
    /// Mixes are made on this device by rules over the library's tags.
    MusicMixes,
    /// Music: start one of the seven mixes. The engine is called directly;
    /// the page never goes through agentd.
    MusicPlayMix {
        mix: MixName,
    },
    /// Music: search the library (title, artist, album). `query` is at most
    /// 100 characters; the answer holds at most 100 songs.
    MusicSearch {
        query: String,
    },
    /// Music: play this song (a library number, never a path) and queue the
    /// results that were last listed after it.
    MusicPlay {
        #[ts(type = "number")]
        track: i64,
    },
    /// Music: pause.
    MusicPause,
    /// Music: carry on after a pause.
    MusicResume,
    /// Music: the next song in the queue.
    MusicNext,
    /// Music: the song before, or the start of this one a few seconds in.
    MusicPrevious,
    /// Music: jump to this many seconds into the song.
    MusicSeek {
        seconds: u32,
    },
    /// Music: volume, 0 to 100 percent.
    MusicVolume {
        percent: u8,
    },
    /// Music: what is playing now and the queue after it.
    MusicQueue,
    /// Music: shuffle the queue (the current song stays first) or put it back.
    MusicShuffle {
        on: bool,
    },
    /// Music: repeat mode for the queue.
    MusicRepeat {
        mode: Repeat,
    },
    /// Music: look through the Music folder again.
    MusicRescan,
    /// Camera: open the camera and show the preview. The camera is held only
    /// while the window is visible and the mode needs it.
    CameraStart,
    /// Camera: let the camera go (a video being recorded is finished first).
    CameraStop,
    /// Camera: switch between photo, video, scan and the call check.
    CameraMode {
        mode: CamMode,
    },
    /// Camera: take a photo, or start (and stop) a video.
    CameraShutter,
    /// Camera: grab a frame as the next page of a scan (`{ found: bool }`).
    CameraScanAdd,
    /// Camera: straighten and enhance the pages and save one PDF in Documents.
    CameraScanFinish {
        mode: ScanEnhance,
    },
    /// Camera: throw the pages grabbed so far away.
    CameraScanDiscard,
    /// Made app: the value kept under `key` (`{"value": <json or null>}`).
    /// `key` is `^[a-z0-9_-]{1,40}$`; the host checks it.
    MadeDataGet {
        key: String,
    },
    /// Made app: keep `value` (at most 256 KB of JSON) under `key`.
    MadeDataSet {
        key: String,
        #[ts(type = "unknown")]
        value: serde_json::Value,
    },
    /// Made app: every key kept (`{"keys": [...]}`).
    MadeDataList,
    /// Made app: show a banner under the app's own name, only when its
    /// manifest has the notify capability. Plain text, at most 200 characters.
    MadeNotify {
        text: String,
    },
}

/// The Office-style copies an app can write beside a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum ExportFormat {
    Docx,
    Pdf,
}

/// The copies Slides can write beside a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum SlideExportFormat {
    Pptx,
    Pdf,
}

/// The steps of the OnlyOffice hand-off. The page names a step and nothing
/// else; the module picks the file, the programs and their arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum HandoffStep {
    /// Is OnlyOffice offered here (x86_64) and is it installed?
    Check,
    /// Open a copy of the saved document in OnlyOffice (or say it is not installed).
    Open,
    /// Open the App store on OnlyOffice's page, where the normal install runs.
    Install,
}

/// The seven mixes Music makes, by the names the `org.pikkoos.Music1` door
/// also accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum MixName {
    RecentlyAdded,
    OnRepeat,
    Focus,
    Evening,
    Workout,
    Tamil,
    Hindi,
}

/// What the queue does at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum Repeat {
    Off,
    All,
    One,
}

/// What the Camera is for just now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum CamMode {
    Photo,
    Video,
    Scan,
    Call,
}

/// How a scanned page is cleaned up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum ScanEnhance {
    Colour,
    Grey,
    Bw,
}

/// How Photos groups the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum PhotoGroupBy {
    Place,
    Month,
}

/// A crop as hundredths of a percent of the rotated photo (0 to 10,000), so
/// no number on the wire is a fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct PhotoCrop {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

/// The edits Photos can make, each of brightness, contrast and saturation
/// from -100 to 100. The module checks the ranges again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct PhotoEdits {
    pub rotate_quarters: u8,
    pub crop: Option<PhotoCrop>,
    pub brightness: i8,
    pub contrast: i8,
    pub saturation: i8,
    pub auto: bool,
}

/// How a Sheets cell's number is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum SheetFormat {
    General,
    Number2,
    Percent,
    Rupee,
    RupeeLakh,
    Date,
}

/// The copies Sheets can write beside a workbook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum SheetExportFormat {
    Xlsx,
    Pdf,
}

/// The kinds of chart Sheets draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum SheetChartKind {
    Bar,
    Line,
    Pie,
}

/// One cell edit (0-based row and column).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub struct SheetEdit {
    pub row: u32,
    pub col: u32,
    pub input: String,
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
    /// Only the Convert app's.
    Convert,
    /// Only the hardware check's.
    HwCheck,
    Store,
    Docs,
    Sheets,
    Slides,
    Photos,
    Music,
    MadeApp,
    Camera,
}

/// What the Convert app's page may ask for: a fixed list, mirroring
/// `pikko_convert::ui_backend::ConvertCall` one for one (the host maps each
/// to it). Nothing here names a path, a command, a package or a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum ConvertCall {
    Preflight,
    Start,
    Status,
    Undo,
    RemoveOldDesktop,
    Restart,
}

/// What the hardware check page may ask for: a fixed list, mirroring
/// `pikko_hwcheck::ui_backend::HwCall` one for one (the host maps each to
/// it). `SaveResults` carries nothing: the host saves what the last check
/// found, where the person chooses in its own window, so no path, URL or text
/// crosses from the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/apps/")]
pub enum HwCall {
    Run,
    RunSleepTest,
    SaveResults,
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
            AppCall::Convert { .. } => AppNs::Convert,
            AppCall::HwCheck { .. } => AppNs::HwCheck,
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
            AppCall::StoreRefresh
            | AppCall::StoreSearch { .. }
            | AppCall::StoreDetail { .. }
            | AppCall::StoreInstall { .. }
            | AppCall::StoreRemove { .. }
            | AppCall::StoreInstalled
            | AppCall::StoreWebAppAdd { .. }
            | AppCall::StoreWebAppRemove { .. }
            | AppCall::StoreMadeApps
            | AppCall::StoreMadeRemove { .. } => AppNs::Store,
            AppCall::DocsOpen { .. }
            | AppCall::DocsNew
            | AppCall::DocsSaveBegin { .. }
            | AppCall::DocsSaveChunk { .. }
            | AppCall::DocsSaveEnd { .. }
            | AppCall::DocsDraftEnd { .. }
            | AppCall::DocsDraftClear
            | AppCall::DocsRecoverFind
            | AppCall::DocsRecoverTake
            | AppCall::DocsRecoverDrop
            | AppCall::DocsSaveAs
            | AppCall::DocsAddImage
            | AppCall::DocsPickOpen
            | AppCall::DocsPickSource
            | AppCall::DocsExport { .. }
            | AppCall::DocsEditInOnlyOffice { .. }
            | AppCall::DocsAsk { .. }
            | AppCall::DocsMakeFromPrompt { .. } => AppNs::Docs,
            AppCall::SheetsOpen { .. }
            | AppCall::SheetsNew
            | AppCall::SheetsCurrent
            | AppCall::SheetsSetCell { .. }
            | AppCall::SheetsSetFormat { .. }
            | AppCall::SheetsWindow { .. }
            | AppCall::SheetsSave
            | AppCall::SheetsSaveAs
            | AppCall::SheetsPickOpen
            | AppCall::SheetsAutosave
            | AppCall::SheetsRecoverFind
            | AppCall::SheetsRecoverTake
            | AppCall::SheetsRecoverDrop
            | AppCall::SheetsExport { .. }
            | AppCall::SheetsEditInOnlyOffice { .. }
            | AppCall::SheetsAsk { .. }
            | AppCall::SheetsApply { .. }
            | AppCall::SheetsCharts { .. }
            | AppCall::SheetsChartAdd { .. } => AppNs::Sheets,
            AppCall::SlidesOpen { .. }
            | AppCall::SlidesNew
            | AppCall::SlidesSaveBegin { .. }
            | AppCall::SlidesSaveChunk { .. }
            | AppCall::SlidesSaveEnd { .. }
            | AppCall::SlidesSaveAs
            | AppCall::SlidesPickOpen
            | AppCall::SlidesAddImage
            | AppCall::SlidesPickDocument
            | AppCall::SlidesExport { .. }
            | AppCall::SlidesEditInOnlyOffice { .. }
            | AppCall::SlidesFromDocument { .. }
            | AppCall::SlidesPresent { .. }
            | AppCall::SlidesEndPresent => AppNs::Slides,
            AppCall::PhotosGroups { .. }
            | AppCall::PhotosList { .. }
            | AppCall::PhotosOpen { .. }
            | AppCall::PhotosEditPreview { .. }
            | AppCall::PhotosEditSave { .. }
            | AppCall::PhotosDelete { .. }
            | AppCall::PhotosRescan
            | AppCall::PhotosScanCancel => AppNs::Photos,
            AppCall::MusicMixes
            | AppCall::MusicPlayMix { .. }
            | AppCall::MusicSearch { .. }
            | AppCall::MusicPlay { .. }
            | AppCall::MusicPause
            | AppCall::MusicResume
            | AppCall::MusicNext
            | AppCall::MusicPrevious
            | AppCall::MusicSeek { .. }
            | AppCall::MusicVolume { .. }
            | AppCall::MusicQueue
            | AppCall::MusicShuffle { .. }
            | AppCall::MusicRepeat { .. }
            | AppCall::MusicRescan => AppNs::Music,
            AppCall::CameraStart
            | AppCall::CameraStop
            | AppCall::CameraMode { .. }
            | AppCall::CameraShutter
            | AppCall::CameraScanAdd
            | AppCall::CameraScanFinish { .. }
            | AppCall::CameraScanDiscard => AppNs::Camera,
            AppCall::MadeDataGet { .. }
            | AppCall::MadeDataSet { .. }
            | AppCall::MadeDataList
            | AppCall::MadeNotify { .. } => AppNs::MadeApp,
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
        // The convert bundle may make a ConvertCall and the host's own calls,
        // nothing else: no Files, Agent, Notes, Calc or Viewer call.
        AppId::Convert => matches!(ns, AppNs::App | AppNs::Convert),
        // The hardware check may make an HwCall and the host's own calls,
        // nothing else: no Files, Agent, Notes, Calc, Viewer or Convert call.
        AppId::HwCheck => matches!(ns, AppNs::App | AppNs::HwCheck),
        // Sub-project 7: `App` plus the app's own namespace and nothing else.
        // None of them allows `Agent`: a page can neither ask, approve,
        // decline nor undo through agentd, and there is no `AgentInvoke`
        // call at all. Tools are requested by the app's Rust module only.
        AppId::Store => matches!(ns, AppNs::App | AppNs::Store),
        AppId::Docs => matches!(ns, AppNs::App | AppNs::Docs),
        AppId::Sheets => matches!(ns, AppNs::App | AppNs::Sheets),
        AppId::Slides => matches!(ns, AppNs::App | AppNs::Slides),
        AppId::Photos => matches!(ns, AppNs::App | AppNs::Photos),
        AppId::Music => matches!(ns, AppNs::App | AppNs::Music),
        AppId::MadeApp => matches!(ns, AppNs::App | AppNs::MadeApp),
        AppId::Camera => matches!(ns, AppNs::App | AppNs::Camera),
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
