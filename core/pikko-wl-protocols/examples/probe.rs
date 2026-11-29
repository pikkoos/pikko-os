//! Test and diagnostic client for the pikko_* protocols (Linux only).
//!
//!   probe toplevels          one JSON line per window update, until killed
//!   probe activity           {"last":{"time_ms":N,"now_ms":N}} once, then one
//!                            {"hardware_input":{"kind":K,"time_ms":N}} line
//!                            per hardware input event, until killed
//!   probe last               the `last` line only, then exit
//!   probe vptr-move X Y [W H]  a virtual pointer moves once to X,Y (absolute,
//!                            in a W x H extent, default 1440x900), then exits
//!   probe vptr-hold [clean MS]  a virtual pointer presses button 272 (left),
//!                            prints `held` and sleeps; with `clean MS` it
//!                            destroys the pointer after MS ms instead of
//!                            sleeping, prints `destroyed` and exits
//!   probe vkbd-hold KEYCODE [clean MS]  the same with a virtual keyboard
//!                            holding the evdev key KEYCODE (30 is `a`)
//!
//! Connects to $WAYLAND_DISPLAY (an absolute path works), so on the trusted
//! socket it sees the pikko_* globals and the virtual-input managers.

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
    use pikko_wl_protocols::input_activity::client::pikko_input_activity_manager_v1::{
        self, PikkoInputActivityManagerV1,
    };
    use pikko_wl_protocols::input_activity::client::pikko_input_activity_v1::{
        self, PikkoInputActivityV1,
    };
    use std::collections::HashMap;
    use std::io::Write;
    use std::os::fd::AsFd;
    use std::time::Duration;
    use wayland_client::globals::GlobalListContents;
    use wayland_client::protocol::wl_pointer::ButtonState;
    use wayland_client::protocol::wl_seat::{self, WlSeat};
    use wayland_client::protocol::wl_registry;
    use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, event_created_child};
    use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::{
        self, ZwpVirtualKeyboardManagerV1,
    };
    use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::{
        self, ZwpVirtualKeyboardV1,
    };
    use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::{
        self, ZwlrVirtualPointerManagerV1,
    };
    use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::{
        self, ZwlrVirtualPointerV1,
    };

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

    fn join_ms(hi: u32, lo: u32) -> u64 {
        (u64::from(hi) << 32) | u64::from(lo)
    }

    impl Dispatch<PikkoInputActivityManagerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &PikkoInputActivityManagerV1,
            _: pikko_input_activity_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<PikkoInputActivityV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &PikkoInputActivityV1,
            event: pikko_input_activity_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                pikko_input_activity_v1::Event::Last {
                    time_hi,
                    time_lo,
                    now_hi,
                    now_lo,
                } => emit(&format!(
                    "{{\"last\":{{\"time_ms\":{},\"now_ms\":{}}}}}",
                    join_ms(time_hi, time_lo),
                    join_ms(now_hi, now_lo)
                )),
                pikko_input_activity_v1::Event::HardwareInput {
                    kind,
                    time_hi,
                    time_lo,
                } => emit(&format!(
                    "{{\"hardware_input\":{{\"kind\":{},\"time_ms\":{}}}}}",
                    kind,
                    join_ms(time_hi, time_lo)
                )),
                _ => {}
            }
        }
    }

    impl Dispatch<WlSeat, ()> for State {
        fn event(
            _: &mut Self,
            _: &WlSeat,
            _: wl_seat::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &ZwlrVirtualPointerManagerV1,
            _: zwlr_virtual_pointer_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwlrVirtualPointerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &ZwlrVirtualPointerV1,
            _: zwlr_virtual_pointer_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &ZwpVirtualKeyboardManagerV1,
            _: zwp_virtual_keyboard_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwpVirtualKeyboardV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &ZwpVirtualKeyboardV1,
            _: zwp_virtual_keyboard_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    fn connect() -> Result<
        (
            wayland_client::globals::GlobalList,
            EventQueue<State>,
            State,
        ),
        String,
    > {
        let conn = Connection::connect_to_env().map_err(|e| format!("cannot connect: {e}"))?;
        let (globals, queue) = wayland_client::globals::registry_queue_init::<State>(&conn)
            .map_err(|e| format!("registry: {e}"))?;
        Ok((
            globals,
            queue,
            State {
                wins: HashMap::new(),
            },
        ))
    }

    fn activity(stream: bool) -> Result<(), String> {
        let (globals, mut queue, mut state) = connect()?;
        let qh = queue.handle();
        let manager: PikkoInputActivityManagerV1 = globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| "this compositor does not offer pikko_input_activity_manager_v1 (is the trusted socket in WAYLAND_DISPLAY, and is this pikko-labwc?)".to_string())?;
        let act = manager.get_activity(&qh, ());
        act.get_last();
        // The roundtrip returns after the `last` answer was printed.
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        if !stream {
            return Ok(());
        }
        loop {
            queue
                .blocking_dispatch(&mut state)
                .map_err(|e| format!("dispatch: {e}"))?;
        }
    }

    fn now_ms() -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u32)
            .unwrap_or(0)
    }

    fn virtual_pointer(
        globals: &wayland_client::globals::GlobalList,
        qh: &QueueHandle<State>,
    ) -> Result<ZwlrVirtualPointerV1, String> {
        let manager: ZwlrVirtualPointerManagerV1 = globals
            .bind(qh, 1..=2, ())
            .map_err(|_| "this compositor does not offer zwlr_virtual_pointer_manager_v1 (trusted socket only)".to_string())?;
        Ok(manager.create_virtual_pointer(None, qh, ()))
    }

    fn vptr_move(x: u32, y: u32, w: u32, h: u32) -> Result<(), String> {
        let (globals, mut queue, mut state) = connect()?;
        let qh = queue.handle();
        let ptr = virtual_pointer(&globals, &qh)?;
        ptr.motion_absolute(now_ms(), x, y, w, h);
        ptr.frame();
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        ptr.destroy();
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        Ok(())
    }

    /// `clean` is the milliseconds to hold before destroying the object and
    /// exiting normally; None sleeps until killed.
    fn hold_then(clean: Option<u64>) {
        match clean {
            Some(ms) => std::thread::sleep(Duration::from_millis(ms)),
            None => loop {
                std::thread::sleep(Duration::from_secs(3600));
            },
        }
    }

    fn vptr_hold(clean: Option<u64>) -> Result<(), String> {
        let (globals, mut queue, mut state) = connect()?;
        let qh = queue.handle();
        let ptr = virtual_pointer(&globals, &qh)?;
        ptr.button(now_ms(), 272, ButtonState::Pressed);
        ptr.frame();
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        emit("held");
        hold_then(clean);
        ptr.destroy();
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        emit("destroyed");
        Ok(())
    }

    /// The keymap the virtual keyboard sends: the system's us layout.
    const KEYMAP: &str = "xkb_keymap {\n\
        xkb_keycodes { include \"evdev+aliases(qwerty)\" };\n\
        xkb_types { include \"complete\" };\n\
        xkb_compat { include \"complete\" };\n\
        xkb_symbols { include \"pc+us\" };\n\
        };\n\0";

    fn vkbd_hold(keycode: u32, clean: Option<u64>) -> Result<(), String> {
        let (globals, mut queue, mut state) = connect()?;
        let qh = queue.handle();
        let seat: WlSeat = globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| "no wl_seat".to_string())?;
        let manager: ZwpVirtualKeyboardManagerV1 = globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| "this compositor does not offer zwp_virtual_keyboard_manager_v1 (trusted socket only)".to_string())?;
        let kbd = manager.create_virtual_keyboard(&seat, &qh, ());
        let path = std::env::temp_dir().join(format!("probe-keymap-{}", std::process::id()));
        std::fs::write(&path, KEYMAP).map_err(|e| format!("keymap file: {e}"))?;
        let file = std::fs::File::open(&path).map_err(|e| format!("keymap file: {e}"))?;
        let _ = std::fs::remove_file(&path);
        kbd.keymap(1, file.as_fd(), KEYMAP.len() as u32);
        kbd.key(now_ms(), keycode, 1);
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        emit("held");
        hold_then(clean);
        kbd.destroy();
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("roundtrip: {e}"))?;
        emit("destroyed");
        Ok(())
    }

    fn num(arg: Option<&String>, what: &str) -> Result<u32, String> {
        arg.and_then(|a| a.parse().ok())
            .ok_or_else(|| format!("{what} wants a whole number"))
    }

    /// Optional trailing `clean MS`.
    fn clean_arg(rest: &[String]) -> Result<Option<u64>, String> {
        match rest {
            [] => Ok(None),
            [w, ms] if w == "clean" => ms
                .parse()
                .map(Some)
                .map_err(|_| "clean wants milliseconds".to_string()),
            _ => Err("expected `clean MS` or nothing".to_string()),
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
            Some("activity") => activity(true),
            Some("last") => activity(false),
            Some("vptr-move") => (|| {
                let x = num(args.get(1), "X")?;
                let y = num(args.get(2), "Y")?;
                let w = if args.len() > 3 { num(args.get(3), "W")? } else { 1440 };
                let h = if args.len() > 4 { num(args.get(4), "H")? } else { 900 };
                vptr_move(x, y, w, h)
            })(),
            Some("vptr-hold") => clean_arg(&args[1..]).and_then(vptr_hold),
            Some("vkbd-hold") => (|| {
                let code = num(args.get(1), "KEYCODE")?;
                vkbd_hold(code, clean_arg(&args[2.min(args.len())..])?)
            })(),
            _ => Err("usage: probe toplevels | activity | last | vptr-move X Y [W H] | vptr-hold [clean MS] | vkbd-hold KEYCODE [clean MS]".to_string()),
        };
        if let Err(e) = result {
            eprintln!("probe: {e}");
            std::process::exit(1);
        }
    }
}
