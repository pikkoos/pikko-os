//! The Bin window (`pikko://shell/bin/`, design 9.2.2): a normal window
//! titled "Bin" (not a layer surface: it is moved, resized and closed like
//! any app window), opened by the desktop's Bin icon, `ShellOpen
//! { BinWindow }` or the command bar's Empty Bin, which opens it with
//! [`ASK_EMPTY`] so the page asks at once. One at a time: opening it again
//! raises it.

use std::path::PathBuf;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use pikko_shell_core::bin::{self, TrashDir};

/// Its title (what the window list and assistive technology call it).
pub const TITLE: &str = "Bin";
/// Its first size.
pub const SIZE: (i32, i32) = (720, 560);
/// The page's query for the command bar's Empty Bin: it asks at once.
pub const ASK_EMPTY: &str = "?ask=empty";

/// The user's trash folders, as the Bin window lists them and the Bin
/// icon counts them: the home trash, and `.Trash-$UID` at the top of each
/// mounted drive GIO lists (each checked by `bin::user_trash_dirs`). The
/// shared `.Trash/$UID` form is in neither.
pub fn trash_dirs() -> Vec<TrashDir> {
    let mounts: Vec<PathBuf> = gio::VolumeMonitor::get()
        .mounts()
        .iter()
        .filter_map(|m| m.root().path())
        .collect();
    bin::user_trash_dirs(&glib::user_data_dir().join("Trash"), &mounts)
}

/// How many items the Bin window would list (off the main loop).
pub async fn item_count() -> u64 {
    let dirs = trash_dirs();
    gio::spawn_blocking(move || bin::list(&dirs).len() as u64)
        .await
        .unwrap_or(0)
}

/// A new Bin window for `app` (not shown yet: shown once its page loads).
pub fn window(app: &gtk4::Application) -> gtk4::Window {
    let w = gtk4::Window::builder()
        .application(app)
        .title(TITLE)
        .default_width(SIZE.0)
        .default_height(SIZE.1)
        .build();
    w.set_size_request(420, 320);
    w
}
