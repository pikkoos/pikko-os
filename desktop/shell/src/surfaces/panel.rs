//! Panels: web surfaces that open on demand over everything (the overlay
//! layer), on the screen where they were opened, and close on Esc, on a
//! click outside the panel (the page's click catcher) or on the key or
//! button that opened them. Today: the control centre (`pikko://shell/control/`).
//!
//! A closed panel is hidden, not destroyed: opened again within
//! [`FREE_AFTER`] it comes back at once, with its page as it was. After
//! that its web view is freed (`State().surfaces` reports `has_view:
//! false`) and the next open loads the page again.
//!
//! The surface covers its screen's free area (between the menu bar and
//! the dock, which reserve theirs) and holds the keyboard exclusively while
//! open, so Esc and the arrows always reach it.

use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{KeyboardMode, Layer};
use pikko_bridge::Surface;
use pikko_web_host::layer::{Edges, LayerSpec};

/// The layer-shell namespace of the control centre.
pub const NAMESPACE: &str = "pikko-control-centre";

/// How long a closed panel keeps its web view.
pub const FREE_AFTER: Duration = Duration::from_secs(60);

/// Whether `surface` is a panel (hidden on close, freed later).
pub fn is_panel(surface: Surface) -> bool {
    surface == Surface::ControlCentre
}

/// Where the control centre sits: over the free area of `monitor` (the
/// compositor's choice, the screen in use, when `None`).
pub fn spec(monitor: Option<&gdk::Monitor>) -> LayerSpec {
    LayerSpec {
        layer: Layer::Overlay,
        anchors: Edges {
            top: true,
            bottom: true,
            left: true,
            right: true,
        },
        exclusive: 0,
        keyboard: KeyboardMode::Exclusive,
        monitor: monitor.cloned(),
        namespace: NAMESPACE,
    }
}

const SCHEMA: &str = "org.pikkoos.shell";

/// Pikko's settings, when the installed schema has the control centre's
/// keys (an older one would abort the process on an unknown key).
pub fn settings() -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    let schema = source.lookup(SCHEMA, true)?;
    ["focus", "night-light", "night-light-temperature"]
        .iter()
        .all(|k| schema.has_key(k))
        .then(|| gio::Settings::new(SCHEMA))
}

/// The panel's place on a screen.
pub fn size(monitor: Option<&gdk::Monitor>) -> (i32, i32) {
    monitor
        .map(|m| {
            let g = m.geometry();
            (g.width().max(1), g.height().max(1))
        })
        .unwrap_or((1440, 900))
}

/// What the host keeps for the panel between opens.
#[derive(Default)]
pub struct PanelHost {
    /// The timer that frees the hidden panel's view.
    pub free_timer: Option<glib::SourceId>,
}

impl PanelHost {
    /// Stops a pending free (the panel opens again).
    pub fn cancel_free(&mut self) {
        if let Some(t) = self.free_timer.take() {
            t.remove();
        }
    }
}
