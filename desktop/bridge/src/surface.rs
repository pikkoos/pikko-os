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
    /// The lock screen, one per output (SP3).
    Lock,
    /// The login greeter (SP3).
    Greeter,
    /// First-run, a full-screen surface of the shell (SP3).
    FirstRun,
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
    Lock,
    Greeter,
    FirstRun,
    /// Pause, resume or stop a computer-control session (the bar's buttons).
    Cc,
    /// Presenting on another screen (the menu bar's item).
    Present,
}

/// Whether surface `s` may make calls in namespace `ns`. Anything not
/// listed is refused, so a new namespace starts out allowed nowhere.
pub fn allowed(s: Surface, ns: Namespace) -> bool {
    use Namespace as N;
    match s {
        Surface::MenuBar => matches!(ns, N::Surface | N::Shell | N::Power | N::Present),
        // The dock also ends the first-run tour (the host takes only
        // `FirstRunTourDone` from it).
        Surface::Dock => matches!(
            ns,
            N::Surface | N::Shell | N::Agent | N::Apps | N::Windows | N::FirstRun
        ),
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
        // The sign-in surfaces reach only their own namespace: the host, not
        // the page, talks to PAM, greetd and agentd.
        Surface::Lock => matches!(ns, N::Surface | N::Lock),
        Surface::Greeter => matches!(ns, N::Surface | N::Greeter),
        Surface::FirstRun => matches!(ns, N::Surface | N::FirstRun),
        Surface::ComputerControlBar => matches!(ns, N::Surface | N::Cc),
        Surface::TestPage => matches!(ns, N::Surface),
    }
}
