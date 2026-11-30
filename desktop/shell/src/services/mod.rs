//! System services the shell reads or asks, over D-Bus (zbus), and the
//! installed apps (GIO).

pub mod apps;
pub mod clock;
pub mod logind;
pub mod nm;
pub mod nm_agent;
pub mod status;
pub mod systemd;
