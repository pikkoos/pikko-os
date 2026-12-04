//! Settings, on the host: a thin adapter from `AppBackend` to the
//! `pikko-settings` library (which has no GTK and so cannot name the host's
//! types). Every page's calls are answered there; this file only passes them
//! through, and holds the one thing a page may not do for itself, the native
//! secret dialog, for the calls that need it.

use std::rc::Rc;

use async_trait::async_trait;
use pikko_app_bridge::{AppCall, AppId};
use pikko_settings::{EventSink, Ports, SettingsBackend};
use serde_json::Value;

use crate::backend::{AppBackend, AppCtx};
use crate::window::WindowHandle;

/// The window's page, as the library's events see it: every event goes out
/// through the host's tagged emit.
struct PageSink(WindowHandle);

impl EventSink for PageSink {
    fn emit(&self, tag: &str, json: &str) {
        self.0.emit_tagged(tag, json);
    }
}

pub struct Settings {
    inner: SettingsBackend,
}

impl Settings {
    pub fn new() -> Settings {
        Settings {
            inner: SettingsBackend::new(Ports::production()),
        }
    }
}

#[async_trait(?Send)]
impl AppBackend for Settings {
    fn app(&self) -> AppId {
        AppId::Settings
    }

    async fn handle(&self, call: AppCall, ctx: &AppCtx) -> Result<Value, String> {
        self.inner.set_sink(Rc::new(PageSink(ctx.window.clone())));
        self.inner.handle(call).await
    }
}
