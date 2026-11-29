//! The helper's `pikko` modules the integration tests need, included from
//! `src/` (the helper is a binary crate, so they can't be imported).
#![allow(dead_code, unused_imports)]

#[path = "../../src/pikko/atspi/mod.rs"]
pub mod atspi;
#[path = "../../src/pikko/atspi_roles.rs"]
pub mod atspi_roles;
#[path = "../../src/pikko/frames.rs"]
pub mod frames;
#[path = "../../src/pikko/windows.rs"]
pub mod windows;
