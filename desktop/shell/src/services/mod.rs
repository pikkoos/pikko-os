//! System services the shell reads or asks, over D-Bus (zbus), and the
//! installed apps (GIO).

pub mod a11y;
pub mod apps;
pub mod appsource;
pub mod bluez;
pub mod brightness;
pub mod clock;
pub mod computer_control;
pub mod lid;
pub mod firstrun_store;
pub mod idle;
pub mod ime;
pub mod lock;
pub mod lockinfo;
pub mod lockmgr;
pub mod logind;
pub mod night_light;
pub mod nm;
pub mod nm_agent;
pub mod notifications;
pub mod orca;
pub mod osk;
pub mod overview;
pub mod packagekit;
pub mod recorder;
pub mod scheme;
pub mod screensaver;
pub mod sleep_timer;
pub mod sleepgate;
pub mod sound;
pub mod status;
pub mod switchuser;
pub mod systemd;
pub mod timezone;
pub mod upower;
pub mod wallpaper_photos;
