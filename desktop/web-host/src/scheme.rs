//! The `pikko://` scheme: UI bundles embedded in the binary.
//!
//! `pikko://shell/<surface>/<path>` serves the asset `<surface>/<path>`
//! (`<surface>/index.html` for the folder itself), or else whatever the
//! `dynamic` callback returns for that key. `pikko://app/<app>/<path>` is the
//! same for a built-in app's page (key `<app>/<path>`); a process embeds only
//! its own assets, so the shell serves no app and an app host no surface.
//! Every response carries `Content-Security-Policy` (by default
//! `default-src pikko:; connect-src 'none'`) and `Cache-Control: no-store`;
//! anything else is a 404.

use std::rc::Rc;

use gtk4::{gio, glib};
use pikko_bridge::Surface;
use webkit6::soup;

/// The scheme's name.
pub const SCHEME: &str = "pikko";
/// Every page and asset lives under this prefix.
pub const SHELL_PREFIX: &str = "pikko://shell/";
/// The built-in apps' pages live under this prefix.
pub const APP_PREFIX: &str = "pikko://app/";
/// The policy every response carries: everything from `pikko:` only, and no
/// fetch, XHR, WebSocket or EventSource at all.
pub const CSP: &str = "default-src pikko:; connect-src 'none'";

/// The folder a surface's UI lives in: its page is
/// `pikko://shell/<dir>/index.html`, built from `desktop/ui/src/surfaces/<dir>/`.
pub fn surface_dir(s: Surface) -> &'static str {
    match s {
        Surface::MenuBar => "menubar",
        Surface::Dock => "dock",
        Surface::ControlCentre => "control",
        Surface::NotificationHistory => "history",
        Surface::Banners => "banners",
        Surface::Osd => "osd",
        Surface::CommandBar => "cmdbar",
        Surface::Dialog => "dialog",
        Surface::WallpaperPicker => "wallpaper",
        Surface::Overview => "overview",
        Surface::AppsGrid => "appsgrid",
        Surface::ScreenshotBar => "shotbar",
        Surface::ComputerControlBar => "ccbar",
        Surface::Lock => "lock",
        Surface::Greeter => "greeter",
        Surface::FirstRun => "firstrun",
        Surface::TestPage => "testpage",
    }
}

/// `pikko://shell/<dir>/`: the only place `s`'s view may navigate.
pub fn surface_prefix(s: Surface) -> String {
    format!("{SHELL_PREFIX}{}/", surface_dir(s))
}

/// `(key, bytes, mime)`, key `<surface>/<path>` (e.g. `dock/index.js`).
pub type Asset = (&'static str, &'static [u8], &'static str);

/// Serves keys the embedded assets lack (e.g. icons the host makes at run
/// time): the key in, the bytes and their mime type out.
pub type Dynamic = Rc<dyn Fn(&str) -> Option<(glib::Bytes, String)>>;

/// The asset key a URI asks for, or `None` when it is not a plain
/// `pikko://shell/<surface>/<path>`: other hosts, missing surface, empty,
/// `.` or `..` segments, percent escapes and backslashes are all refused, so
/// no key ever climbs out of its surface. Query and fragment are ignored.
pub fn asset_key(uri: &str) -> Option<String> {
    let rest = uri
        .strip_prefix(SHELL_PREFIX)
        .or_else(|| uri.strip_prefix(APP_PREFIX))?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (surface, path) = rest.split_once('/')?;
    let plain_name = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    if !plain_name(surface) {
        return None;
    }
    let path = if path.is_empty() { "index.html" } else { path };
    let plain_segment = |seg: &str| {
        !seg.is_empty() && seg != "." && seg != ".." && !seg.contains(['%', '\\', '\0'])
    };
    if !path.split('/').all(plain_segment) {
        return None;
    }
    Some(format!("{surface}/{path}"))
}

/// `pikko://app/<app>/`: the only place an app's view may navigate.
pub fn app_prefix(app: &str) -> String {
    format!("{APP_PREFIX}{app}/")
}

/// The headers every `pikko://` response carries, 404s included.
pub fn response_headers() -> [(&'static str, &'static str); 3] {
    headers_with_csp(CSP)
}

/// [`response_headers`] with another policy.
pub fn headers_with_csp(csp: &'static str) -> [(&'static str, &'static str); 3] {
    [
        ("Content-Security-Policy", csp),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
    ]
}

/// Looks a key up in the embedded assets.
pub fn find(assets: &[Asset], key: &str) -> Option<(&'static [u8], &'static str)> {
    assets
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, bytes, mime)| (*bytes, *mime))
}

/// Registers `pikko://` on `ctx`. `pikko` is a secure scheme (pages are
/// secure contexts); it is not local, so its pages can't reach `file://`.
pub fn register(ctx: &webkit6::WebContext, assets: &'static [Asset], dynamic: Dynamic) {
    register_with_csp(ctx, assets, dynamic, CSP);
}

/// [`register`] with the policy `csp` on every response (an app that needs
/// more than [`CSP`], such as the Viewer's PDF view, says so here).
pub fn register_with_csp(
    ctx: &webkit6::WebContext,
    assets: &'static [Asset],
    dynamic: Dynamic,
    csp: &'static str,
) {
    if let Some(security) = ctx.security_manager() {
        security.register_uri_scheme_as_secure(SCHEME);
    }
    ctx.register_uri_scheme(SCHEME, move |request| {
        let uri = request.uri().unwrap_or_default();
        let found = asset_key(&uri).and_then(|key| {
            find(assets, &key)
                .map(|(bytes, mime)| (glib::Bytes::from_static(bytes), mime.to_owned()))
                .or_else(|| dynamic(&key))
        });
        let (status, bytes, mime) = match found {
            Some((bytes, mime)) => (200, bytes, mime),
            None => (
                404,
                glib::Bytes::from_static(b"Not found"),
                "text/plain".to_owned(),
            ),
        };
        let len = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        let stream = gio::MemoryInputStream::from_bytes(&bytes);
        let response = webkit6::URISchemeResponse::new(&stream, len);
        response.set_status(status, None);
        response.set_content_type(&mime);
        let headers = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
        // The header set replaces WebKit's own, so it names the type too
        // (with nosniff, a script without one would not run).
        headers.append("Content-Type", &mime);
        for (name, value) in headers_with_csp(csp) {
            headers.append(name, value);
        }
        response.set_http_headers(headers);
        request.finish_with_response(&response);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_for_plain_shell_uris() {
        for (uri, key) in [
            ("pikko://shell/testpage/", "testpage/index.html"),
            ("pikko://shell/testpage/index.html", "testpage/index.html"),
            ("pikko://shell/dock/index.js?v=1#top", "dock/index.js"),
            (
                "pikko://shell/control/icons/wifi-3.svg",
                "control/icons/wifi-3.svg",
            ),
            ("pikko://shell/cmd_bar/x", "cmd_bar/x"),
        ] {
            assert_eq!(asset_key(uri).as_deref(), Some(key), "{uri}");
        }
    }

    #[test]
    fn everything_else_has_no_key() {
        for uri in [
            "pikko://shell/testpage",
            "pikko://shell/",
            "pikko://shell//index.html",
            "pikko://other/testpage/index.html",
            "pikko://shell.evil/testpage/index.html",
            "pikko:shell/testpage/index.html",
            "http://shell/testpage/index.html",
            "file:///etc/passwd",
            "pikko://shell/testpage/../dock/index.html",
            "pikko://shell/testpage/./index.html",
            "pikko://shell/testpage/%2e%2e/x",
            "pikko://shell/testpage/a\\b",
            "pikko://shell/testpage/sub/",
            "pikko://shell/Test/index.html",
            "pikko://shell/../etc/passwd",
        ] {
            assert_eq!(asset_key(uri), None, "{uri}");
        }
    }

    #[test]
    fn every_surface_has_its_own_plain_folder() {
        let all = [
            Surface::MenuBar,
            Surface::Dock,
            Surface::ControlCentre,
            Surface::NotificationHistory,
            Surface::Banners,
            Surface::Osd,
            Surface::CommandBar,
            Surface::Dialog,
            Surface::WallpaperPicker,
            Surface::Overview,
            Surface::AppsGrid,
            Surface::ScreenshotBar,
            Surface::ComputerControlBar,
            Surface::Lock,
            Surface::Greeter,
            Surface::FirstRun,
            Surface::TestPage,
        ];
        let mut dirs: Vec<&str> = all.iter().map(|s| surface_dir(*s)).collect();
        for (s, dir) in all.iter().zip(&dirs) {
            let index = format!("{}index.html", surface_prefix(*s));
            assert_eq!(asset_key(&index), Some(format!("{dir}/index.html")));
        }
        dirs.sort_unstable();
        dirs.dedup();
        assert_eq!(dirs.len(), all.len(), "no two surfaces share a folder");
        // The plan's folders (desktop/ui/src/surfaces/<dir>).
        assert_eq!(surface_dir(Surface::NotificationHistory), "history");
        assert_eq!(surface_dir(Surface::Banners), "banners");
        assert_eq!(surface_dir(Surface::Osd), "osd");
        // One folder is not a prefix of another's URL.
        assert!(!surface_prefix(Surface::Dock).starts_with(&surface_prefix(Surface::Dialog)));
    }

    #[test]
    fn every_response_has_the_csp_and_no_store() {
        let h = response_headers();
        assert!(h.contains(&(
            "Content-Security-Policy",
            "default-src pikko:; connect-src 'none'"
        )));
        assert!(h.contains(&("Cache-Control", "no-store")));
    }

    #[test]
    fn app_pages_have_keys_in_their_own_folder() {
        assert_eq!(
            asset_key("pikko://app/calculator/index.html").as_deref(),
            Some("calculator/index.html")
        );
        assert_eq!(
            asset_key("pikko://app/testapp/").as_deref(),
            Some("testapp/index.html")
        );
        assert_eq!(
            asset_key("pikko://app/_shell/app.css").as_deref(),
            Some("_shell/app.css")
        );
        for uri in [
            "pikko://app/calculator",
            "pikko://app/",
            "pikko://app/calculator/../notes/index.html",
            "pikko://apps/calculator/index.html",
            "pikko://app.evil/calculator/index.html",
        ] {
            assert_eq!(asset_key(uri), None, "{uri}");
        }
        assert_eq!(app_prefix("notes"), "pikko://app/notes/");
        assert!(!app_prefix("notes").starts_with(&app_prefix("note")));
    }

    #[test]
    fn another_policy_replaces_only_the_csp() {
        let h = headers_with_csp("default-src pikko:; img-src pikko: data:");
        assert!(h.contains(&(
            "Content-Security-Policy",
            "default-src pikko:; img-src pikko: data:"
        )));
        assert!(h.contains(&("Cache-Control", "no-store")));
        assert!(h.contains(&("X-Content-Type-Options", "nosniff")));
    }

    #[test]
    fn find_looks_up_by_key() {
        static ASSETS: &[Asset] = &[("a/index.html", b"<p>", "text/html")];
        assert_eq!(
            find(ASSETS, "a/index.html"),
            Some((&b"<p>"[..], "text/html"))
        );
        assert_eq!(find(ASSETS, "a/index.js"), None);
    }
}
