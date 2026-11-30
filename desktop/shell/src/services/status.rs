//! Battery and Wi-Fi for the menu bar, from the system bus: UPower's
//! DisplayDevice (`Type`, `IsPresent`, `Percentage`, `State`) and
//! NetworkManager's `PrimaryConnection` (a Wi-Fi connection's access point:
//! `Ssid`, `Strength`). Both are read when the shell starts and again when
//! the service says something changed, or comes back after a restart.
//!
//! Read only: nothing here changes a setting. The SSID is outside text and
//! is made plain and short (`menubar::wifi_view`) before it leaves here.

use std::time::Duration;

use futures_util::{FutureExt, StreamExt};
use gtk4::glib;
use pikko_bridge::{BatteryView, WifiView};
use pikko_shell_core::menubar::{battery_view, is_wired, wifi_view};
use zbus::message::Type as MessageType;
use zbus::proxy::CacheProperties;
use zbus::{Connection, MatchRule, MessageStream, OwnedObjectPath};

const UPOWER: &str = "org.freedesktop.UPower";
const NM: &str = "org.freedesktop.NetworkManager";
/// How long to wait for more changes before reading again: NetworkManager
/// sends bursts (every access point's strength after a scan).
const SETTLE: Duration = Duration::from_millis(300);
const WIRELESS: &str = "802-11-wireless";

#[zbus::proxy(
    interface = "org.freedesktop.UPower.Device",
    default_service = "org.freedesktop.UPower",
    default_path = "/org/freedesktop/UPower/devices/DisplayDevice"
)]
trait Device {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn is_present(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn percentage(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn state(&self) -> zbus::Result<u32>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager",
    default_service = "org.freedesktop.NetworkManager",
    default_path = "/org/freedesktop/NetworkManager"
)]
trait NetworkManager {
    #[zbus(property)]
    fn primary_connection(&self) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.Connection.Active",
    default_service = "org.freedesktop.NetworkManager"
)]
trait ActiveConnection {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn specific_object(&self) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.AccessPoint",
    default_service = "org.freedesktop.NetworkManager"
)]
trait AccessPoint {
    #[zbus(property)]
    fn ssid(&self) -> zbus::Result<Vec<u8>>;
    #[zbus(property)]
    fn strength(&self) -> zbus::Result<u8>;
}

/// What changed, for the menu bar.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Battery(Option<BatteryView>),
    /// The connection in use: Wi-Fi (its access point), a cable, or none.
    Network {
        wifi: Option<WifiView>,
        wired: bool,
    },
}

/// The system bus, or `None` (logged once) where there is none.
pub async fn system_bus() -> Option<Connection> {
    match Connection::system().await {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("pikko-shell: no system bus ({e}); battery and Wi-Fi are not shown");
            None
        }
    }
}

/// The battery now; `None` without UPower or without a battery.
pub async fn battery(conn: &Connection) -> Option<BatteryView> {
    let d = DeviceProxy::builder(conn)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()?;
    let kind = d.kind().await.ok()?;
    let present = d.is_present().await.ok()?;
    let percentage = d.percentage().await.ok()?;
    let state = d.state().await.ok()?;
    battery_view(kind, present, percentage, state)
}

/// The connection in use now: NetworkManager's primary connection, as Wi-Fi
/// (its access point) or a cable. Neither without NetworkManager or offline.
pub async fn network(conn: &Connection) -> Status {
    let none = Status::Network {
        wifi: None,
        wired: false,
    };
    let Some(active) = primary(conn).await else {
        return none;
    };
    let Ok(kind) = active.kind().await else {
        return none;
    };
    if is_wired(&kind) {
        return Status::Network {
            wifi: None,
            wired: true,
        };
    }
    if kind != WIRELESS {
        return none;
    }
    Status::Network {
        wifi: wifi(conn, &active).await,
        wired: false,
    }
}

/// The access point of a Wi-Fi connection.
async fn wifi(conn: &Connection, active: &ActiveConnectionProxy<'_>) -> Option<WifiView> {
    let ap = active.specific_object().await.ok()?;
    if ap.as_str() == "/" {
        return None;
    }
    let ap = AccessPointProxy::builder(conn)
        .path(ap)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()?;
    let ssid = ap.ssid().await.ok()?;
    let strength = ap.strength().await.ok()?;
    Some(wifi_view(&ssid, strength))
}

/// NetworkManager's primary connection, if there is one.
async fn primary(conn: &Connection) -> Option<ActiveConnectionProxy<'static>> {
    let nm = NetworkManagerProxy::builder(conn)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()?;
    let primary = nm.primary_connection().await.ok()?;
    if primary.as_str() == "/" {
        return None;
    }
    ActiveConnectionProxy::builder(conn)
        .path(primary)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()
}

/// Signals that mean `service` may have changed what it shows: any of its
/// property changes (the standard signal and NetworkManager's own), and the
/// service starting or stopping.
async fn changes(
    conn: &Connection,
    service: &'static str,
) -> zbus::Result<impl futures_util::Stream<Item = ()> + use<>> {
    let props = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(service)
        .member("PropertiesChanged")
        .build()?;
    let owner = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender("org.freedesktop.DBus")
        .interface("org.freedesktop.DBus")
        .member("NameOwnerChanged")
        .arg(0, service)
        .build()?;
    let props = MessageStream::for_match_rule(props, conn, None).await?;
    let owner = MessageStream::for_match_rule(owner, conn, None).await?;
    Ok(futures_util::stream::select(props, owner).map(|_| ()))
}

/// Calls `send` with the battery and the Wi-Fi now, then again whenever
/// UPower or NetworkManager reports a change, for as long as `send`
/// returns true.
pub async fn watch(send: impl Fn(Status) -> bool) {
    let Some(conn) = system_bus().await else {
        return;
    };
    let (Ok(up), Ok(nm)) = (changes(&conn, UPOWER).await, changes(&conn, NM).await) else {
        eprintln!(
            "pikko-shell: can't follow UPower or NetworkManager; battery and Wi-Fi may go stale"
        );
        let _ = send(Status::Battery(battery(&conn).await)) && send(network(&conn).await);
        return;
    };
    if !send(Status::Battery(battery(&conn).await)) || !send(network(&conn).await) {
        return;
    }
    enum Which {
        Up,
        Nm,
    }
    let mut both = futures_util::stream::select(up.map(|()| Which::Up), nm.map(|()| Which::Nm));
    while let Some(first) = both.next().await {
        // Wait for the burst to settle, then read each service once.
        glib::timeout_future(SETTLE).await;
        let (mut up, mut nm) = (false, false);
        let mut mark = |w: Which| match w {
            Which::Up => up = true,
            Which::Nm => nm = true,
        };
        mark(first);
        while let Some(Some(w)) = both.next().now_or_never() {
            mark(w);
        }
        if up && !send(Status::Battery(battery(&conn).await)) {
            return;
        }
        if nm && !send(network(&conn).await) {
            return;
        }
    }
}
