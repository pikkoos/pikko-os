//! `org.pikkoos.Shell1` at `/org/pikkoos/Shell1` on the shell's D-Bus name:
//! one method per keyboard shortcut (`pikko-shellctl <verb>` calls them).
//! No method takes free-form input: the step methods take a number of
//! percentage points, bounded by [`Shell1::from_call`]. Served by GIO on
//! the main loop.

use std::rc::{Rc, Weak};

use gtk4::glib::ToVariant;
use gtk4::{gio, glib};
use pikko_bridge::CannedAsk;
use pikko_shell_core::shellctl::{
    CANNED_ASK, HEADS, INTERFACE, PATH, REAPPLY_DISPLAYS, Shell1, XML,
};

use crate::host::Host;
use crate::services::lock;

pub fn register(
    host: &Rc<Host>,
    conn: &gio::DBusConnection,
) -> Result<gio::RegistrationId, glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    let iface = node
        .lookup_interface(INTERFACE)
        .expect("the interface is in XML");
    let host: Weak<Host> = Rc::downgrade(host);
    conn.register_object(PATH, &iface)
        .method_call(move |_, _, _, _, method, params, invocation| {
            let Some(host) = host.upgrade() else {
                invocation.return_dbus_error(
                    "org.freedesktop.DBus.Error.Failed",
                    "the shell is stopping",
                );
                return;
            };
            // The one method that takes a word: only a kind in the fixed
            // list is an ask; anything else is InvalidArgs and changes
            // nothing.
            if method == CANNED_ASK {
                match params
                    .try_child_value(0)
                    .and_then(|v| v.get::<String>())
                    .and_then(|k| CannedAsk::from_wire(&k))
                {
                    None => invocation.return_dbus_error(
                        "org.freedesktop.DBus.Error.InvalidArgs",
                        "not one of the canned asks",
                    ),
                    Some(kind) => match host.canned_ask(kind) {
                        Ok(()) => invocation.return_value(None),
                        Err(why) => {
                            invocation.return_dbus_error("org.freedesktop.DBus.Error.Failed", &why)
                        }
                    },
                }
                return;
            }
            // Settings' two display calls: neither takes anything.
            if method == HEADS {
                invocation.return_value(Some(&(host.heads_json(),).to_variant()));
                return;
            }
            if method == REAPPLY_DISPLAYS {
                host.reapply_displays();
                invocation.return_value(None);
                return;
            }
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
                // Super+Tab: the overview, on the screen in use.
                Some(Shell1::ToggleOverview) => {
                    host.toggle_overview();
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
                // Shift+Print: the screenshot bar, on the main screen.
                Some(Shell1::ScreenshotBar) => {
                    host.toggle_shotbar();
                    invocation.return_value(None);
                }
                // Super+L: the swaylock stopgap (ruling P6).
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
