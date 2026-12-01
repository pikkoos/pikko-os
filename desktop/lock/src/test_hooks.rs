//! Test hooks (`--features test-hooks` only, never packaged):
//! `org.pikkoos.LockTest1` at `/org/pikkoos/LockTest1`, method `State() -> s`
//! with JSON `{ covered, outputs, pam_attempts, dom_input_types,
//! web_process_count }`. Counts and names only, never any text typed.

use std::fs;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use serde_json::json;

use crate::Lock;

const PATH: &str = "/org/pikkoos/LockTest1";
const INTERFACE: &str = "org.pikkoos.LockTest1";

const XML: &str = r#"<node>
  <interface name="org.pikkoos.LockTest1">
    <method name="State"><arg name="json" type="s" direction="out"/></method>
  </interface>
</node>"#;

pub fn register(lock: &Rc<Lock>, conn: &gio::DBusConnection) -> Result<gio::RegistrationId, glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    let iface = node
        .lookup_interface(INTERFACE)
        .expect("the interface is in XML");
    let lock = lock.clone();
    conn.register_object(PATH, &iface)
        .method_call(move |_, _, _, _, method, _, invocation| match method {
            "State" => {
                let state = json!({
                    "covered": lock.covered.get(),
                    "outputs": lock.outputs.borrow().clone(),
                    "pam_attempts": lock.pam_attempts.get(),
                    "dom_input_types": lock.dom_types.borrow().clone(),
                    "web_process_count": web_process_count(),
                });
                invocation.return_value(Some(&(state.to_string(),).to_variant()));
            }
            _ => invocation.return_dbus_error(
                "org.freedesktop.DBus.Error.UnknownMethod",
                &format!("no method {method}"),
            ),
        })
        .build()
}

/// WebKit web processes that descend from this process (the sandbox may put
/// a helper in between).
fn web_process_count() -> u32 {
    use std::collections::HashMap;
    let me = std::process::id();
    let Ok(dir) = fs::read_dir("/proc") else {
        return 0;
    };
    let mut parent: HashMap<u32, u32> = HashMap::new();
    let mut web = Vec::new();
    for entry in dir.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else {
            continue;
        };
        if let Some(ppid) = stat[close + 1..]
            .split_whitespace()
            .nth(1)
            .and_then(|p| p.parse::<u32>().ok())
        {
            parent.insert(pid, ppid);
        }
        if stat[open + 1..close].starts_with("WebKitWebProces") {
            web.push(pid);
        }
    }
    let mut n = 0;
    for pid in web {
        let mut at = pid;
        for _ in 0..16 {
            match parent.get(&at) {
                Some(&p) if p == me => {
                    n += 1;
                    break;
                }
                Some(&p) if p > 1 => at = p,
                _ => break,
            }
        }
    }
    n
}
