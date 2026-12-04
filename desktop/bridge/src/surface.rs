//! Which surface may call which namespace (design 7.4).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A web surface the shell hosts. The host knows which surface a message
/// came from; the message itself never says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum Surface {
    MenuBar,
    Dock,
    ControlCentre,
    NotificationHistory,
    Banners,
    Osd,
    CommandBar,
    BinWindow,
    Dialog,
    WallpaperPicker,
    /// The full-screen overview of spaces and the go-back-in-time strip
    /// (Super+Tab).
    Overview,
    /// Every app, in sections (the dock's All apps, the command bar's Apps).
    AppsGrid,
    /// The screenshot and screen-recording bar (Shift+Print, the command
    /// bar's "Screenshot bar").
    ScreenshotBar,
    /// The "Pikko is using your computer" bar (computer control), one per
    /// screen. Its folder and test-hook name are `ccbar`.
    #[serde(rename = "ccbar")]
    ComputerControlBar,
    TestPage,
}

/// The group a call belongs to; permissions are granted per namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum Namespace {
    Surface,
    Shell,
    Agent,
    Apps,
    Windows,
    Net,
    Bt,
    Sound,
    Display,
    Focus,
    Notify,
    Search,
    Clip,
    Snippets,
    Power,
    Bin,
    Displays,
    Wallpaper,
    /// Pause, resume or stop a computer-control session (the bar's buttons).
    Cc,
    /// Presenting on another screen (the menu bar's item).
    Present,
    /// Spaces and the timeline (the overview).
    Spaces,
    /// Screenshots and screen recording (the screenshot bar).
    Capture,
}

/// Whether surface `s` may make calls in namespace `ns`. Anything not
/// listed is refused, so a new namespace starts out allowed nowhere.
pub fn allowed(s: Surface, ns: Namespace) -> bool {
    use Namespace as N;
    match s {
        Surface::MenuBar => matches!(ns, N::Surface | N::Shell | N::Power | N::Present),
        Surface::Dock => matches!(ns, N::Surface | N::Shell | N::Agent | N::Apps | N::Windows),
        Surface::ControlCentre => matches!(
            ns,
            N::Surface | N::Shell | N::Agent | N::Net | N::Bt | N::Sound | N::Display | N::Focus
        ),
        Surface::NotificationHistory | Surface::Banners => matches!(ns, N::Surface | N::Notify),
        Surface::Osd => matches!(ns, N::Surface),
        Surface::CommandBar => matches!(
            ns,
            N::Surface
                | N::Shell
                | N::Agent
                | N::Apps
                | N::Windows
                | N::Search
                | N::Clip
                | N::Snippets
                | N::Power
                | N::Bin
        ),
        Surface::BinWindow => matches!(ns, N::Surface | N::Bin | N::Agent),
        Surface::Dialog => matches!(ns, N::Surface | N::Power | N::Displays),
        Surface::WallpaperPicker => matches!(ns, N::Surface | N::Wallpaper),
        Surface::Overview => matches!(ns, N::Surface | N::Spaces | N::Windows | N::Agent),
        Surface::AppsGrid => matches!(ns, N::Surface | N::Apps | N::Agent),
        Surface::ScreenshotBar => matches!(ns, N::Surface | N::Capture),
        Surface::ComputerControlBar => matches!(ns, N::Surface | N::Cc),
        Surface::TestPage => matches!(ns, N::Surface),
    }
}
