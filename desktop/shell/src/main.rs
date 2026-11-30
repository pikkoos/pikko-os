//! pikko-shell: the one host process that owns every Pikko shell surface.
//! Surfaces are created only when opened: at start, a wallpaper and a menu
//! bar on every screen (the dock and the rest arrive in later tasks).

mod assistant;
mod host;
mod native;
mod services;
mod surfaces;
#[cfg(feature = "test-hooks")]
mod test_hooks;
mod wl;

mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

use std::cell::OnceCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;

/// The application id, which is also the shell's D-Bus name.
pub const APP_ID: &str = "org.pikkoos.Shell";

fn main() -> glib::ExitCode {
    // SAFETY: first thing in main, before GTK, WebKit or any other thread.
    unsafe { pikko_web_host::view::scrub_inspector_env() };
    let app = gtk4::Application::builder().application_id(APP_ID).build();
    let host: Rc<OnceCell<Rc<host::Host>>> = Rc::new(OnceCell::new());

    let h = host.clone();
    app.connect_startup(move |app| {
        let shell = match host::Host::new(app, assets::ASSETS) {
            Ok(shell) => shell,
            // pikko-web-host has logged why (an inspector variable is set).
            Err(_) => std::process::exit(1),
        };
        #[cfg(feature = "test-hooks")]
        match app.dbus_connection() {
            Some(conn) => {
                if let Err(e) = test_hooks::register(&shell, &conn) {
                    eprintln!("pikko-shell: test hooks not registered: {e}");
                }
            }
            None => eprintln!("pikko-shell: no D-Bus connection for the test hooks"),
        }
        // Test hooks only: PIKKO_TEST_NO_WALLPAPER=1 leaves the screens bare,
        // PIKKO_TEST_NO_MENUBAR=1 leaves them without a menu bar.
        #[cfg(feature = "test-hooks")]
        let (wallpapers, menubars) = (
            std::env::var("PIKKO_TEST_NO_WALLPAPER").as_deref() != Ok("1"),
            std::env::var("PIKKO_TEST_NO_MENUBAR").as_deref() != Ok("1"),
        );
        #[cfg(not(feature = "test-hooks"))]
        let (wallpapers, menubars) = (true, true);
        shell.start_assistant();
        shell.start_menu_bar_state();
        shell.watch_outputs(wallpapers, menubars);
        shell.start_wayland_worker();
        // The shell runs with no window open until something is opened.
        std::mem::forget(app.hold());
        let _ = h.set(shell);
    });
    app.connect_activate(|_| {});

    app.run_with_args::<&str>(&[])
}
