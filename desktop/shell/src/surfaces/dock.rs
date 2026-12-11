//! The dock: one web surface on the main screen (top layer, anchored to
//! the bottom, keyboard on demand), reserving
//! [`DOCK_HEIGHT`](pikko_shell_core::dock::DOCK_HEIGHT). The surface grows
//! upwards while a card, the chips or a notice is shown (the page asks), and
//! takes clicks only where it draws. The page is `pikko://shell/dock/` with
//! `?output=<connector>` for its glass slice.
//!
//! What it shows comes from [`DockState`]: pinned apps
//! (`org.pikkoos.shell pinned-apps`, installed ones only) and running apps,
//! named by their `.desktop` entries. App ids and titles reach the page only
//! made plain, for hover, and never reach agentd.

use gtk4::prelude::*;
use gtk4::{gdk, gio};
use gtk4_layer_shell::{KeyboardMode, Layer};
use pikko_bridge::Event;
use pikko_shell_core::appmatch::AppEntry;
use pikko_shell_core::dock::{DEFAULT_PINNED, DOCK_HEIGHT, dock_apps};
use pikko_shell_core::toplevel::Toplevel;
use pikko_web_host::layer::{Edges, LayerSpec};

use crate::services::apps;

/// The layer-shell namespace of the dock.
pub const NAMESPACE: &str = "pikko-dock";

const SCHEMA: &str = "org.pikkoos.shell";
const PINNED_KEY: &str = "pinned-apps";

/// Where the dock sits on `monitor`: along the bottom, reserving its height.
pub fn spec(monitor: &gdk::Monitor) -> LayerSpec {
    LayerSpec {
        layer: Layer::Top,
        anchors: Edges {
            top: false,
            bottom: true,
            left: true,
            right: true,
        },
        exclusive: DOCK_HEIGHT as i32,
        keyboard: KeyboardMode::OnDemand,
        monitor: Some(monitor.clone()),
        namespace: NAMESPACE,
    }
}

/// Pikko's settings, when the schema (with `pinned-apps`) is installed.
pub fn settings() -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    let schema = source.lookup(SCHEMA, true)?;
    schema
        .has_key(PINNED_KEY)
        .then(|| gio::Settings::new(SCHEMA))
}

/// What the dock shows.
#[derive(Default)]
pub struct DockState {
    pinned: Option<Vec<String>>,
    /// Installed apps and the launchable ids, read when first needed.
    apps: Option<(Vec<AppEntry>, Vec<String>)>,
    last: Option<Event>,
}

impl DockState {
    /// The pinned list from `settings` (the default list without them).
    pub fn set_pinned(&mut self, settings: Option<&gio::Settings>) {
        self.pinned = Some(match settings {
            Some(s) => s.strv(PINNED_KEY).iter().map(|g| g.to_string()).collect(),
            None => DEFAULT_PINNED.iter().map(|s| (*s).to_owned()).collect(),
        });
    }

    /// The pinned apps' desktop ids (the default list until read).
    pub fn pinned(&self) -> Vec<String> {
        self.pinned
            .clone()
            .unwrap_or_else(|| DEFAULT_PINNED.iter().map(|s| (*s).to_owned()).collect())
    }

    /// Every installed app, if already read (never read here), for naming
    /// windows.
    pub fn cached_installed(&self) -> Option<&[AppEntry]> {
        self.apps.as_ref().map(|(all, _)| all.as_slice())
    }

    /// The installed apps and the launchable ids, read elsewhere (off the
    /// main loop); kept unless the dock read them first.
    pub fn prime(&mut self, apps: (Vec<AppEntry>, Vec<String>)) {
        if self.apps.is_none() {
            self.apps = Some(apps);
        }
    }

    /// Installed apps changed: read them again when next needed.
    pub fn forget_apps(&mut self) {
        self.apps = None;
    }

    /// The `dock` event for `windows`.
    pub fn event(&mut self, windows: &[Toplevel]) -> Event {
        let pinned = self
            .pinned
            .get_or_insert_with(|| DEFAULT_PINNED.iter().map(|s| (*s).to_owned()).collect());
        let (all, launchable) = self
            .apps
            .get_or_insert_with(|| (apps::installed(), apps::launchable()));
        let (pinned, running) = dock_apps(pinned, all, launchable, windows);
        Event::Dock { pinned, running }
    }

    /// The event if it differs from the one last sent (and remembers it).
    pub fn changed(&mut self, windows: &[Toplevel]) -> Option<Event> {
        let ev = self.event(windows);
        if self.last.as_ref() == Some(&ev) {
            return None;
        }
        self.last = Some(ev.clone());
        Some(ev)
    }
}

/// Why an app couldn't be pinned.
pub const NOT_PINNED: &str = "Pikko couldn't pin that app. Try again.";

/// Adds `desktop_id` to the end of the pinned apps in `settings` (the
/// dock follows the setting). Already pinned: nothing changes.
pub fn pin(settings: Option<&gio::Settings>, desktop_id: &str) -> Result<(), &'static str> {
    let s = settings.ok_or(NOT_PINNED)?;
    let mut ids: Vec<String> = s.strv(PINNED_KEY).iter().map(|g| g.to_string()).collect();
    if ids.iter().any(|i| i == desktop_id) {
        return Ok(());
    }
    ids.push(desktop_id.to_owned());
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    s.set_strv(PINNED_KEY, refs.as_slice())
        .map_err(|_| NOT_PINNED)
}

/// Why an app couldn't be unpinned.
pub const NOT_UNPINNED: &str = "Pikko couldn't unpin that app. Try again.";

/// Takes `desktop_id` off the pinned apps in `settings` (the dock follows
/// the setting). Not pinned: nothing changes.
pub fn unpin(settings: Option<&gio::Settings>, desktop_id: &str) -> Result<(), &'static str> {
    let s = settings.ok_or(NOT_UNPINNED)?;
    let ids: Vec<String> = s.strv(PINNED_KEY).iter().map(|g| g.to_string()).collect();
    if !ids.iter().any(|i| i == desktop_id) {
        return Ok(());
    }
    let refs: Vec<&str> = ids
        .iter()
        .filter(|i| *i != desktop_id)
        .map(String::as_str)
        .collect();
    s.set_strv(PINNED_KEY, refs.as_slice())
        .map_err(|_| NOT_UNPINNED)
}
