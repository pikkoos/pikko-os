//! Settings, on the host: a thin adapter from `AppBackend` to the
//! `pikko-settings` library (which has no GTK and so cannot name the host's
//! types). Every page's calls are answered there; this file only passes them
//! through, and holds the one thing a page may not do for itself, the native
//! secret dialog, for the calls that need it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;

use async_trait::async_trait;
use gtk4::glib;
use pikko_app_bridge::{AppCall, AppId};
use pikko_settings::{Appearance, EventSink, Ports, SettingsBackend};
use pikko_web_host::scheme::Dynamic;
use serde_json::Value;

use crate::backend::{AppBackend, AppCtx};
use crate::pick::{self, PickKind};
use crate::secret_dialog;
use crate::window::WindowHandle;

/// The window's page, as the library's events see it: every event goes out
/// through the host's tagged emit.
struct PageSink(WindowHandle);

impl EventSink for PageSink {
    fn emit(&self, tag: &str, json: &str) {
        self.0.emit_tagged(tag, json);
    }
}

/// The four bundled wallpapers, shown on the Appearance page as pictures.
const BUNDLED: [(&str, &[u8]); 4] = [
    (
        "sunrise",
        include_bytes!("../../../session/data/wallpapers/sunrise.svg"),
    ),
    (
        "dawn",
        include_bytes!("../../../session/data/wallpapers/dawn.svg"),
    ),
    (
        "night",
        include_bytes!("../../../session/data/wallpapers/night.svg"),
    ),
    (
        "monsoon",
        include_bytes!("../../../session/data/wallpapers/monsoon.svg"),
    ),
];

/// A theme pack is at most 16 KB; one byte more is read so a larger file is
/// seen to be larger.
const MAX_PACK_READ: u64 = 16 * 1024 + 1;
/// Thumbnails kept in memory for the page's photo list.
const MAX_THUMBS: usize = 24;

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
        // The hotspot's password is asked here, in the host's own window,
        // and goes straight into NetworkManager: never through the page.
        if let AppCall::NetHotspotSet { on: true, ssid } = &call {
            self.inner.hotspot_check(ssid)?;
            let Some(parent) = ctx.window.parent() else {
                return Err("I couldn't open the password window.".into());
            };
            // Cancel changes nothing.
            let Some(password) =
                secret_dialog::ask(&parent, "Hotspot password", "Hotspot password").await
            else {
                return Ok(Value::Null);
            };
            return self.inner.hotspot_on(ssid, password.expose()).await;
        }
        match call {
            // The picture, the save place and the theme file are chosen in
            // the host's own dialogs; the page never names a path.
            AppCall::WallpaperPickPhoto => {
                let Some(path) = pick::pick_file(PickKind::Image).await else {
                    return Ok(Value::Null);
                };
                self.inner.wallpaper_keep(path).await
            }
            AppCall::ThemeExport => {
                let json = self.inner.theme_export_json()?;
                let Some(path) = pick::save_file("my-pikko-theme.json").await else {
                    return Ok(Value::Null);
                };
                std::fs::write(&path, json.as_bytes())
                    .map_err(|_| "I couldn't save that file.".to_string())?;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Ok(Value::String(name))
            }
            AppCall::ThemeImport => {
                let Some(path) = pick::pick_file(PickKind::Any).await else {
                    return Ok(Value::Null);
                };
                let mut text = String::new();
                std::fs::File::open(&path)
                    .and_then(|f| f.take(MAX_PACK_READ).read_to_string(&mut text))
                    .map_err(|_| "I couldn't read that file.".to_string())?;
                self.inner.theme_import_json(&text)
            }
            other => self.inner.handle(other).await,
        }
    }

    /// `settings/wallpaper/bundled/<name>.svg` (the four bundled pictures)
    /// and `settings/wallpaper/photo/<name>` (a small copy of a kept photo; only names
    /// the host issued are served).
    fn dynamic(&self) -> Option<Dynamic> {
        let appearance = Appearance::production();
        let thumbs: RefCell<HashMap<String, glib::Bytes>> = RefCell::new(HashMap::new());
        Some(Rc::new(move |key| {
            if let Some(file) = key.strip_prefix("settings/wallpaper/bundled/") {
                let name = file.strip_suffix(".svg")?;
                let (_, data) = BUNDLED.iter().find(|(n, _)| *n == name)?;
                return Some((glib::Bytes::from_static(data), "image/svg+xml".to_owned()));
            }
            let name = key.strip_prefix("settings/wallpaper/photo/")?;
            if let Some(b) = thumbs.borrow().get(name) {
                return Some((b.clone(), "image/jpeg".to_owned()));
            }
            let jpeg = glib::Bytes::from_owned(appearance.thumbnail(name)?);
            let mut cache = thumbs.borrow_mut();
            if cache.len() >= MAX_THUMBS {
                cache.clear();
            }
            cache.insert(name.to_owned(), jpeg.clone());
            Some((jpeg, "image/jpeg".to_owned()))
        }))
    }

    /// The page is going: the microphone test goes with it.
    fn flush(&self, _closing_last: bool) {
        self.inner.stop_mic();
    }
}
