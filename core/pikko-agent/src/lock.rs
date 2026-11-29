//! Whether the screen is locked. While it is, agentd itself refuses
//! everything except a few safe things (see [`LOCKED_SAFE_TOOLS`]), whoever
//! asks: no cloud, no approval cards, no undo.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use async_trait::async_trait;

/// The only tools a request may run while the screen is locked, and only
/// when a fixed pattern picks them (never the model).
pub const LOCKED_SAFE_TOOLS: [&str; 3] = ["media.play", "media.pause", "media.next"];

/// The reply to everything else while the screen is locked.
pub const LOCKED_REFUSAL: &str = "I can do that after you unlock.";

/// Answers whether the screen is locked right now.
pub trait LockWatch: Send + Sync {
    fn locked(&self) -> bool;
}

/// A computer whose lock agentd can't see (the Mac).
pub struct NeverLocked;

impl LockWatch for NeverLocked {
    fn locked(&self) -> bool {
        false
    }
}

/// Locked while a file exists. The pretend system's lock screen.
pub struct FileLock(pub PathBuf);

impl FileLock {
    pub fn new(path: PathBuf) -> Self {
        FileLock(path)
    }
}

impl LockWatch for FileLock {
    fn locked(&self) -> bool {
        // Only a file that is clearly missing means unlocked.
        match std::fs::symlink_metadata(&self.0) {
            Ok(_) => true,
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        }
    }
}

/// Where logind's view of this user's display session comes from.
#[async_trait]
pub trait LogindSource: Send + Sync {
    /// Starts watching this user's display session. `Ok(None)` means the user
    /// has no display session.
    async fn display_session(&self) -> Result<Option<Box<dyn LockedHintWatch>>, String>;
}

/// The `LockedHint` of one session: its value now, then each change.
#[async_trait]
pub trait LockedHintWatch: Send {
    /// The next value. An error means it can't be read any more.
    async fn next(&mut self) -> Result<bool, String>;
}

/// The session lock as logind reports it (`LockedHint`), kept up to date in
/// the background. It fails closed: locked until the first read, and locked
/// whenever the session, once found, can't be read.
pub struct LogindLock {
    locked: AtomicBool,
}

impl LockWatch for LogindLock {
    fn locked(&self) -> bool {
        self.locked.load(SeqCst)
    }
}

/// How long to wait before looking for the session again.
#[cfg(target_os = "linux")]
const LOGIND_RETRY: Duration = Duration::from_secs(5);

impl LogindLock {
    /// Watches this user's display session on the system bus.
    #[cfg(target_os = "linux")]
    pub fn spawn() -> Arc<LogindLock> {
        Self::spawn_with(Arc::new(system::SystemLogind), LOGIND_RETRY)
    }

    /// Watches `source` in the background, looking again `retry` after the
    /// session is missing or its watch breaks. Call inside a Tokio runtime.
    pub fn spawn_with(source: Arc<dyn LogindSource>, retry: Duration) -> Arc<LogindLock> {
        let lock = Arc::new(LogindLock { locked: AtomicBool::new(true) });
        let watcher = lock.clone();
        tokio::spawn(async move { watcher.run(source.as_ref(), retry).await });
        lock
    }

    fn set(&self, locked: bool) {
        self.locked.store(locked, SeqCst);
    }

    async fn run(&self, source: &dyn LogindSource, retry: Duration) {
        let mut found = false;
        loop {
            match source.display_session().await {
                Ok(Some(mut watch)) => {
                    found = true;
                    loop {
                        match watch.next().await {
                            Ok(hint) => self.set(hint),
                            Err(_) => {
                                eprintln!("I couldn't read whether the screen is locked, so I'm treating it as locked.");
                                self.set(true);
                                break;
                            }
                        }
                    }
                }
                Ok(None) => self.set(false),
                // Before a session was ever found this is the same as having
                // none; once one was, it fails closed.
                Err(_) => self.set(found),
            }
            tokio::time::sleep(retry).await;
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::future::poll_fn;
    use std::pin::Pin;

    use async_trait::async_trait;
    use zbus::export::futures_core::Stream;
    use zbus::proxy::{Builder, CacheProperties, PropertyStream};
    use zbus::{Connection, OwnedObjectPath, Proxy};

    use super::{LockedHintWatch, LogindSource};

    const LOGIN1: &str = "org.freedesktop.login1";

    pub struct SystemLogind;

    fn text(e: zbus::Error) -> String {
        e.to_string()
    }

    #[async_trait]
    impl LogindSource for SystemLogind {
        async fn display_session(&self) -> Result<Option<Box<dyn LockedHintWatch>>, String> {
            let conn = Connection::system().await.map_err(text)?;
            let manager = Proxy::new(&conn, LOGIN1, "/org/freedesktop/login1", "org.freedesktop.login1.Manager")
                .await
                .map_err(text)?;
            // SAFETY: getuid has no preconditions and can't fail.
            let uid = unsafe { libc::getuid() };
            let user: OwnedObjectPath = manager.call("GetUser", &(uid,)).await.map_err(text)?;
            let user = Proxy::new(&conn, LOGIN1, user, "org.freedesktop.login1.User").await.map_err(text)?;
            let (_, display): (String, OwnedObjectPath) = user.get_property("Display").await.map_err(text)?;
            if display.as_str() == "/" {
                return Ok(None);
            }
            // Cached up front: the change signal is listened to before the
            // first read, so no change is missed in between.
            let session: Proxy<'static> = Builder::new(&conn)
                .destination(LOGIN1)
                .path(display)
                .interface("org.freedesktop.login1.Session")
                .cache_properties(CacheProperties::Yes)
                .build()
                .await
                .map_err(text)?;
            let changes = Box::pin(session.receive_property_changed::<bool>("LockedHint").await);
            Ok(Some(Box::new(SessionWatch { _session: session, changes })))
        }
    }

    struct SessionWatch {
        _session: Proxy<'static>,
        changes: Pin<Box<PropertyStream<'static, bool>>>,
    }

    #[async_trait]
    impl LockedHintWatch for SessionWatch {
        async fn next(&mut self) -> Result<bool, String> {
            // The stream gives the current value first, then each change.
            let changed = poll_fn(|cx| self.changes.as_mut().poll_next(cx))
                .await
                .ok_or_else(|| "the session stopped reporting".to_string())?;
            changed.get().await.map_err(text)
        }
    }
}
