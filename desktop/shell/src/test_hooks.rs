//! Test hooks (`--features test-hooks` only, never packaged):
//! `org.pikkoos.ShellTest1` at `/org/pikkoos/ShellTest1` on the shell's
//! D-Bus name. Rig tests read the shell's state and drive bridge calls
//! without clicking. Served by GIO on the main loop, next to GTK.

use std::collections::HashMap;
use std::fs;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use gtk4_layer_shell::{KeyboardMode, Layer};
use pikko_bridge::Surface;
use pikko_shell_core::test_state::ShellTestState;

use crate::host::layer::{Edges, LayerSpec};
use crate::host::{Host, view};
use crate::native::wallpaper::Wallpapers;
use crate::wl::WlCommand;
use pikko_web_host::stats;

pub const PATH: &str = "/org/pikkoos/ShellTest1";
pub const INTERFACE: &str = "org.pikkoos.ShellTest1";

const XML: &str = r#"<node>
  <interface name="org.pikkoos.ShellTest1">
    <method name="State"><arg name="json" type="s" direction="out"/></method>
    <method name="OpenTestPage"/>
    <method name="GlassSlice">
      <arg name="key" type="s" direction="in"/>
      <arg name="png" type="ay" direction="out"/>
    </method>
    <method name="Window">
      <arg name="action" type="s" direction="in"/>
      <arg name="id" type="u" direction="in"/>
    </method>
    <method name="DomInputTypes">
      <arg name="surface" type="s" direction="in"/>
      <arg name="types" type="as" direction="out"/>
    </method>
    <method name="NativeSlotState">
      <arg name="surface" type="s" direction="in"/>
      <arg name="json" type="s" direction="out"/>
    </method>
    <method name="CallAs">
      <arg name="surface" type="s" direction="in"/>
      <arg name="envelope" type="s" direction="in"/>
      <arg name="reply" type="s" direction="out"/>
    </method>
  </interface>
</node>"#;

pub fn register(
    host: &Rc<Host>,
    conn: &gio::DBusConnection,
) -> Result<gio::RegistrationId, glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    let iface = node
        .lookup_interface(INTERFACE)
        .expect("the interface is in XML");
    let host = host.clone();
    conn.register_object(PATH, &iface)
        .method_call(move |_, _, _, _, method, params, invocation| match method {
            "State" => {
                let json = serde_json::to_string(&state(&host)).unwrap_or_default();
                invocation.return_value(Some(&(json,).to_variant()));
            }
            "OpenTestPage" => {
                open_test_page(&host);
                invocation.return_value(None);
            }
            "GlassSlice" => glass_slice(&params, invocation),
            "CallAs" => call_as(&host, &params, invocation),
            "DomInputTypes" => dom_input_types(&host, &params, invocation),
            "NativeSlotState" => native_slot_state(&host, &params, invocation),
            "Window" => window(&host, &params, invocation),
            _ => invocation.return_dbus_error(
                "org.freedesktop.DBus.Error.UnknownMethod",
                &format!("no method {method}"),
            ),
        })
        .build()
}

fn state(host: &Host) -> ShellTestState {
    let s = stats::snapshot();
    ShellTestState {
        surfaces: host.surfaces(),
        indicator: host.indicator_label().to_owned(),
        ask_placeholder: host.ask_placeholder(),
        web_process_pids: web_process_pids(),
        refused_loads: s.refused_loads,
        bridge_errors: s.bridge_errors,
        banners: 0,
        held: 0,
        toplevels: host.toplevels(),
    }
}

/// `Window(action, id)`: a window command through the Wayland worker, as
/// the dock will send it. Actions are the `WlCommand` names (`Activate`,
/// `Minimise`, `Unminimise`, `Maximise`, `Unmaximise`, `Close`).
fn window(host: &Host, params: &glib::Variant, invocation: gio::DBusMethodInvocation) {
    let Some((action, id)) = params.get::<(String, u32)>() else {
        invocation.return_dbus_error(
            "org.freedesktop.DBus.Error.InvalidArgs",
            "Window takes (action, id)",
        );
        return;
    };
    let cmd = match action.as_str() {
        "Activate" => WlCommand::Activate(id),
        "Minimise" => WlCommand::Minimise(id),
        "Unminimise" => WlCommand::Unminimise(id),
        "Maximise" => WlCommand::Maximise(id),
        "Unmaximise" => WlCommand::Unmaximise(id),
        "Close" => WlCommand::Close(id),
        _ => {
            invocation.return_dbus_error(
                "org.pikkoos.ShellTest1.Error.UnknownAction",
                &format!("no window action {action:?}"),
            );
            return;
        }
    };
    host.window_command(cmd);
    invocation.return_value(None);
}

/// The test page, centred on the focused output. With
/// `PIKKO_TESTPAGE_PROBE=<word>` the page gets `?probe=<word>` and runs
/// that probe (`noload`: tries to load things from outside pikko://).
fn open_test_page(host: &Rc<Host>) {
    let query = match std::env::var("PIKKO_TESTPAGE_PROBE") {
        Ok(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase()) => {
            format!("?probe={p}")
        }
        _ => String::new(),
    };
    let spec = LayerSpec {
        layer: Layer::Top,
        anchors: Edges::NONE,
        exclusive: 0,
        keyboard: KeyboardMode::OnDemand,
        monitor: None,
        namespace: "pikko-testpage",
    };
    host.open_web(Surface::TestPage, &spec, (480, 320), &query);
}

/// The glass slice `pikko://shell/<key>` would serve (`glass/<output>/menubar.png`),
/// as PNG bytes; a D-Bus error where the scheme would answer 404.
fn glass_slice(params: &glib::Variant, invocation: gio::DBusMethodInvocation) {
    let key = params.get::<(String,)>().map(|(k,)| k).unwrap_or_default();
    match Wallpapers::serve(&key) {
        Some((png, _)) => invocation.return_value(Some(&(png.to_vec(),).to_variant())),
        None => invocation.return_dbus_error(
            "org.pikkoos.ShellTest1.Error.NotFound",
            &format!("no glass slice {key:?}"),
        ),
    }
}

/// Runs an envelope through the same decode + permission + handler path as
/// that surface's web view and returns the Reply as JSON. The surface name
/// is the bridge's (`test_page`, `dock`…); an unknown one is a D-Bus error.
fn call_as(host: &Rc<Host>, params: &glib::Variant, invocation: gio::DBusMethodInvocation) {
    let Some((surface, envelope)) = params.get::<(String, String)>() else {
        invocation.return_dbus_error(
            "org.freedesktop.DBus.Error.InvalidArgs",
            "CallAs takes (surface, envelope)",
        );
        return;
    };
    let Ok(surface) = serde_json::from_value::<Surface>(serde_json::Value::String(surface.clone()))
    else {
        invocation.return_dbus_error(
            "org.pikkoos.ShellTest1.Error.UnknownSurface",
            &format!("no surface named {surface:?}"),
        );
        return;
    };
    let handler = host.handler_for(surface);
    glib::MainContext::default().spawn_local(async move {
        let reply = view::dispatch(surface, &envelope, &handler).await;
        let json = serde_json::to_string(&reply).unwrap_or_default();
        invocation.return_value(Some(&(json,).to_variant()));
    });
}

/// The bridge surface named in a one-string call, or a D-Bus error.
fn surface_arg(params: &glib::Variant, invocation: &gio::DBusMethodInvocation) -> Option<Surface> {
    let name = params.get::<(String,)>().map(|(n,)| n).unwrap_or_default();
    let parsed = serde_json::from_value::<Surface>(serde_json::Value::String(name.clone()));
    if parsed.is_err() {
        invocation.clone().return_dbus_error(
            "org.pikkoos.ShellTest1.Error.UnknownSurface",
            &format!("no surface named {name:?}"),
        );
    }
    parsed.ok()
}

/// `DomInputTypes(surface) -> as`: the `type` of every `<input>` in that
/// surface's page. The lock, greeter and first-run pages must never have a
/// `password` one (Global Constraints: secrets never enter web code).
fn dom_input_types(host: &Rc<Host>, params: &glib::Variant, invocation: gio::DBusMethodInvocation) {
    use webkit6::prelude::*;
    let Some(surface) = surface_arg(params, &invocation) else {
        return;
    };
    let Some(view) = host.view_of(surface) else {
        invocation.return_dbus_error(
            "org.pikkoos.ShellTest1.Error.NotOpen",
            "that surface is not open",
        );
        return;
    };
    view.call_async_javascript_function(
        "return JSON.stringify([...document.querySelectorAll('input')].map(i => i.type));",
        None,
        None,
        None,
        gio::Cancellable::NONE,
        move |result| match result {
            Ok(value) => {
                let types: Vec<String> =
                    serde_json::from_str(value.to_str().as_str()).unwrap_or_default();
                invocation.return_value(Some(&(types,).to_variant()));
            }
            Err(e) => {
                invocation.return_dbus_error("org.pikkoos.ShellTest1.Error.Script", &e.to_string())
            }
        },
    );
}

/// `NativeSlotState(surface) -> s`: JSON `{slots: [{slot, x, y, width,
/// height, label}], submits, last_submit_len, entry_len}`. Positions are in
/// the surface's window pixels. Lengths only, never the text.
fn native_slot_state(
    host: &Rc<Host>,
    params: &glib::Variant,
    invocation: gio::DBusMethodInvocation,
) {
    use crate::host::native::label;
    use pikko_bridge::NativeSlot;
    let Some(surface) = surface_arg(params, &invocation) else {
        return;
    };
    let Some(native) = host.native_of(surface) else {
        invocation.return_dbus_error(
            "org.pikkoos.ShellTest1.Error.NotOpen",
            "that surface has no native fields",
        );
        return;
    };
    let mut slots = Vec::new();
    let mut entry_len = 0;
    for slot in [NativeSlot::Password, NativeSlot::Key] {
        let (Some(field), Some(r)) = (native.field(slot), native.slots().rect_of(slot)) else {
            continue;
        };
        entry_len += field.entry().text().chars().count();
        slots.push(serde_json::json!({
            "slot": serde_json::to_value(slot).unwrap_or_default(),
            "x": r.x, "y": r.y, "width": r.width, "height": r.height,
            "label": label(slot),
        }));
    }
    let json = serde_json::json!({
        "slots": slots,
        "submits": native.counts.submits.get(),
        "last_submit_len": native.counts.last_submit_len.get(),
        "entry_len": entry_len,
    })
    .to_string();
    invocation.return_value(Some(&(json,).to_variant()));
}

/// PIDs of the WebKitWebProcess processes descended from this one (its
/// comm is cut to 15 characters: "WebKitWebProces").
fn web_process_pids() -> Vec<u32> {
    let me = std::process::id();
    let mut parent: HashMap<u32, u32> = HashMap::new();
    let mut web = Vec::new();
    let Ok(dir) = fs::read_dir("/proc") else {
        return web;
    };
    for entry in dir.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        // "pid (comm) state ppid …"; comm may hold spaces and parentheses.
        let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else {
            continue;
        };
        let comm = &stat[open + 1..close];
        let Some(ppid) = stat[close + 1..]
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        parent.insert(pid, ppid);
        if comm.starts_with("WebKitWebProces") {
            web.push(pid);
        }
    }
    web.retain(|&pid| {
        let mut p = pid;
        for _ in 0..64 {
            match parent.get(&p) {
                Some(&pp) if pp == me => return true,
                Some(&pp) if pp > 1 => p = pp,
                _ => return false,
            }
        }
        false
    });
    web.sort_unstable();
    web
}
