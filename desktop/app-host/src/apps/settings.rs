//! Settings, on the host: a thin adapter from `AppBackend` to the
//! `pikko-settings` library (which has no GTK and so cannot name the host's
//! types). Every page's calls are answered there; this file only passes them
//! through, and holds the one thing a page may not do for itself, the native
//! secret dialog, for the calls that need it.

use async_trait::async_trait;
use pikko_app_bridge::{AppCall, AppId};
use pikko_settings::{Ports, SettingsBackend};
use serde_json::Value;

use crate::backend::{AppBackend, AppCtx};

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

    async fn handle(&self, call: AppCall, _ctx: &AppCtx) -> Result<Value, String> {
        self.inner.handle(call).await
    }
}
