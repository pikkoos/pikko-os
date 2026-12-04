//! What keeps the menu bar's clock right besides the turn of the minute:
//! the time zone (systemd-timedated's `Timezone`) and waking from sleep
//! (logind's `PrepareForSleep(false)`; the minute timer runs on the
//! monotonic clock, which stops while the computer sleeps).
//!
//! timedated is bus-activated and exits when idle, so this never keeps it
//! awake: the zone is read once at start (which may start it), then only
//! when timedated itself says it changed (it is running then), and on
//! waking with `NO_AUTO_START`, so a wake-up never starts it. While it is
//! not running the clock keeps the zone it last knew.

use futures_util::StreamExt;
use zbus::message::Type as MessageType;
use zbus::proxy::MethodFlags;
use zbus::wire::OwnedVariant;
use zbus::{Connection, MatchRule, MessageStream, Proxy};

use crate::services::status::{Follow, system_bus_loop};

const TIMEDATED: &str = "org.freedesktop.timedate1";
const TIMEDATED_PATH: &str = "/org/freedesktop/timedate1";
const LOGIND: &str = "org.freedesktop.login1";

/// What the clock should do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockNews {
    /// The time zone to show (`None`: local time), and redraw.
    Zone(Option<String>),
    /// Redraw with the zone already known (woken, timedated not running).
    Redraw,
}

/// timedated's `Timezone`. `Err(())` when it can't be read; with `start`
/// false the bus is asked not to start timedated for it.
pub(crate) async fn timezone(conn: &Connection, start: bool) -> Result<Option<String>, ()> {
    let props = Proxy::new(
        conn,
        TIMEDATED,
        TIMEDATED_PATH,
        "org.freedesktop.DBus.Properties",
    )
    .await
    .map_err(|_| ())?;
    let flags = if start {
        MethodFlags::empty()
    } else {
        MethodFlags::NO_AUTO_START
    };
    let value: Option<OwnedVariant> = props
        .call_with_flags("Get", flags, &(TIMEDATED, "Timezone"))
        .await
        .map_err(|_| ())?;
    let zone = value
        .and_then(|v| String::try_from(v).ok())
        .filter(|z| !z.is_empty());
    Ok(zone)
}

/// Calls `send` with the time zone now, then again whenever timedated says
/// it changed or the computer wakes, for as long as `send` returns true.
/// Without a system bus it says so once and tries again with a backoff.
pub async fn watch(send: impl Fn(ClockNews) -> bool) {
    system_bus_loop("the clock's time zone and wake-ups", |conn| {
        follow(conn, &send)
    })
    .await;
}

async fn follow(conn: Connection, send: &impl Fn(ClockNews) -> bool) -> Follow {
    let rules = [
        // timedated's own change notice (sent while it runs).
        MatchRule::builder()
            .msg_type(MessageType::Signal)
            .sender(TIMEDATED)
            .member("PropertiesChanged")
            .build(),
        MatchRule::builder()
            .msg_type(MessageType::Signal)
            .sender(LOGIND)
            .interface("org.freedesktop.login1.Manager")
            .member("PrepareForSleep")
            .build(),
    ];
    let mut streams = Vec::new();
    for r in rules {
        let Ok(r) = r else {
            return Follow::Ended { started: false };
        };
        match MessageStream::for_match_rule(r, &conn, None).await {
            Ok(s) => streams.push(s),
            Err(_) => return Follow::Ended { started: false },
        }
    }
    // At start, timedated may be started to learn the zone (once).
    if !send(ClockNews::Zone(timezone(&conn, true).await.ok().flatten())) {
        return Follow::Stop;
    }
    let mut all = futures_util::stream::select_all(streams);
    while let Some(msg) = all.next().await {
        let Ok(msg) = msg else { continue };
        let header = msg.header();
        let waking = header
            .member()
            .is_some_and(|m| m.as_str() == "PrepareForSleep");
        // Going to sleep (`true`) changes nothing; waking (`false`) does.
        if waking && msg.body().deserialize::<bool>().unwrap_or(false) {
            continue;
        }
        let news = match timezone(&conn, false).await {
            Ok(zone) => ClockNews::Zone(zone),
            // Not running: keep the zone already known.
            Err(()) => ClockNews::Redraw,
        };
        if !send(news) {
            return Follow::Stop;
        }
    }
    Follow::Ended { started: true }
}
