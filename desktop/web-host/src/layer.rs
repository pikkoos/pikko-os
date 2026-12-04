//! gtk4-layer-shell windows for shell surfaces. Each window keeps the
//! [`LayerSpec`] it was made from, so later code can work out where the
//! surface sits on screen ([`layer_spec`], [`layer_monitor`]).

use std::cell::Cell;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{cairo, gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use pikko_bridge::Rect;

const SPEC_KEY: &str = "pikko-layer-spec";
const RECTS_KEY: &str = "pikko-input-rects";
/// An on-demand surface is on demand this long after it maps; see
/// [`layer_window`].
pub const ON_DEMAND_AFTER_MAP: Duration = Duration::from_millis(100);

/// Which screen edges a surface is anchored to. None: centred.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edges {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl Edges {
    pub const NONE: Edges = Edges {
        top: false,
        bottom: false,
        left: false,
        right: false,
    };
    pub const ALL: Edges = Edges {
        top: true,
        bottom: true,
        left: true,
        right: true,
    };
}

/// How a layer surface is placed.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerSpec {
    pub layer: Layer,
    pub anchors: Edges,
    /// Space reserved along the anchored edge (0: none, -1: ignore others').
    pub exclusive: i32,
    pub keyboard: KeyboardMode,
    /// `None`: the compositor picks (the focused output).
    pub monitor: Option<gdk::Monitor>,
    /// The layer-shell namespace (`pikko-dock`, …).
    pub namespace: &'static str,
}

thread_local! {
    static CSS_ADDED: Cell<bool> = const { Cell::new(false) };
}

/// Layer windows draw nothing themselves: the web view's page is the surface.
fn ensure_css() {
    if CSS_ADDED.get() {
        return;
    }
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let css = gtk4::CssProvider::new();
    css.load_from_string("window.pikko-layer { background: transparent; }");
    gtk4::style_context_add_provider_for_display(
        &display,
        &css,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    CSS_ADDED.set(true);
}

/// A transparent, undecorated window on `spec`'s layer, anchors, exclusive
/// zone, keyboard mode, monitor and namespace. Not shown yet.
///
/// labwc gives an on-demand surface the keyboard as it maps, taking it from
/// the window being typed in (a dock or menu bar that comes up after an
/// app, after a shell restart or on a new screen; the first-plug card).
/// So an on-demand surface maps with no keyboard and is on demand
/// [`ON_DEMAND_AFTER_MAP`] later (from then a click gives it the keyboard),
/// unless the caller gave it the keyboard meanwhile (Task 31).
pub fn layer_window(app: &gtk4::Application, spec: &LayerSpec) -> gtk4::Window {
    ensure_css();
    let win = gtk4::Window::builder()
        .application(app)
        .decorated(false)
        .css_classes(["pikko-layer"])
        .build();
    win.init_layer_shell();
    win.set_layer(spec.layer);
    win.set_anchor(Edge::Top, spec.anchors.top);
    win.set_anchor(Edge::Bottom, spec.anchors.bottom);
    win.set_anchor(Edge::Left, spec.anchors.left);
    win.set_anchor(Edge::Right, spec.anchors.right);
    win.set_exclusive_zone(spec.exclusive);
    if spec.keyboard == KeyboardMode::OnDemand {
        win.set_keyboard_mode(KeyboardMode::None);
        win.connect_map(|w| {
            let w = w.downgrade();
            glib::timeout_add_local_once(ON_DEMAND_AFTER_MAP, move || {
                if let Some(w) = w.upgrade()
                    && w.keyboard_mode() == KeyboardMode::None
                {
                    w.set_keyboard_mode(KeyboardMode::OnDemand);
                }
            });
        });
    } else {
        win.set_keyboard_mode(spec.keyboard);
    }
    win.set_monitor(spec.monitor.as_ref());
    win.set_namespace(Some(spec.namespace));
    // SAFETY: the key is private to this module and always holds a LayerSpec.
    unsafe { win.set_data(SPEC_KEY, spec.clone()) };
    win.connect_realize(apply_input_rects);
    win.connect_map(apply_input_rects);
    win
}

/// The spec `win` was made from (`None` if `layer_window` didn't make it).
pub fn layer_spec(win: &gtk4::Window) -> Option<LayerSpec> {
    // SAFETY: SPEC_KEY is only ever set to a LayerSpec, in layer_window.
    unsafe { win.data::<LayerSpec>(SPEC_KEY).map(|p| p.as_ref().clone()) }
}

/// The monitor `win` is on: the spec's, or else the one the compositor put
/// it on (once mapped).
pub fn layer_monitor(win: &gtk4::Window) -> Option<gdk::Monitor> {
    if let Some(m) = layer_spec(win).and_then(|s| s.monitor) {
        return Some(m);
    }
    let surface = win.surface()?;
    surface.display().monitor_at_surface(&surface)
}

/// Clicks land on `rects` (window-local logical pixels) and pass through
/// everywhere else. Kept with the window and re-applied when it is mapped
/// again. An empty list lets every click through.
pub fn set_input_rects(win: &gtk4::Window, rects: &[Rect]) {
    // SAFETY: RECTS_KEY is private to this module and always holds Vec<Rect>.
    unsafe { win.set_data(RECTS_KEY, rects.to_vec()) };
    apply_input_rects(win);
}

/// The input rects last set on `win` (empty if none were).
pub fn input_rects(win: &gtk4::Window) -> Vec<Rect> {
    // SAFETY: RECTS_KEY is only ever set to a Vec<Rect>, in set_input_rects.
    unsafe {
        win.data::<Vec<Rect>>(RECTS_KEY)
            .map(|p| p.as_ref().clone())
            .unwrap_or_default()
    }
}

fn apply_input_rects(win: &gtk4::Window) {
    // SAFETY: as in input_rects.
    let Some(rects) = (unsafe { win.data::<Vec<Rect>>(RECTS_KEY).map(|p| p.as_ref().clone()) })
    else {
        return;
    };
    let Some(surface) = win.surface() else {
        return;
    };
    let clamp = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    let ints: Vec<cairo::RectangleInt> = rects
        .iter()
        .map(|r| cairo::RectangleInt::new(r.x, r.y, clamp(r.width), clamp(r.height)))
        .collect();
    surface.set_input_region(Some(&cairo::Region::create_rectangles(&ints)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_constants() {
        assert_eq!(Edges::default(), Edges::NONE);
        let all = Edges {
            top: true,
            bottom: true,
            left: true,
            right: true,
        };
        assert_eq!(Edges::ALL, all);
    }
}
