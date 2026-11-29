//! One-shot read of the compositor's window list over the trusted socket
//! (`pikko_toplevel_info_v1`). `--selftest` uses it; Task 19 builds the live,
//! subscribed list on the same protocol.

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::path::Path;

use pikko_agent::computer::Rect;
use pikko_wl_protocols::toplevel_info::client::pikko_toplevel_info_manager_v1::{self, PikkoToplevelInfoManagerV1};
use pikko_wl_protocols::toplevel_info::client::pikko_toplevel_info_v1::{self, PikkoToplevelInfoV1};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};

use super::windows::CompWindow;

#[derive(Default)]
struct Pending {
    win: Option<CompWindow>,
    done: bool,
}

#[derive(Default)]
struct State {
    wins: HashMap<u32, Pending>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<PikkoToplevelInfoManagerV1, ()> for State {
    fn event(_: &mut Self, _: &PikkoToplevelInfoManagerV1, _: pikko_toplevel_info_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}

    event_created_child!(State, PikkoToplevelInfoManagerV1, [
        pikko_toplevel_info_manager_v1::EVT_TOPLEVEL_OPCODE => (PikkoToplevelInfoV1, ()),
    ]);
}

impl Dispatch<PikkoToplevelInfoV1, ()> for State {
    fn event(state: &mut Self, obj: &PikkoToplevelInfoV1, event: pikko_toplevel_info_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use pikko_toplevel_info_v1::Event as E;
        let key = obj.id().protocol_id();
        let p = state.wins.entry(key).or_default();
        let w = p.win.get_or_insert_with(|| CompWindow {
            id: 0,
            pid: 0,
            app_id: String::new(),
            title: String::new(),
            rect: Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 },
            output: String::new(),
            stacking: 0,
            state: 0,
        });
        match event {
            E::Id { id } => w.id = id,
            E::AppId { app_id } => w.app_id = app_id,
            E::Title { title } => w.title = title,
            E::Geometry { output, x, y, width, height } => {
                w.output = output;
                w.rect = Rect { x: f64::from(x), y: f64::from(y), width: f64::from(width), height: f64::from(height) };
            }
            E::Pid { pid } => w.pid = i32::try_from(pid).unwrap_or(0),
            E::Stacking { stacking } => w.stacking = stacking,
            E::State { state: s } => w.state = s,
            E::Done => p.done = true,
            E::Closed => {
                state.wins.remove(&key);
                obj.destroy();
            }
            _ => {}
        }
    }
}

/// Every mapped window now, topmost first, or why the list couldn't be read.
pub fn snapshot(display: &Path) -> Result<Vec<CompWindow>, String> {
    let stream = UnixStream::connect(display).map_err(|e| format!("can't connect to the trusted display: {e}"))?;
    let conn = Connection::from_socket(stream).map_err(|e| format!("wayland: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| format!("wayland registry: {e}"))?;
    let qh = queue.handle();
    let manager: PikkoToplevelInfoManagerV1 = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| "the compositor doesn't offer pikko_toplevel_info_v1 on this socket".to_string())?;
    manager.subscribe();
    let mut state = State::default();
    // The first round trip delivers the toplevels, the next ones their fields.
    for _ in 0..3 {
        queue.roundtrip(&mut state).map_err(|e| format!("wayland: {e}"))?;
    }
    let mut out: Vec<CompWindow> = state.wins.into_values().filter(|p| p.done).filter_map(|p| p.win).collect();
    out.sort_by_key(|w| w.stacking);
    manager.destroy();
    let _ = conn.flush();
    Ok(out)
}
