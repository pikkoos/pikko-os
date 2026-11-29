#![cfg(target_os = "linux")]
//! Client bindings for Pikko's Wayland protocols.
//!
//! Linux only (R24): on other systems this crate is empty.

/// `pikko_toplevel_info_v1`: the window list (ids, client-area geometry, pid,
/// stacking, state). Served by pikko-labwc on the trusted socket only.
pub mod toplevel_info {
    /// Client side of the protocol.
    pub mod client {
        use wayland_client;
        #[allow(unused_imports)]
        use wayland_client::protocol::*;

        pub mod __interfaces {
            use wayland_client::backend as wayland_backend;
            wayland_scanner::generate_interfaces!(
                "../../os/pikko-labwc/protocols/pikko-toplevel-info-v1.xml"
            );
        }
        use self::__interfaces::*;

        wayland_scanner::generate_client_code!(
            "../../os/pikko-labwc/protocols/pikko-toplevel-info-v1.xml"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::toplevel_info::client::pikko_toplevel_info_v1::Event;

    /// An exhaustive match: adding or removing an event breaks the build here.
    fn name(e: &Event) -> &'static str {
        match e {
            Event::Id { .. } => "id",
            Event::AppId { .. } => "app_id",
            Event::Title { .. } => "title",
            Event::Geometry { .. } => "geometry",
            Event::Pid { .. } => "pid",
            Event::Stacking { .. } => "stacking",
            Event::State { .. } => "state",
            Event::Done => "done",
            Event::Closed => "closed",
        }
    }

    #[test]
    fn generated_client_has_every_event() {
        let all = [
            Event::Id { id: 1 },
            Event::AppId {
                app_id: String::new(),
            },
            Event::Title {
                title: String::new(),
            },
            Event::Geometry {
                output: String::new(),
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            Event::Pid { pid: 0 },
            Event::Stacking { stacking: 0 },
            Event::State { state: 0 },
            Event::Done,
            Event::Closed,
        ];
        let names: Vec<&str> = all.iter().map(name).collect();
        assert_eq!(
            names,
            [
                "id", "app_id", "title", "geometry", "pid", "stacking", "state", "done", "closed"
            ]
        );
    }
}
