//! The apps' restricted Wayland socket (security-context-v1).
//!
//! `pikko-session-start` connects to the real compositor socket, binds
//! `wp_security_context_manager_v1` and registers a listening socket at
//! `$XDG_RUNTIME_DIR/pikko/apps-wayland`. Every client that connects there
//! carries the security context, and labwc hides its privileged globals
//! (screencopy, layer shell, virtual input, …) from it. The compositor keeps
//! accepting on that socket until the write end of `close_fd` is closed, so
//! the returned [`AppsSocket`] holds it for the life of the session.

use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols::wp::security_context::v1::client::{
    wp_security_context_manager_v1::WpSecurityContextManagerV1,
    wp_security_context_v1::WpSecurityContextV1,
};

/// The security context every apps-socket client carries.
pub const SANDBOX_ENGINE: &str = "org.pikkoos.session";
pub const APP_ID: &str = "pikko.apps";
pub const INSTANCE_ID: &str = "session";

/// Owns the restricted socket: the write end of `close_fd` and the socket
/// file. Dropping it closes the listener in the compositor and removes the
/// file.
pub struct AppsSocket {
    path: PathBuf,
    _close_write: OwnedFd,
    _listener: UnixListener,
}

impl AppsSocket {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for AppsSocket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The connection to the real compositor socket, kept open for the session.
/// [`CompositorLink::run`] reads its events until the compositor goes away.
pub struct CompositorLink {
    _conn: Connection,
    queue: EventQueue<State>,
    state: State,
}

impl CompositorLink {
    /// Dispatches events until the connection fails (labwc exited), then
    /// returns the reason.
    pub fn run(mut self) -> io::Error {
        loop {
            if let Err(e) = self.queue.blocking_dispatch(&mut self.state) {
                return io::Error::other(format!("the compositor connection ended: {e}"));
            }
        }
    }
}

pub struct State;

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

delegate_noop!(State: ignore WpSecurityContextManagerV1);
delegate_noop!(State: ignore WpSecurityContextV1);

fn err(what: &str, e: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("{what}: {e}"))
}

/// Connects to the real socket at `real_display` (an absolute path) and
/// makes `listen_path` the restricted socket. A stale file at `listen_path`
/// is replaced.
pub fn create(real_display: &Path, listen_path: &Path) -> io::Result<(AppsSocket, CompositorLink)> {
    let stream = UnixStream::connect(real_display)
        .map_err(|e| err(&format!("can't connect to {}", real_display.display()), e))?;
    let conn =
        Connection::from_socket(stream).map_err(|e| err("can't start a Wayland connection", e))?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)
        .map_err(|e| err("can't read the compositor's globals", e))?;
    let qh = queue.handle();
    let manager: WpSecurityContextManagerV1 = globals
        .bind(&qh, 1..=1, ())
        .map_err(|e| err("the compositor offers no wp_security_context_manager_v1", e))?;

    match std::fs::remove_file(listen_path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(err(
                &format!("can't remove the old {}", listen_path.display()),
                e,
            ));
        }
    }
    let listener = UnixListener::bind(listen_path)
        .map_err(|e| err(&format!("can't listen on {}", listen_path.display()), e))?;

    let (close_read, close_write) = crate::systemd::pipe()?;
    let context = manager.create_listener(listener.as_fd(), close_read.as_fd(), &qh, ());
    context.set_sandbox_engine(SANDBOX_ENGINE.to_string());
    context.set_app_id(APP_ID.to_string());
    context.set_instance_id(INSTANCE_ID.to_string());
    context.commit();
    context.destroy();
    manager.destroy();
    // The round trip makes sure the compositor took the listener (a protocol
    // error would end the connection here).
    let mut state = State;
    queue
        .roundtrip(&mut state)
        .map_err(|e| err("the compositor refused the apps' socket", e))?;
    // The compositor has its own copy of the read end now.
    drop(close_read);

    Ok((
        AppsSocket {
            path: listen_path.to_path_buf(),
            _close_write: close_write,
            _listener: listener,
        },
        CompositorLink {
            _conn: conn,
            queue,
            state,
        },
    ))
}
