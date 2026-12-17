//! Site permissions (Task 45d): the camera, the microphone, the location and
//! notifications. A site's request is answered from what the person
//! remembered for that exact site; otherwise the chrome's permission bar
//! asks ("<site> wants to know your location.", "Allow", "Don't allow",
//! "Remember for this site"). The site is the tab's own address, never a
//! word from the page. Any other request (pointer lock, clipboard, media
//! keys, device lists, storage access, XR) is refused.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use pikko_app_bridge::PermissionAsk;
use pikko_browser_core::Origin;
use pikko_browser_core::permissions::{Permission, Permissions, question};
use webkit6::prelude::*;
use webkit6::{
    GeolocationPermissionRequest, NotificationPermissionRequest, PermissionRequest,
    PermissionState, PermissionStateQuery, UserMediaPermissionRequest,
};

use crate::window::Browser;

/// A request waiting for the person's answer.
struct Waiting {
    request: PermissionRequest,
    origin: Origin,
    asked: Vec<Permission>,
}

pub struct SitePermissions {
    store: Option<Permissions>,
    waiting: RefCell<VecDeque<Waiting>>,
}

impl SitePermissions {
    pub fn open(sites: &Path) -> SitePermissions {
        let store = Permissions::open(sites)
            .inspect_err(|e| glib::g_warning!("pikko-browser", "site permissions: {e}"))
            .ok();
        SitePermissions {
            store,
            waiting: RefCell::new(VecDeque::new()),
        }
    }

    /// The question the permission bar shows now.
    pub fn ask(&self) -> Option<PermissionAsk> {
        self.waiting.borrow().front().map(|w| PermissionAsk {
            text: question(&w.origin, &w.asked),
        })
    }

    /// What was remembered for all of `asked`: allowed only if every one
    /// was, refused if any was, `None` when the person must be asked.
    fn remembered(&self, origin: &Origin, asked: &[Permission]) -> Option<bool> {
        let store = self.store.as_ref()?;
        let answers: Vec<Option<bool>> = asked.iter().map(|p| store.get(origin, *p)).collect();
        if answers.contains(&Some(false)) {
            Some(false)
        } else if answers.iter().all(|a| *a == Some(true)) {
            Some(true)
        } else {
            None
        }
    }
}

/// What a request asks for; `None` for the kinds the browser always refuses.
fn asked_for(request: &PermissionRequest) -> Option<Vec<Permission>> {
    if request
        .downcast_ref::<GeolocationPermissionRequest>()
        .is_some()
    {
        return Some(vec![Permission::Location]);
    }
    if request
        .downcast_ref::<NotificationPermissionRequest>()
        .is_some()
    {
        return Some(vec![Permission::Notifications]);
    }
    if let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() {
        let mut v = Vec::new();
        if media.is_for_video_device() {
            v.push(Permission::Camera);
        }
        if media.is_for_audio_device() {
            v.push(Permission::Microphone);
        }
        return (!v.is_empty()).then_some(v);
    }
    None
}

fn permission_named(name: &str) -> Option<Permission> {
    match name {
        "geolocation" => Some(Permission::Location),
        "notifications" => Some(Permission::Notifications),
        "camera" => Some(Permission::Camera),
        "microphone" => Some(Permission::Microphone),
        _ => None,
    }
}

pub fn attach(b: &Rc<Browser>) {
    let weak = Rc::downgrade(b);
    b.page().connect_permission_request(move |view, request| {
        let Some(b) = weak.upgrade() else {
            request.deny();
            return true;
        };
        let origin = view.uri().and_then(|u| Origin::from_url(&u));
        let (Some(origin), Some(asked)) = (origin, asked_for(request)) else {
            request.deny();
            return true;
        };
        match b.permissions.remembered(&origin, &asked) {
            Some(true) => request.allow(),
            Some(false) => request.deny(),
            None => {
                b.permissions.waiting.borrow_mut().push_back(Waiting {
                    request: request.clone(),
                    origin,
                    asked,
                });
                b.emit_state();
            }
        }
        true
    });

    // `navigator.permissions.query()`: what was remembered, else "prompt".
    let weak = Rc::downgrade(b);
    b.page()
        .connect_query_permission_state(move |_, query: &PermissionStateQuery| {
            let (Some(b), Some(p)) = (
                weak.upgrade(),
                query.name().and_then(|n| permission_named(&n)),
            ) else {
                return false;
            };
            let origin = query.security_origin().and_then(|s| {
                let scheme = s.protocol()?;
                let host = s.host()?;
                let url = match s.port() {
                    0 => format!("{scheme}://{host}/"),
                    port => format!("{scheme}://{host}:{port}/"),
                };
                Origin::from_url(&url)
            });
            let state = match origin.and_then(|o| b.permissions.remembered(&o, &[p])) {
                Some(true) => PermissionState::Granted,
                Some(false) => PermissionState::Denied,
                None => PermissionState::Prompt,
            };
            query.finish(state);
            true
        });
}

/// The person answered the question the bar shows.
pub fn answer(b: &Rc<Browser>, allow: bool, remember: bool) {
    let Some(w) = b.permissions.waiting.borrow_mut().pop_front() else {
        return;
    };
    if allow {
        w.request.allow();
    } else {
        w.request.deny();
    }
    if remember && let Some(store) = &b.permissions.store {
        for p in &w.asked {
            if let Err(e) = store.set(&w.origin, *p, allow) {
                glib::g_warning!("pikko-browser", "permission not kept: {e}");
            }
        }
    }
    b.emit_state();
}

/// The tab moved on: every question still waiting is refused.
pub fn page_left(b: &Rc<Browser>) {
    let gone: Vec<Waiting> = b.permissions.waiting.borrow_mut().drain(..).collect();
    for w in gone {
        w.request.deny();
    }
}
