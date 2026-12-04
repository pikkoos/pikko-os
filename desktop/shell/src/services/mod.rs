//! System services the shell reads or asks, over D-Bus (zbus), and the
//! installed apps (GIO).

pub mod a11y;
pub mod apps;
pub mod bluez;
pub mod brightness;
pub mod clock;
pub mod firstrun_store;
pub mod idle;
pub mod keyring_ui;
pub mod lock;
pub mod lockinfo;
pub mod lockmgr;
pub mod logind;
pub mod nm;
pub mod nm_agent;
pub mod notifications;
pub mod packagekit;
pub mod polkit_ui;
pub mod screensaver;
pub mod sleepgate;
pub mod sound;
pub mod status;
pub mod switchuser;
pub mod systemd;
pub mod timezone;
pub mod upower;
