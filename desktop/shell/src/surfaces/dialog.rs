//! The dialog surface (`pikko://shell/dialog/`): small cards the shell
//! shows by itself, centred on one screen over everything (the overlay
//! layer). Today: the first-plug card (design 9.2.12) on a monitor plugged
//! in for the first time, "Extend, mirror or use only the monitor?".
//!
//! It never takes the keyboard from the user: the compositor gives it the
//! keyboard only when it is clicked (or offers it, on demand), and Esc
//! always closes it, seen by the host before the page. Closed without an
//! answer, the default it showed (extended to the right) stays.

use gtk4::gdk;
use gtk4_layer_shell::{KeyboardMode, Layer};
use pikko_web_host::layer::{Edges, LayerSpec};

/// The layer-shell namespace of the dialog.
pub const NAMESPACE: &str = "pikko-dialog";

/// The surface's size: the card and its shadow.
pub const SIZE: (i32, i32) = (560, 320);

/// Where the card sits: centred on `monitor`.
pub fn spec(monitor: &gdk::Monitor) -> LayerSpec {
    LayerSpec {
        layer: Layer::Overlay,
        anchors: Edges::NONE,
        exclusive: 0,
        keyboard: KeyboardMode::OnDemand,
        monitor: Some(monitor.clone()),
        namespace: NAMESPACE,
    }
}
