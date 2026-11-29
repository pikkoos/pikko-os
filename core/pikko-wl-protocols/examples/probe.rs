//! Test and diagnostic client for the pikko_* protocols (Linux only).
//!
//!   probe toplevels   one JSON line per window update, until killed
//!
//! Connects to $WAYLAND_DISPLAY (an absolute path works), so on the trusted
//! socket it sees pikko_toplevel_info_manager_v1.

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("Linux only");
}

#[cfg(target_os = "linux")]
fn main() {
    linux::run();
}

#[cfg(target_os = "linux")]
mod linux {
    use pikko_wl_protocols::toplevel_info::client::pikko_toplevel_info_manager_v1::{
        self, PikkoToplevelInfoManagerV1,
    };
    use pikko_wl_protocols::toplevel_info::client::pikko_toplevel_info_v1::{
        self, PikkoToplevelInfoV1,
    };
    use std::collections::HashMap;
    use std::io::Write;
    use wayland_client::globals::GlobalListContents;
    use wayland_client::protocol::wl_registry;
    use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};

    #[derive(Default, Clone)]
    struct Win {
        id: u32,
        app_id: String,
        title: String,
        output: String,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        pid: u32,
        stacking: u32,
        state: u32,
    }

    struct State {
        wins: HashMap<u32, Win>, // keyed by the protocol object's id
    }

    fn esc(s: &str) -> String {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    fn emit(line: &str) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<PikkoToplevelInfoManagerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &PikkoToplevelInfoManagerV1,
            event: pikko_toplevel_info_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let pikko_toplevel_info_manager_v1::Event::Finished = event {
                emit("{\"finished\":true}");
            }
        }

        event_created_child!(State, PikkoToplevelInfoManagerV1, [
            pikko_toplevel_info_manager_v1::EVT_TOPLEVEL_OPCODE => (PikkoToplevelInfoV1, ()),
        ]);
    }

    impl Dispatch<PikkoToplevelInfoV1, ()> for State {
        fn event(
            state: &mut Self,
            obj: &PikkoToplevelInfoV1,
            event: pikko_toplevel_info_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            use pikko_toplevel_info_v1::Event as E;
            use wayland_client::Proxy;
            let key = obj.id().protocol_id();
            let w = state.wins.entry(key).or_default();
            match event {
                E::Id { id } => w.id = id,
                E::AppId { app_id } => w.app_id = app_id,
                E::Title { title } => w.title = title,
                E::Geometry {
                    output,
                    x,
                    y,
                    width,
                    height,
                } => {
                    w.output = output;
                    w.x = x;
                    w.y = y;
                    w.width = width;
                    w.height = height;
                }
                E::Pid { pid } => w.pid = pid,
                E::Stacking { stacking } => w.stacking = stacking,
                E::State { state: s } => w.state = s,
                E::Done => emit(&format!(
                    "{{\"id\":{},\"app_id\":{},\"title\":{},\"output\":{},\"x\":{},\"y\":{},\"width\":{},\"height\":{},\"pid\":{},\"stacking\":{},\"state\":{}}}",
                    w.id,
                    esc(&w.app_id),
                    esc(&w.title),
                    esc(&w.output),
                    w.x,
                    w.y,
                    w.width,
                    w.height,
                    w.pid,
                    w.stacking,
                    w.state
                )),
                E::Closed => {
                    emit(&format!("{{\"id\":{},\"closed\":true}}", w.id));
                    state.wins.remove(&key);
                    obj.destroy();
                }
                _ => {}
            }
        }
    }

    fn toplevels() -> Result<(), String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("cannot connect: {e}"))?;
        let (globals, mut queue) = wayland_client::globals::registry_queue_init::<State>(&conn)
            .map_err(|e| format!("registry: {e}"))?;
        let qh = queue.handle();
        let manager: PikkoToplevelInfoManagerV1 = globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| "this compositor does not offer pikko_toplevel_info_manager_v1 (is the trusted socket in WAYLAND_DISPLAY, and is this pikko-labwc?)".to_string())?;
        manager.subscribe();
        let mut state = State {
            wins: HashMap::new(),
        };
        loop {
            queue
                .blocking_dispatch(&mut state)
                .map_err(|e| format!("dispatch: {e}"))?;
        }
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let result = match args.first().map(String::as_str) {
            Some("toplevels") => toplevels(),
            _ => Err("usage: probe toplevels".to_string()),
        };
        if let Err(e) = result {
            eprintln!("probe: {e}");
            std::process::exit(1);
        }
    }
}
