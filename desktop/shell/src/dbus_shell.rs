//! `org.pikkoos.Shell1` at `/org/pikkoos/Shell1` on the shell's D-Bus name:
//! one method per keyboard shortcut (`pikko-shellctl <verb>` calls them).
//! No method takes free-form input: the step methods take a number of
//! percentage points, bounded by [`Shell1::from_call`]. Served by GIO on
//! the main loop.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::{gio, glib};
use pikko_shell_core::shellctl::{INTERFACE, PATH, Shell1, XML};

use crate::host::Host;
use crate::services::lock;

thread_local! {
    static CONN: RefCell<Option<gio::DBusConnection>> = const { RefCell::new(None) };
    static PROMPT_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Sets `SystemPromptOpen` (a native prompt card is open) and emits
/// `PropertiesChanged` when it changed. Main loop only.
pub fn set_system_prompt_open(open: bool) {
    if PROMPT_OPEN.replace(open) == open {
        return;
    }
    let Some(conn) = CONN.with(|c| c.borrow().clone()) else {
        return;
    };
    let changed = glib::VariantDict::new(None);
    changed.insert("SystemPromptOpen", open);
    let invalidated: Vec<String> = Vec::new();
    if let Err(e) = conn.emit_signal(
        None::<&str>,
        PATH,
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        Some(&glib::Variant::tuple_from_iter([
            INTERFACE.to_variant(),
            changed.end(),
            invalidated.to_variant(),
        ])),
    ) {
        eprintln!("pikko-shell: PropertiesChanged not sent: {e}");
    }
}

pub fn register(
    host: &Rc<Host>,
    conn: &gio::DBusConnection,
) -> Result<gio::RegistrationId, glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    let iface = node
        .lookup_interface(INTERFACE)
        .expect("the interface is in XML");
    let host: Weak<Host> = Rc::downgrade(host);
    CONN.with(|c| *c.borrow_mut() = Some(conn.clone()));
    conn.register_object(PATH, &iface)
        .property(|_, _, _, _, name| match name {
            "SystemPromptOpen" => PROMPT_OPEN.get().to_variant(),
            // Only the one property is in the interface.
            _ => false.to_variant(),
        })
        .method_call(move |_, _, _, _, method, params, invocation| {
            let Some(host) = host.upgrade() else {
                invocation.return_dbus_error(
                    "org.freedesktop.DBus.Error.Failed",
                    "the shell is stopping",
                );
                return;
            };
            let step = params.try_child_value(0).and_then(|v| v.get::<i32>());
            match Shell1::from_call(method, step) {
                // A second tap while the dock holds the keyboard gives it back.
                Some(Shell1::FocusAskBar) => {
                    host.toggle_ask_bar();
                    invocation.return_value(None);
                }
                // On the screen the compositor picks (the one in use).
                Some(Shell1::ToggleControlCentre) => {
                    host.toggle_control_centre(None);
                    invocation.return_value(None);
                }
                // Super+N: on the screen the compositor picks.
                Some(Shell1::ToggleNotifications) => {
                    host.toggle_notifications(None);
                    invocation.return_value(None);
                }
                // The volume and brightness keys: changed, and the OSD shows.
                Some(Shell1::VolumeStep(step)) => {
                    host.volume_step(step);
                    invocation.return_value(None);
                }
                Some(Shell1::BrightnessStep(step)) => {
                    host.brightness_step(step);
                    invocation.return_value(None);
                }
                Some(Shell1::MuteToggle) => {
                    host.mute_toggle();
                    invocation.return_value(None);
                }
                // Super+Space: on the screen in use.
                Some(Shell1::ToggleCommandBar) => {
                    host.toggle_command_bar();
                    invocation.return_value(None);
                }
                // Super+M and Super+D: a second press gives the keyboard back.
                Some(Shell1::FocusMenuBar) => {
                    host.focus_menu_bar();
                    invocation.return_value(None);
                }
                Some(Shell1::FocusDock) => {
                    host.focus_dock();
                    invocation.return_value(None);
                }
                // Super+Shift+D: the desktop icons; again gives it back.
                Some(Shell1::FocusDesktop) => {
                    host.focus_desktop();
                    invocation.return_value(None);
                }
                // Super+P: the first-plug card, while it is up.
                Some(Shell1::FocusCard) => {
                    host.focus_card();
                    invocation.return_value(None);
                }
                // Super+E: file://$HOME in the default folder app.
                Some(Shell1::OpenHome) => {
                    host.open_home();
                    invocation.return_value(None);
                }
                // Print: the main screen to Pictures/Screenshots.
                Some(Shell1::Screenshot) => {
                    host.screenshot();
                    invocation.return_value(None);
                }
                // Super+L: the lock manager.
                Some(Shell1::Lock) => {
                    lock::lock_now();
                    invocation.return_value(None);
                }
                Some(Shell1::CloseTopSurface) => {
                    host.close_top_surface();
                    invocation.return_value(None);
                }
                // labwc's root menu's Log out: the shell's own flow (apps
                // asked to close, then the apps still open listed), never
                // labwc's Exit.
                Some(Shell1::LogOut) => match host.log_out_request() {
                    Ok(()) => invocation.return_value(None),
                    Err(why) => {
                        invocation.return_dbus_error("org.freedesktop.DBus.Error.Failed", &why)
                    }
                },
                None => invocation.return_dbus_error(
                    "org.freedesktop.DBus.Error.UnknownMethod",
                    &format!("no method {method}"),
                ),
            }
        })
        .build()
}
