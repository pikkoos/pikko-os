//! The menu bar: one web surface per screen (top layer, 32 px reserved,
//! keyboard on demand), all showing the same state: the app in front, the
//! clock, Wi-Fi and battery (the `menu_bar` event), and the AI indicator
//! (the `indicator` event). The page is `pikko://shell/menubar/` with
//! `?output=<connector>` so it can show that screen's glass slice.
//!
//! Window titles, app names and Wi-Fi names reach the page only after
//! `pikko_shell_core::menubar::plain_text`, and never reach agentd.

use std::path::PathBuf;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{KeyboardMode, Layer};
use pikko_bridge::{BatteryView, Event, NetworkKind, WifiView};
use pikko_shell_core::appmatch::AppEntry;
use pikko_shell_core::menubar::{
    ClockFormat, FrontApp, FrontTracker, LocalTime, clock_text, front_app,
};
use pikko_shell_core::toplevel::Toplevel;
use pikko_web_host::layer::{Edges, LayerSpec};

use crate::native::wallpaper::MENU_BAR_HEIGHT;
use crate::services::status::Status;

/// The layer-shell namespace of every menu bar.
pub const NAMESPACE: &str = "pikko-menubar";

/// Where a menu bar sits on `monitor`: along the top, reserving its height.
pub fn spec(monitor: &gdk::Monitor) -> LayerSpec {
    LayerSpec {
        layer: Layer::Top,
        anchors: Edges {
            top: true,
            bottom: false,
            left: true,
            right: true,
        },
        exclusive: MENU_BAR_HEIGHT as i32,
        keyboard: KeyboardMode::OnDemand,
        monitor: Some(monitor.clone()),
        namespace: NAMESPACE,
    }
}

/// The page's query for the screen named `connector`.
pub fn query(connector: &str) -> String {
    let plain = !connector.is_empty()
        && connector
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if plain {
        format!("?output={connector}")
    } else {
        String::new()
    }
}

/// What every menu bar shows (besides the indicator).
#[derive(Default)]
pub struct MenuBarState {
    front: FrontTracker,
    front_app: Option<FrontApp>,
    /// Installed apps, read when a window first needs a name.
    apps: Option<Vec<AppEntry>>,
    clock: String,
    wifi: Option<WifiView>,
    network: NetworkKind,
    battery: Option<BatteryView>,
    /// Computer control is looking at the screen.
    looking: bool,
    /// The screen is being recorded (shows the same dot).
    recording: bool,
    /// Another program is sharing the screen (reason `Shared`); same dot.
    shared: bool,
}

impl MenuBarState {
    /// The `menu_bar` event for this state.
    pub fn event(&self) -> Event {
        Event::MenuBar {
            front_app: self.front_app.as_ref().map(|f| f.name.clone()),
            front_detail: self.front_app.as_ref().map(|f| f.detail.clone()),
            clock: self.clock.clone(),
            wifi: self.wifi.clone(),
            network: self.network,
            battery: self.battery,
            looking: self.looking || self.recording || self.shared,
        }
    }

    /// The front app's name, as shown (for the ask bar's placeholder).
    pub fn front_name(&self) -> Option<&str> {
        self.front_app.as_ref().map(|f| f.name.as_str())
    }

    /// Follows the windows; true when the front app shown changed.
    pub fn set_windows(&mut self, windows: &[Toplevel]) -> bool {
        let front = match self.front.front(windows) {
            Some(w) => {
                let apps = self
                    .apps
                    .get_or_insert_with(crate::services::apps::installed);
                front_app(w, apps)
            }
            None => None,
        };
        let changed = front != self.front_app;
        self.front_app = front;
        changed
    }

    /// The installed apps (read now if they haven't been), for naming
    /// windows elsewhere (the shut-down dialog's apps still open).
    pub fn apps(&mut self) -> Vec<AppEntry> {
        self.apps
            .get_or_insert_with(crate::services::apps::installed)
            .clone()
    }

    /// Installed apps changed: read them again when next needed.
    pub fn forget_apps(&mut self) {
        self.apps = None;
    }

    /// Computer control is looking at the screen (or stopped); true when
    /// that changed.
    pub fn set_looking(&mut self, looking: bool) -> bool {
        let changed = looking != self.looking;
        self.looking = looking;
        changed
    }

    /// The screen is being recorded (or stopped); true when that changed.
    /// The dot stays on while either this or computer control is on.
    pub fn set_recording(&mut self, recording: bool) -> bool {
        let changed = recording != self.recording;
        self.recording = recording;
        changed
    }

    /// Another program is sharing the screen (or no longer is); true when
    /// that changed. The dot stays on while any reason holds.
    pub fn set_shared(&mut self, shared: bool) -> bool {
        let changed = shared != self.shared;
        self.shared = shared;
        changed
    }

    /// The connection in use now, as the bar shows it.
    pub fn network(&self) -> NetworkKind {
        self.network
    }

    pub fn set_clock(&mut self, clock: String) -> bool {
        let changed = clock != self.clock;
        self.clock = clock;
        changed
    }

    pub fn set_status(&mut self, s: Status) -> bool {
        match s {
            Status::Battery(b) => {
                let changed = b != self.battery;
                self.battery = b;
                changed
            }
            Status::Network { kind, wifi } => {
                let changed = wifi != self.wifi || kind != self.network;
                self.wifi = wifi;
                self.network = kind;
                changed
            }
        }
    }
}

/// GNOME's clock format, when its schema is installed (a missing schema
/// would abort the process, so look first).
pub fn interface_settings() -> Option<gio::Settings> {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    let source = gio::SettingsSchemaSource::default()?;
    let schema = source.lookup(SCHEMA, true)?;
    schema
        .has_key("clock-format")
        .then(|| gio::Settings::new(SCHEMA))
}

pub fn clock_format(settings: Option<&gio::Settings>) -> ClockFormat {
    settings.map_or(ClockFormat::H24, |s| {
        ClockFormat::from_setting(&s.string("clock-format"))
    })
}

/// The time zone named `id` (timedated's `Timezone`), when this system has
/// it; `None` means local time.
pub fn time_zone(id: Option<&str>) -> Option<glib::TimeZone> {
    let id = id?;
    let plain = !id.is_empty()
        && !id.starts_with('/')
        && !id.split('/').any(|p| p.is_empty() || p == "." || p == "..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'+'));
    // GLib quietly gives UTC for a zone it can't find; look first.
    let known = plain && PathBuf::from("/usr/share/zoneinfo").join(id).is_file();
    #[allow(deprecated)] // from_identifier needs GLib 2.68 bindings.
    known.then(|| glib::TimeZone::new(Some(id)))
}

/// The clock's text now, in `tz` (local time when `None`); and how many
/// seconds until the minute turns.
pub fn now(format: ClockFormat, tz: Option<&glib::TimeZone>) -> (String, u32) {
    let t = match tz {
        Some(tz) => glib::DateTime::now(tz),
        None => glib::DateTime::now_local(),
    };
    let Ok(t) = t else {
        return (String::new(), 60);
    };
    let local = LocalTime {
        weekday: u8::try_from(t.day_of_week()).unwrap_or(0),
        day: u8::try_from(t.day_of_month()).unwrap_or(0),
        month: u8::try_from(t.month()).unwrap_or(0),
        hour: u8::try_from(t.hour()).unwrap_or(0),
        minute: u8::try_from(t.minute()).unwrap_or(0),
    };
    let left = 60u32
        .saturating_sub(u32::try_from(t.second()).unwrap_or(0))
        .max(1);
    (clock_text(&local, format), left)
}
