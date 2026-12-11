//! The Rust half of the office apps (GTK-free; `pikko-app docs` wraps it in an
//! `AppBackend`).
//!
//! - Documents live in Pikko's own format (`pikko-doc`). The page holds the
//!   editor and nothing else: the module opens, validates and writes files,
//!   keeps the autosave draft, runs `pikko-export` with a fixed command line,
//!   and is the only thing that asks agentd for `docs.create` or
//!   `docs.rewrite` (through the locked-down `Invoker`).
//! - A page never names a path. Files arrive as host tokens that the host
//!   turns into paths (checked against the window's roots) before calling in.
#![allow(
    clippy::collapsible_if,
    clippy::needless_range_loop,
    clippy::type_complexity
)]

pub mod docs;
pub mod onlyoffice;
pub mod sheets;
pub mod slides;

pub use docs::{DocsModule, MakeStart, Waiter};
pub use sheets::SheetsModule;
pub use slides::{PresentingHold, SlidesModule};
