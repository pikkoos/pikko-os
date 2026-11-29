//! The Pikko backend of the input helper: Wayland to `pikko-labwc`, AT-SPI
//! and the shell. Only the skeleton exists at this point. Every method
//! answers "Not wired yet." and is replaced by its own task (18, 19, 22, 29,
//! 30). `screens` already says whether the trusted display can be reached.

pub mod breakflag;
pub mod config;

#[cfg(target_os = "linux")]
mod helper;
#[cfg(target_os = "linux")]
pub use helper::PikkoHelper;

pub mod a11y_switch;
pub mod atspi;
pub mod atspi_roles;
pub mod frames;
pub mod layout;
pub mod windows;
#[cfg(target_os = "linux")]
pub mod selftest;
#[cfg(target_os = "linux")]
pub mod toplevels;
