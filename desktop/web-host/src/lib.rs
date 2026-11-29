//! Hosting Pikko's web UI, shared by every process that shows it (the shell,
//! and later the lock screen and the greeter), so all of them follow the
//! same loading rules:
//!
//! - [`scheme`]: UI bundles embedded in the binary, served from
//!   `pikko://shell/<surface>/` with a strict CSP; everything else is 404.
//! - [`view`]: one WebKit context, one ephemeral network session and one web
//!   process for every view; navigation away refused, no pop-ups, no
//!   permissions, no developer tools in release builds; the bridge (one
//!   message handler with replies) and host → page events.
//! - [`layer`]: gtk4-layer-shell windows that remember their [`layer::LayerSpec`].
//! - [`stats`]: what was refused, for the test hooks.

pub mod layer;
pub mod scheme;
pub mod stats;
pub mod view;
