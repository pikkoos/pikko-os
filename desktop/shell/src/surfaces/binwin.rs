//! The Bin window (`pikko://shell/bin/`, design 9.2.2): a normal window
//! titled "Bin" (not a layer surface: it is moved, resized and closed like
//! any app window), opened by the desktop's Bin icon, `ShellOpen
//! { BinWindow }` or the command bar's Empty Bin, which opens it with
//! [`ASK_EMPTY`] so the page asks at once. One at a time: opening it again
//! raises it.

use gtk4::prelude::*;

/// Its title (what the window list and assistive technology call it).
pub const TITLE: &str = "Bin";
/// Its first size.
pub const SIZE: (i32, i32) = (720, 560);
/// The page's query for the command bar's Empty Bin: it asks at once.
pub const ASK_EMPTY: &str = "?ask=empty";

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
