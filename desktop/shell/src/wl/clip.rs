//! The clipboard watcher (design 9.2.8): the selection through
//! `ext_data_control_manager_v1`, or `zwlr_data_control_manager_v1` where
//! the compositor has only that. Both are privileged: labwc offers them on
//! its real socket only, never to apps.
//!
//! Each new selection goes to [`History::offer`] with the types offered and
//! a reader. The history reads nothing a password manager marks secret
//! (`x-kde-passwordManagerHint`) and only the one type it keeps; the reader
//! waits at most [`READ_TIMEOUT`] and reads at most one byte over the
//! limit. The history lives here, on the worker's thread; the main loop gets
//! a copy of the list (`WlEvent::Clip`, the contents shared, not copied)
//! after each change and sends back `ClipPin`, `ClipCopy` and `CopyText`.
//!
//! Putting something on the clipboard (`ClipCopy`, `CopyText`) makes the
//! worker the selection's source: it hands the bytes to whoever pastes, on
//! a thread of their own, until another selection replaces it. Its own
//! selection is never read back.
//!
//! Nothing here logs, sends or stores clipboard contents (pinned text is
//! saved by the history, to a file only the user can read).

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pikko_shell_core::clip::{self, ClipId, Content, History};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::{ObjectId, WaylandError};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self, ExtDataControlDeviceV1},
    ext_data_control_manager_v1::{self, ExtDataControlManagerV1},
    ext_data_control_offer_v1::{self, ExtDataControlOfferV1},
    ext_data_control_source_v1::{self, ExtDataControlSourceV1},
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self, ZwlrDataControlDeviceV1},
    zwlr_data_control_manager_v1::{self, ZwlrDataControlManagerV1},
    zwlr_data_control_offer_v1::{self, ZwlrDataControlOfferV1},
    zwlr_data_control_source_v1::{self, ZwlrDataControlSourceV1},
};

use super::{State, WlEvent};

/// How long one selection may take to be read before it is skipped.
const READ_TIMEOUT: Duration = Duration::from_millis(500);
/// The most types one offer may list (more are ignored).
const MAX_MIMES: usize = 64;

/// One of the two protocols' objects, so the rest is written once.
enum Manager {
    Ext(ExtDataControlManagerV1),
    Wlr(ZwlrDataControlManagerV1),
}

enum Device {
    Ext(ExtDataControlDeviceV1),
    Wlr(ZwlrDataControlDeviceV1),
}

enum Offer {
    Ext(ExtDataControlOfferV1),
    Wlr(ZwlrDataControlOfferV1),
}

enum Source {
    Ext(ExtDataControlSourceV1),
    Wlr(ZwlrDataControlSourceV1),
}

impl Manager {
    fn source(&self, qh: &QueueHandle<State>) -> Source {
        match self {
            Manager::Ext(m) => Source::Ext(m.create_data_source(qh, ())),
            Manager::Wlr(m) => Source::Wlr(m.create_data_source(qh, ())),
        }
    }

    fn device(&self, seat: &WlSeat, qh: &QueueHandle<State>) -> Device {
        match self {
            Manager::Ext(m) => Device::Ext(m.get_data_device(seat, qh, ())),
            Manager::Wlr(m) => Device::Wlr(m.get_data_device(seat, qh, ())),
        }
    }
}

impl Device {
    fn set_selection(&self, source: &Source) {
        match (self, source) {
            (Device::Ext(d), Source::Ext(s)) => d.set_selection(Some(s)),
            (Device::Wlr(d), Source::Wlr(s)) => d.set_selection(Some(s)),
            // Made by the same manager: never mixed.
            _ => {}
        }
    }

    fn destroy(&self) {
        match self {
            Device::Ext(d) => d.destroy(),
            Device::Wlr(d) => d.destroy(),
        }
    }
}

impl Offer {
    fn id(&self) -> ObjectId {
        match self {
            Offer::Ext(o) => o.id(),
            Offer::Wlr(o) => o.id(),
        }
    }

    fn receive(&self, mime: &str, fd: BorrowedFd<'_>) {
        match self {
            Offer::Ext(o) => o.receive(mime.to_owned(), fd),
            Offer::Wlr(o) => o.receive(mime.to_owned(), fd),
        }
    }

    fn destroy(&self) {
        match self {
            Offer::Ext(o) => o.destroy(),
            Offer::Wlr(o) => o.destroy(),
        }
    }
}

impl Source {
    fn id(&self) -> ObjectId {
        match self {
            Source::Ext(s) => s.id(),
            Source::Wlr(s) => s.id(),
        }
    }

    fn offer(&self, mime: &str) {
        match self {
            Source::Ext(s) => s.offer(mime.to_owned()),
            Source::Wlr(s) => s.offer(mime.to_owned()),
        }
    }
}

/// The worker's clipboard: the history, the data device, and the
/// selection the shell set itself while it is the selection.
#[derive(Default)]
pub struct Clipboard {
    /// Where pinned text is saved (`None`: nowhere).
    pins: Option<PathBuf>,
    history: Option<History>,
    manager: Option<Manager>,
    device: Option<Device>,
    qh: Option<QueueHandle<State>>,
    /// The types each offer announced so far, by offer.
    offers: HashMap<ObjectId, Vec<String>>,
    own: Option<(ObjectId, Arc<Content>)>,
}

impl Clipboard {
    pub fn new(pins: Option<PathBuf>) -> Clipboard {
        Clipboard {
            pins,
            ..Clipboard::default()
        }
    }
}

/// Binds data control (ext first, else wlr) and starts watching the
/// selection. Without either, or without a seat, there is no clipboard
/// history (logged); the main loop never hears of one.
pub fn bind(state: &mut State, globals: &GlobalList, qh: &QueueHandle<State>) {
    let manager = match globals.bind::<ExtDataControlManagerV1, _, _>(qh, 1..=1, ()) {
        Ok(m) => Manager::Ext(m),
        Err(_) => match globals.bind::<ZwlrDataControlManagerV1, _, _>(qh, 1..=1, ()) {
            Ok(m) => Manager::Wlr(m),
            Err(_) => {
                eprintln!(
                    "pikko-shell: the compositor offers no data control; there is no clipboard history"
                );
                return;
            }
        },
    };
    let Some(seat) = state.seat.clone() else {
        eprintln!("pikko-shell: no seat; there is no clipboard history");
        return;
    };
    let device = manager.device(&seat, qh);
    let history = match &state.clip.pins {
        Some(path) => History::load(path),
        None => History::in_memory(),
    };
    let items = history.items().to_vec();
    state.clip.history = Some(history);
    state.clip.manager = Some(manager);
    state.clip.device = Some(device);
    state.clip.qh = Some(qh.clone());
    state.emit(WlEvent::Clip(items));
}

/// Pins or unpins an item (the history saves pinned text).
pub fn pin(state: &mut State, id: ClipId, on: bool) {
    let Some(history) = state.clip.history.as_mut() else {
        return;
    };
    if let Err(e) = history.pin(id, on) {
        // Words only: never the item.
        eprintln!("pikko-shell: clipboard pin: {}", e.words());
    }
    let items = history.items().to_vec();
    state.emit(WlEvent::Clip(items));
}

/// Puts item `id` back on the clipboard (and at the top of the history).
pub fn copy_item(state: &mut State, id: ClipId) {
    let Some(content) = state.clip.history.as_mut().and_then(|h| h.promote(id)) else {
        return;
    };
    set_selection(state, content);
    if let Some(h) = &state.clip.history {
        let items = h.items().to_vec();
        state.emit(WlEvent::Clip(items));
    }
}

/// Puts `text` on the clipboard (a snippet). It isn't added to the history.
pub fn copy_text(state: &mut State, text: String) {
    set_selection(state, Arc::new(Content::Text(text)));
}

fn set_selection(state: &mut State, content: Arc<Content>) {
    let c = &mut state.clip;
    let (Some(manager), Some(device), Some(qh)) = (&c.manager, &c.device, &c.qh) else {
        return;
    };
    let source = manager.source(qh);
    for mime in content.mimes() {
        source.offer(mime);
    }
    device.set_selection(&source);
    // The one it replaces (if it was the shell's) is cancelled and
    // destroyed when the compositor says so.
    c.own = Some((source.id(), content));
}

/// A new selection: read (unless it is the shell's own) and offered to the
/// history.
fn selection(state: &mut State, conn: &Connection, offer: Option<Offer>) {
    let Some(offer) = offer else { return };
    let mimes = state.clip.offers.remove(&offer.id()).unwrap_or_default();
    let ours = state.clip.own.is_some();
    let changed = match state.clip.history.as_mut() {
        Some(history) if !ours => history.offer(&mimes, |mime| read_offer(conn, &offer, mime)),
        _ => false,
    };
    offer.destroy();
    if changed && let Some(h) = &state.clip.history {
        let items = h.items().to_vec();
        state.emit(WlEvent::Clip(items));
    }
}

/// Reads the selection as `mime`: at most `clip::read_cap(mime)` bytes,
/// within [`READ_TIMEOUT`]. `None` when it couldn't be read in time.
fn read_offer(conn: &Connection, offer: &Offer, mime: &str) -> Option<Vec<u8>> {
    let (mut reader, writer) = io::pipe().ok()?;
    offer.receive(mime, writer.as_fd());
    let deadline = Instant::now() + READ_TIMEOUT;
    // The request (with its copy of the write end) must reach the
    // compositor before anything can arrive.
    loop {
        match conn.flush() {
            Ok(()) => break,
            Err(WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return None,
        }
    }
    drop(writer);
    let cap = clip::read_cap(mime);
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let timeout = Timespec::try_from(left).ok()?;
        let mut fds = [PollFd::new(&reader, PollFlags::IN)];
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) => return None,
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return None,
        }
        match reader.read(&mut buf) {
            Ok(0) => return Some(out),
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                if out.len() >= cap {
                    out.truncate(cap);
                    return Some(out);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Someone pastes the shell's selection: its bytes go to `fd` on a thread
/// of their own (a slow reader never holds up the worker).
fn send(state: &State, source: &ObjectId, mime: &str, fd: OwnedFd) {
    let Some((id, content)) = &state.clip.own else {
        return;
    };
    if id != source || content.bytes_for(mime).is_none() {
        return;
    }
    let content = content.clone();
    let mime = mime.to_owned();
    let _ = std::thread::Builder::new()
        .name("pikko-paste".into())
        .spawn(move || {
            if let Some(bytes) = content.bytes_for(&mime) {
                let _ = std::fs::File::from(fd).write_all(bytes);
            }
        });
}

/// A source of the shell's was replaced: forgotten.
fn cancelled(state: &mut State, source: &ObjectId) {
    if state.clip.own.as_ref().is_some_and(|(id, _)| id == source) {
        state.clip.own = None;
    }
}

/// The device ended (the seat went away): no more clipboard events.
fn finished(state: &mut State) {
    if let Some(d) = state.clip.device.take() {
        d.destroy();
    }
    state.clip.offers.clear();
    state.clip.own = None;
}

fn offered(state: &mut State, offer: &ObjectId, mime: String) {
    if let Some(list) = state.clip.offers.get_mut(offer)
        && list.len() < MAX_MIMES
    {
        list.push(mime);
    }
}

/// The same handling for both protocols' devices, offers and sources.
macro_rules! data_control {
    ($variant:ident, $manager:ty, $manager_mod:ident, $device:ty, $device_mod:ident,
     $offer:ty, $offer_mod:ident, $source:ty, $source_mod:ident) => {
        impl Dispatch<$manager, ()> for State {
            fn event(
                _: &mut Self,
                _: &$manager,
                _: $manager_mod::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }

        impl Dispatch<$device, ()> for State {
            fn event(
                state: &mut Self,
                _: &$device,
                event: $device_mod::Event,
                _: &(),
                conn: &Connection,
                _: &QueueHandle<Self>,
            ) {
                match event {
                    $device_mod::Event::DataOffer { id } => {
                        state.clip.offers.insert(id.id(), Vec::new());
                    }
                    $device_mod::Event::Selection { id } => {
                        selection(state, conn, id.map(Offer::$variant));
                    }
                    // The primary selection (middle-click paste) isn't kept.
                    $device_mod::Event::PrimarySelection { id: Some(offer) } => {
                        state.clip.offers.remove(&offer.id());
                        offer.destroy();
                    }
                    $device_mod::Event::Finished => finished(state),
                    _ => {}
                }
            }

            event_created_child!(State, $device, [
                $device_mod::EVT_DATA_OFFER_OPCODE => ($offer, ()),
            ]);
        }

        impl Dispatch<$offer, ()> for State {
            fn event(
                state: &mut Self,
                offer: &$offer,
                event: $offer_mod::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                if let $offer_mod::Event::Offer { mime_type } = event {
                    offered(state, &offer.id(), mime_type);
                }
            }
        }

        impl Dispatch<$source, ()> for State {
            fn event(
                state: &mut Self,
                source: &$source,
                event: $source_mod::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                match event {
                    $source_mod::Event::Send { mime_type, fd } => {
                        send(state, &source.id(), &mime_type, fd);
                    }
                    $source_mod::Event::Cancelled => {
                        cancelled(state, &source.id());
                        source.destroy();
                    }
                    _ => {}
                }
            }
        }
    };
}

data_control!(
    Ext,
    ExtDataControlManagerV1,
    ext_data_control_manager_v1,
    ExtDataControlDeviceV1,
    ext_data_control_device_v1,
    ExtDataControlOfferV1,
    ext_data_control_offer_v1,
    ExtDataControlSourceV1,
    ext_data_control_source_v1
);
data_control!(
    Wlr,
    ZwlrDataControlManagerV1,
    zwlr_data_control_manager_v1,
    ZwlrDataControlDeviceV1,
    zwlr_data_control_device_v1,
    ZwlrDataControlOfferV1,
    zwlr_data_control_offer_v1,
    ZwlrDataControlSourceV1,
    zwlr_data_control_source_v1
);
