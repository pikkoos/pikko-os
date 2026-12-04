//! This session in logind, by the id in `$XDG_SESSION_ID`:
//! - Log out, Restart and Shut down, once the shell's flow goes ahead
//!   (apps asked to close first, the apps still open listed; see
//!   `pikko_shell_core::power`): `TerminateSession` for this session only,
//!   `Reboot(true)` and `PowerOff(true)` (interactive: polkit asks when an
//!   inhibitor or another user's session needs it). Nothing else calls
//!   them. What holds the computer up comes from `ListInhibitors`;
//! - Sleep (the command bar's command): the manager's `Suspend`;
//! - the lock (Task 23, ruling P6): the shell sets the session's
//!   `LockedHint` itself around its lock screen ([`set_locked_hint`]) and
//!   answers logind's `Lock` signal for the session, so `loginctl
//!   lock-session` locks too ([`watch_lock_requests`]);
//! - whether it is locked: the session's `LockedHint`, followed
//!   ([`watch_locked`]; notifications are held while it is true).

use futures_util::StreamExt;
use pikko_shell_core::power::Inhibitor;
use zbus::message::Type as MessageType;
use zbus::wire::OwnedVariant;
use zbus::{Connection, MatchRule, MessageStream, OwnedObjectPath};

use crate::services::status::{Follow, system_bus_loop};

const LOGIND: &str = "org.freedesktop.login1";
const SESSION: &str = "org.freedesktop.login1.Session";

/// This session's id, when it is a plain one.
fn session_id() -> Option<String> {
    std::env::var("XDG_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Why logging out didn't start, in plain words for the page.
pub const NO_SESSION: &str = "Pikko can't tell which session to end.";
pub const NOT_ENDED: &str = "Pikko couldn't log you out. Try again.";

/// Ends this session through logind. Only the shell's Log out flow calls
/// it, once it goes ahead.
pub async fn log_out() -> Result<(), &'static str> {
    let id = session_id().ok_or(NO_SESSION)?;
    let conn = Connection::system().await.map_err(|_| NOT_ENDED)?;
    conn.call_method(
        Some(LOGIND),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "TerminateSession",
        &(id.as_str(),),
    )
    .await
    .map_err(|e| {
        eprintln!("pikko-shell: logind TerminateSession failed: {e}");
        NOT_ENDED
    })?;
    Ok(())
}

pub const NOT_ASLEEP: &str = "Pikko couldn't put the computer to sleep. Try again.";

/// Turns the computer off (`PowerOff(true)`), or restarts it
/// (`Reboot(true)`): interactive, so polkit asks when something holds it
/// up. Only the shell's flow calls it, once it goes ahead.
pub async fn power_off_or_reboot(reboot: bool) -> Result<(), String> {
    let method = if reboot { "Reboot" } else { "PowerOff" };
    let conn = Connection::system().await.map_err(|e| e.to_string())?;
    conn.call_method(
        Some(LOGIND),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        method,
        &(true,),
    )
    .await
    .map_err(|e| format!("logind {method}: {e}"))?;
    Ok(())
}

/// logind's inhibitors now (`ListInhibitors`): what, who, why and mode
/// (outside text, made plain by `pikko_shell_core::power`). Empty when
/// logind can't be asked.
pub async fn inhibitors() -> Vec<Inhibitor> {
    let Ok(conn) = Connection::system().await else {
        return Vec::new();
    };
    let Ok(reply) = conn
        .call_method(
            Some(LOGIND),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "ListInhibitors",
            &(),
        )
        .await
    else {
        return Vec::new();
    };
    let list: Vec<(String, String, String, String, u32, u32)> =
        reply.body().deserialize().unwrap_or_default();
    list.into_iter()
        .map(|(what, who, why, mode, _, _)| Inhibitor {
            what,
            who,
            why,
            mode,
        })
        .collect()
}

/// Sets this session's `LockedHint` (`SetLockedHint`): agentd's locked
/// mode follows it.
pub async fn set_locked_hint(locked: bool) -> Result<(), String> {
    let id = session_id().ok_or("no session id")?;
    let conn = Connection::system().await.map_err(|e| e.to_string())?;
    let path = session_path(&conn, &id)
        .await
        .map_err(|e| format!("GetSession: {e}"))?;
    conn.call_method(
        Some(LOGIND),
        path.as_str(),
        Some(SESSION),
        "SetLockedHint",
        &(locked,),
    )
    .await
    .map_err(|e| format!("SetLockedHint: {e}"))?;
    Ok(())
}

/// Calls `lock` whenever logind asks this session to lock (its `Lock`
/// signal: `loginctl lock-session`, `Session.Lock` from anywhere), and once
/// whenever the watch (re)starts with the session's `LockedHint` already
/// true (the shell restarted while locked: the lock screen goes up again).
/// Without a session id it says so once and does nothing.
pub async fn watch_lock_requests(lock: impl Fn()) {
    let Some(id) = session_id() else {
        eprintln!("pikko-shell: no session id; logind can't ask the shell to lock");
        return;
    };
    system_bus_loop("lock requests", |conn| follow_lock(conn, &id, &lock)).await;
}

async fn follow_lock(conn: Connection, id: &str, lock: &impl Fn()) -> Follow {
    let Ok(owner) = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender("org.freedesktop.DBus")
        .interface("org.freedesktop.DBus")
        .member("NameOwnerChanged")
        .arg(0, LOGIND)
        .build()
    else {
        return Follow::Ended { started: false };
    };
    let Ok(owner) = MessageStream::for_match_rule(owner, &conn, None).await else {
        return Follow::Ended { started: false };
    };
    let Ok(path) = session_path(&conn, id).await else {
        return Follow::Ended { started: false };
    };
    let Ok(rule) = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(LOGIND)
        .path(path.as_str())
        .interface(SESSION)
        .member("Lock")
        .build()
    else {
        return Follow::Ended { started: false };
    };
    let Ok(requests) = MessageStream::for_match_rule(rule, &conn, None).await else {
        return Follow::Ended { started: false };
    };
    if locked_hint(&conn, &path).await == Some(true) {
        lock();
    }
    enum News {
        Lock,
        Owner,
    }
    let mut news =
        futures_util::stream::select(requests.map(|_| News::Lock), owner.map(|_| News::Owner));
    while let Some(n) = news.next().await {
        match n {
            News::Lock => lock(),
            News::Owner => break,
        }
    }
    Follow::Ended { started: true }
}

/// Asks logind to suspend (`Suspend`, interactive: polkit may ask).
pub async fn suspend() -> Result<(), &'static str> {
    let conn = Connection::system().await.map_err(|_| NOT_ASLEEP)?;
    conn.call_method(
        Some(LOGIND),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "Suspend",
        &(true,),
    )
    .await
    .map_err(|e| {
        eprintln!("pikko-shell: logind Suspend failed: {e}");
        NOT_ASLEEP
    })?;
    Ok(())
}

/// Calls `send` with whether this session is locked now, then again
/// whenever logind says the session's properties changed or logind comes
/// back, for as long as `send` returns true. Without a session id it says
/// so once and sends nothing (nothing is held for the lock).
pub async fn watch_locked(send: impl Fn(bool) -> bool) {
    let Some(id) = session_id() else {
        eprintln!("pikko-shell: no session id; notifications aren't held while locked");
        return;
    };
    system_bus_loop("the lock state", |conn| follow_locked(conn, &id, &send)).await;
}

async fn follow_locked(conn: Connection, id: &str, send: &impl Fn(bool) -> bool) -> Follow {
    // logind leaving or coming back: look the session up again.
    let Ok(owner) = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender("org.freedesktop.DBus")
        .interface("org.freedesktop.DBus")
        .member("NameOwnerChanged")
        .arg(0, LOGIND)
        .build()
    else {
        return Follow::Ended { started: false };
    };
    let Ok(owner) = MessageStream::for_match_rule(owner, &conn, None).await else {
        return Follow::Ended { started: false };
    };
    let Ok(path) = session_path(&conn, id).await else {
        return Follow::Ended { started: false };
    };
    let Ok(props) = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(LOGIND)
        .path(path.as_str())
        .interface("org.freedesktop.DBus.Properties")
        .member("PropertiesChanged")
        .build()
    else {
        return Follow::Ended { started: false };
    };
    let Ok(props) = MessageStream::for_match_rule(props, &conn, None).await else {
        return Follow::Ended { started: false };
    };
    let Some(locked) = locked_hint(&conn, &path).await else {
        return Follow::Ended { started: false };
    };
    if !send(locked) {
        return Follow::Stop;
    }
    enum News {
        Changed,
        Owner,
    }
    let mut news =
        futures_util::stream::select(props.map(|_| News::Changed), owner.map(|_| News::Owner));
    while let Some(n) = news.next().await {
        match n {
            News::Changed => {
                if let Some(locked) = locked_hint(&conn, &path).await
                    && !send(locked)
                {
                    return Follow::Stop;
                }
            }
            // Gone or back: start again (the session may have a new path).
            News::Owner => break,
        }
    }
    Follow::Ended { started: true }
}

/// The session's object path (`GetSession`).
async fn session_path(conn: &Connection, id: &str) -> zbus::Result<OwnedObjectPath> {
    let reply = conn
        .call_method(
            Some(LOGIND),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "GetSession",
            &(id,),
        )
        .await?;
    reply.body().deserialize()
}

/// The session's `LockedHint`, if it can be read.
async fn locked_hint(conn: &Connection, path: &OwnedObjectPath) -> Option<bool> {
    let reply = conn
        .call_method(
            Some(LOGIND),
            path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(SESSION, "LockedHint"),
        )
        .await
        .ok()?;
    let value: OwnedVariant = reply.body().deserialize().ok()?;
    bool::try_from(value).ok()
}
