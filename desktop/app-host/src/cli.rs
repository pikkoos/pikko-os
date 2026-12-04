//! The command line, fixed (5.3.2):
//! `pikko-app <calculator|notes|files|viewer|convert|hwcheck> [--place <home|recent|bin>] [FILE_OR_URI…]`.
//! `pikko-app <calculator|notes|files|viewer> [--place <home|recent|bin>] [FILE_OR_URI…]`,
//! `pikko-app settings [--page <id>]`, and for sub-project 7: `pikko-app store [--detail <source>:<id>]`,
//! `pikko-app <docs|sheets|slides|photos|music> [FILE_OR_URI…]` and
//! `pikko-app made <id>`. (`AppId::Camera` has no word here: it is the
//! separate `pikko-camera` binary's.)
//! Anything else is refused, and the process exits 2 before any toolkit starts.
//! The file and URI arguments are the user's own act (the OS or Files hands
//! them over); the host turns each into a token before any page sees it.

use pikko_app_bridge::{AppId, SETTINGS_PAGES};
use pikko_appsrc::{AppRef, Source};

/// The place Files opens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Home,
    Recent,
    Bin,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Home => "home",
            Place::Recent => "recent",
            Place::Bin => "bin",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub app: AppId,
    pub place: Option<Place>,
    /// Settings: the page to open, one of [`SETTINGS_PAGES`].
    pub page: Option<&'static str>,
    /// Files or URIs, as given.
    pub targets: Vec<String>,
    /// `store --detail <source>:<id>`: the app whose page the store opens on.
    pub detail: Option<AppRef>,
    /// `made <id>`: which made app this window runs (`^[a-z0-9-]{3,40}$`).
    pub made: Option<String>,
}

pub const USAGE: &str = "usage: pikko-app <calculator|notes|files|viewer|convert|hwcheck> [--place <home|recent|bin>] [FILE_OR_URI…]\n       pikko-app store [--detail <apt|snap|flatpak>:<id>]\n       pikko-app <docs|sheets|slides|photos|music> [FILE_OR_URI…]\n       pikko-app made <id>"\n       pikko-app settings [--page <id>]";

/// The page folder and command-line word of an app.
pub fn app_name(app: AppId) -> &'static str {
    match app {
        AppId::Calculator => "calculator",
        AppId::Notes => "notes",
        AppId::Files => "files",
        AppId::Viewer => "viewer",
        AppId::Convert => "convert",
        AppId::HwCheck => "hwcheck",
        AppId::Store => "store",
        AppId::Docs => "docs",
        AppId::Sheets => "sheets",
        AppId::Slides => "slides",
        AppId::Photos => "photos",
        AppId::Music => "music",
        AppId::MadeApp => "made",
        AppId::Camera => "camera",
        AppId::Settings => "settings",
    }
}

pub fn app_of(name: &str) -> Option<AppId> {
    [
        AppId::Calculator,
        AppId::Notes,
        AppId::Files,
        AppId::Viewer,
        AppId::Convert,
        AppId::HwCheck,
        AppId::Store,
        AppId::Docs,
        AppId::Sheets,
        AppId::Slides,
        AppId::Photos,
        AppId::Music,
        AppId::MadeApp,
        AppId::Settings,
    ]
    .into_iter()
    .find(|a| app_name(*a) == name)
}

/// `<source>:<id>`, the id checked by `AppRef::parse`.
fn detail_of(value: &str) -> Result<AppRef, String> {
    let (source, id) = value
        .split_once(':')
        .ok_or("--detail needs <source>:<id>")?;
    let source = match source {
        "apt" => Source::Apt,
        "snap" => Source::Snap,
        "flatpak" => Source::Flatpak,
        _ => return Err(format!("no source '{source}'")),
    };
    AppRef::parse(source, id).map_err(|e| e.to_string())
}

/// A made app's id: what the Pikko made-apps store allows, so it can never be a path.
fn valid_made_id(id: &str) -> bool {
    (3..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The Settings page `name` is the id of, if it is one.
pub fn page_of(name: &str) -> Option<&'static str> {
    SETTINGS_PAGES.into_iter().find(|p| *p == name)
}

fn place_of(name: &str) -> Option<Place> {
    [Place::Home, Place::Recent, Place::Bin]
        .into_iter()
        .find(|p| p.name() == name)
}

/// The sub-project 7 apps, which have no `--place`.
fn is_sp7(app: AppId) -> bool {
    !matches!(
        app,
        AppId::Calculator | AppId::Notes | AppId::Files | AppId::Viewer
    )
}

impl Args {
    /// `args` without the program name.
    pub fn parse(args: &[String]) -> Result<Args, String> {
        let mut it = args.iter();
        let name = it.next().ok_or("no app named")?;
        let app = app_of(name).ok_or_else(|| format!("no app '{name}'"))?;
        let mut out = Args {
            app,
            place: None,
            page: None,
            targets: Vec::new(),
            detail: None,
            made: None,
        };
        while let Some(a) = it.next() {
            let (opt, inline) = match a.split_once('=') {
                Some((n, v)) if n.starts_with("--") => (n, Some(v.to_string())),
                _ => (a.as_str(), None),
            };
            if opt == "--place" && !is_sp7(app) {
                let value = match inline {
                    Some(v) => v,
                    None => it
                        .next()
                        .cloned()
                        .ok_or("--place needs home, recent or bin")?,
                };
                if out.place.is_some() {
                    return Err("--place given twice".into());
                }
                out.place = Some(place_of(&value).ok_or_else(|| format!("no place '{value}'"))?);
            } else if opt == "--detail" && app == AppId::Store {
                let value = match inline {
                    Some(v) => v,
                    None => it.next().cloned().ok_or("--detail needs <source>:<id>")?,
                };
                if out.detail.is_some() {
                    return Err("--detail given twice".into());
                }
                out.detail = Some(detail_of(&value)?);
            } else if opt == "--page" {
                if app != AppId::Settings {
                    return Err("--page is only for settings".into());
                }
                let value = match inline {
                    Some(v) => v,
                    None => it.next().cloned().ok_or("--page needs a page id")?,
                };
                if out.page.is_some() {
                    return Err("--page given twice".into());
                }
                out.page = Some(page_of(&value).ok_or_else(|| format!("no page '{value}'"))?);
            } else if a.starts_with('-') {
                return Err(format!("unknown argument '{a}'"));
            } else if a.is_empty() || a.contains('\0') {
                return Err("empty file or address".into());
            } else if app == AppId::Store {
                return Err("the store takes only --detail".into());
            } else if app == AppId::MadeApp {
                if out.made.is_some() || !valid_made_id(a) {
                    return Err("made needs exactly one app id".into());
                }
                out.made = Some(a.clone());
            } else {
                out.targets.push(a.clone());
            }
        }
        if app == AppId::MadeApp && out.made.is_none() {
            return Err("made needs an app id".into());
        }
        if app == AppId::Settings && !out.targets.is_empty() {
            return Err("settings takes no files".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> Result<Args, String> {
        Args::parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_four_apps() {
        for (word, app) in [
            ("calculator", AppId::Calculator),
            ("notes", AppId::Notes),
            ("files", AppId::Files),
            ("viewer", AppId::Viewer),
        ] {
            let a = p(&[word]).unwrap();
            assert_eq!(a.app, app);
            assert_eq!(a.place, None);
            assert!(a.targets.is_empty());
        }
    }

    #[test]
    fn nothing_else_is_an_app() {
        for bad in [
            &[][..],
            &["evil"][..],
            &["Calculator"][..],
            &["calculator "][..],
            &[""][..],
            &["--place", "home"][..],
            &["-e", "ls"][..],
            &["terminal"][..],
        ] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn place_and_files() {
        let a = p(&["files", "--place", "recent"]).unwrap();
        assert_eq!(a.place, Some(Place::Recent));
        let a = p(&[
            "files",
            "--place=bin",
            "/tmp/a.txt",
            "file:///tmp/b",
            "https://x/y",
        ])
        .unwrap();
        assert_eq!(a.place, Some(Place::Bin));
        assert_eq!(a.targets, ["/tmp/a.txt", "file:///tmp/b", "https://x/y"]);
        assert_eq!(p(&["viewer", "x.pdf"]).unwrap().targets, ["x.pdf"]);
    }

    #[test]
    fn bad_places_and_options_are_refused() {
        for bad in [
            &["files", "--place"][..],
            &["files", "--place", "desktop"][..],
            &["files", "--place="][..],
            &["files", "--place", "home", "--place", "bin"][..],
            &["files", "--command=ls"][..],
            &["files", "-e", "ls"][..],
            &["files", "--"][..],
            &["files", ""][..],
        ] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }
}
