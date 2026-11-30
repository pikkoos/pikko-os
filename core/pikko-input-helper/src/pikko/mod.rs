//! The Pikko backend of the input helper: Wayland to `pikko-labwc`, AT-SPI
//! and the shell. `screens`, `capture` (Task 18) and `elements`, `element_at`
//! and `focused` (Task 19) are wired; the other methods answer "Not wired
//! yet." until their own tasks (22, 29, 30).

pub mod breakflag;
pub mod config;
pub mod elements;

#[cfg(target_os = "linux")]
mod capture;
#[cfg(target_os = "linux")]
mod helper;
#[cfg(target_os = "linux")]
mod outputs;
#[cfg(target_os = "linux")]
mod wl;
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
