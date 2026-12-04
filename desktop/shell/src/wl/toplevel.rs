//! App windows through `zwlr_foreign_toplevel_manager_v1` (versions 1–3), a
//! privileged protocol labwc offers only on its real socket. Each handle
//! gets a per-session [`ToplevelId`]; [`ToplevelTracker`] turns the
//! protocol's double-buffered events into `New`/`Changed`/`Closed`.
//! Titles and app ids are passed on exactly as the app set them.

use std::collections::HashMap;

use pikko_shell_core::toplevel::{ToplevelEvent, ToplevelId, ToplevelTracker};
use wayland_client::backend::ObjectId;
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_seat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

use super::{State, WlCommand, WlEvent};

/// The open handles and what the tracker knows of them.
#[derive(Default)]
pub struct Windows {
    manager: Option<ZwlrForeignToplevelManagerV1>,
    tracker: ToplevelTracker,
    handles: HashMap<ToplevelId, ZwlrForeignToplevelHandleV1>,
    ids: HashMap<ObjectId, ToplevelId>,
    /// `output_enter`s for outputs whose name had not arrived yet.
    unnamed: Vec<(ToplevelId, ObjectId)>,
}

impl Windows {
    /// An output got its name: windows that entered it before then get it
    /// now (see `ToplevelTracker::output_named`).
    pub fn output_named(&mut self, output: &ObjectId, name: &str) -> Vec<ToplevelEvent> {
        let mut events = Vec::new();
        let mut i = 0;
        while i < self.unnamed.len() {
            if &self.unnamed[i].1 == output {
                let (id, _) = self.unnamed.remove(i);
                events.extend(self.tracker.output_named(id, name.to_owned()));
            } else {
                i += 1;
            }
        }
        events
    }

    /// An output went away before it was named: forget the waiting entries.
    pub fn output_gone(&mut self, output: &ObjectId) {
        self.unnamed.retain(|(_, o)| o != output);
    }

    /// The manager finished: every handle is destroyed and forgotten, with
    /// `Closed` for each window reported.
    fn finish(&mut self) -> Vec<ToplevelEvent> {
        for (_, handle) in self.handles.drain() {
            handle.destroy();
        }
        self.ids.clear();
        self.unnamed.clear();
        self.manager = None;
        self.tracker.close_all()
    }

    /// Runs a command on its window's handle. Unknown ids (a window that
    /// closed meanwhile) are ignored; Activate needs the seat.
    pub fn command(&self, cmd: WlCommand, seat: Option<&wl_seat::WlSeat>) {
        let id = match &cmd {
            WlCommand::Activate(id)
            | WlCommand::Minimise(id)
            | WlCommand::Unminimise(id)
            | WlCommand::Maximise(id)
            | WlCommand::Unmaximise(id)
            | WlCommand::Close(id) => *id,
            WlCommand::NightLight(_)
            | WlCommand::ClipPin(..)
            | WlCommand::ClipCopy(_)
            | WlCommand::CopyText(_)
            | WlCommand::ApplyLayout(_)
            | WlCommand::IdleTimeout(_)
            | WlCommand::ScreenPower(_) => return,
        };
        let Some(handle) = self.handles.get(&id) else {
            return;
        };
        match cmd {
            WlCommand::Activate(_) => match seat {
                Some(seat) => handle.activate(seat),
                None => eprintln!("pikko-shell: no seat to activate a window with"),
            },
            WlCommand::Minimise(_) => handle.set_minimized(),
            WlCommand::Unminimise(_) => handle.unset_minimized(),
            WlCommand::Maximise(_) => handle.set_maximized(),
            WlCommand::Unmaximise(_) => handle.unset_maximized(),
            WlCommand::Close(_) => handle.close(),
            WlCommand::NightLight(_)
            | WlCommand::ClipPin(..)
            | WlCommand::ClipCopy(_)
            | WlCommand::CopyText(_)
            | WlCommand::ApplyLayout(_)
            | WlCommand::IdleTimeout(_)
            | WlCommand::ScreenPower(_) => {}
        }
    }
}

/// Binds the manager, or logs why there are no windows (the compositor
/// does not offer it: an apps' socket, or not a wlroots compositor).
pub(super) fn bind(state: &mut State, globals: &GlobalList, qh: &QueueHandle<State>) {
    match globals.bind::<ZwlrForeignToplevelManagerV1, _, _>(qh, 1..=3, ()) {
        Ok(manager) => state.toplevels.manager = Some(manager),
        Err(e) => eprintln!(
            "pikko-shell: no zwlr_foreign_toplevel_manager_v1 ({e}); is this the apps' socket? Windows are not tracked."
        ),
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } => {
                let w = &mut state.toplevels;
                let id = w.tracker.add();
                w.ids.insert(toplevel.id(), id);
                w.handles.insert(id, toplevel);
            }
            zwlr_foreign_toplevel_manager_v1::Event::Finished => {
                eprintln!("pikko-shell: the compositor stopped reporting windows");
                for ev in state.toplevels.finish() {
                    state.emit(WlEvent::Toplevel(ev));
                }
            }
            _ => {}
        }
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event;
        let Some(&id) = state.toplevels.ids.get(&handle.id()) else {
            return;
        };
        let out = match event {
            Event::Title { title } => {
                state.toplevels.tracker.title(id, title);
                None
            }
            Event::AppId { app_id } => {
                state.toplevels.tracker.app_id(id, app_id);
                None
            }
            Event::State { state: raw } => {
                state.toplevels.tracker.state(id, &raw);
                None
            }
            Event::OutputEnter { output } => {
                match state.output_name(&output) {
                    Some(name) => state.toplevels.tracker.output_enter(id, name),
                    None => state.toplevels.unnamed.push((id, output.id())),
                }
                None
            }
            Event::OutputLeave { output } => {
                match state.output_name(&output) {
                    Some(name) => state.toplevels.tracker.output_leave(id, &name),
                    None => {
                        let key = (id, output.id());
                        state.toplevels.unnamed.retain(|e| *e != key);
                    }
                }
                None
            }
            Event::Done => state.toplevels.tracker.done(id),
            Event::Closed => {
                let w = &mut state.toplevels;
                w.ids.remove(&handle.id());
                w.handles.remove(&id);
                w.unnamed.retain(|(x, _)| *x != id);
                handle.destroy();
                w.tracker.closed(id)
            }
            _ => None,
        };
        if let Some(ev) = out {
            state.emit(WlEvent::Toplevel(ev));
        }
    }
}
