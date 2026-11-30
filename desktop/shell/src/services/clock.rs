//! What keeps the menu bar's clock right besides the turn of the minute:
//! the time zone (systemd-timedated's `Timezone`, read at start and again
//! when it changes) and waking from sleep (logind's `PrepareForSleep(false)`;
//! the minute timer runs on the monotonic clock, which stops while the
//! computer sleeps). Each time, the host is told the zone and redraws.

use futures_util::StreamExt;
use zbus::message::Type as MessageType;
use zbus::proxy::CacheProperties;
use zbus::{Connection, MatchRule, MessageStream};

use crate::services::status::{Follow, system_bus_loop};

const TIMEDATED: &str = "org.freedesktop.timedate1";
const LOGIND: &str = "org.freedesktop.login1";

#[zbus::proxy(
    interface = "org.freedesktop.timedate1",
    default_service = "org.freedesktop.timedate1",
    default_path = "/org/freedesktop/timedate1"
)]
trait Timedate {
    #[zbus(property)]
    fn timezone(&self) -> zbus::Result<String>;
}

/// The system's time zone id (`Asia/Kolkata`), or `None` without timedated.
async fn timezone(conn: &Connection) -> Option<String> {
    let t = TimedateProxy::builder(conn)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()?;
    t.timezone().await.ok().filter(|z| !z.is_empty())
}

/// Calls `send` with the time zone now, then again whenever it changes or
/// the computer wakes, for as long as `send` returns true. Without a system
/// bus it says so once and tries again with a backoff.
pub async fn watch(send: impl Fn(Option<String>) -> bool) {
    system_bus_loop("the clock's time zone and wake-ups", |conn| {
        follow(conn, &send)
    })
    .await;
}

async fn follow(conn: Connection, send: &impl Fn(Option<String>) -> bool) -> Follow {
    let rule = |b: zbus::match_rule::Builder<'static>| b.build();
    let rules = [
        rule(
            MatchRule::builder()
                .msg_type(MessageType::Signal)
                .sender(TIMEDATED)
                .member("PropertiesChanged"),
        ),
        rule(
            MatchRule::builder()
                .msg_type(MessageType::Signal)
                .sender("org.freedesktop.DBus")
                .interface("org.freedesktop.DBus")
                .member("NameOwnerChanged")
                .arg(0, TIMEDATED),
        ),
        rule(
            MatchRule::builder()
                .msg_type(MessageType::Signal)
                .sender(LOGIND)
                .interface("org.freedesktop.login1.Manager")
                .member("PrepareForSleep"),
        ),
    ];
    let mut streams = Vec::new();
    for r in rules {
        let Ok(r) = r else { return Follow::Ended };
        match MessageStream::for_match_rule(r, &conn, None).await {
            Ok(s) => streams.push(s),
            Err(_) => return Follow::Ended,
        }
    }
    if !send(timezone(&conn).await) {
        return Follow::Stop;
    }
    let mut all = futures_util::stream::select_all(streams);
    while let Some(msg) = all.next().await {
        let Ok(msg) = msg else { continue };
        // Going to sleep (`true`) changes nothing; waking (`false`) does.
        let header = msg.header();
        if header
            .member()
            .is_some_and(|m| m.as_str() == "PrepareForSleep")
            && msg.body().deserialize::<bool>().unwrap_or(false)
        {
            continue;
        }
        if !send(timezone(&conn).await) {
            return Follow::Stop;
        }
    }
    Follow::Ended
}
