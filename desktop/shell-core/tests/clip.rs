//! The clipboard history (design 9.2.8): 50 items in memory, pinned text
//! saved, and nothing a password manager marks secret is ever read.

use std::cell::Cell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use pikko_bridge::ClipKind;
use pikko_shell_core::clip::{
    CAP, ClipError, Content, History, MAX_IMAGE, MAX_TEXT, PASSWORD_HINT, matching, read_cap, view,
};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pikko-clip-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn mimes(list: &[&str]) -> Vec<String> {
    list.iter().map(|m| (*m).to_owned()).collect()
}

const TEXT: [&str; 2] = ["text/plain;charset=utf-8", "text/plain"];

/// Offers `text` the way most apps do.
fn copy(h: &mut History, text: &str) -> bool {
    h.offer(&mimes(&TEXT), |_| Some(text.as_bytes().to_vec()))
}

fn texts(h: &History) -> Vec<String> {
    h.items()
        .iter()
        .map(|i| match &*i.content {
            Content::Text(t) => t.clone(),
            Content::Image { .. } => "<image>".to_owned(),
        })
        .collect()
}

/// A PNG header (signature and IHDR) for a `w` × `h` image, padded to `len`.
fn png(w: u32, h: u32, len: usize) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0]);
    v.resize(len.max(v.len()), 0);
    v
}

#[test]
fn password_manager_hint_never_stored() {
    let mut h = History::in_memory();
    let read = Cell::new(0);
    // KeePassXC and friends offer the text and the hint together.
    let offered = mimes(&["text/plain;charset=utf-8", "text/plain", PASSWORD_HINT]);
    let stored = h.offer(&offered, |_| {
        read.set(read.get() + 1);
        Some(b"hunter2".to_vec())
    });
    assert!(!stored);
    assert_eq!(read.get(), 0, "the secret was read");
    assert!(h.items().is_empty());
    // Wherever the hint is in the list, and alone.
    for offered in [
        mimes(&[PASSWORD_HINT, "text/plain"]),
        mimes(&["image/png", PASSWORD_HINT]),
        mimes(&[PASSWORD_HINT]),
    ] {
        assert!(!h.offer(&offered, |_| {
            read.set(read.get() + 1);
            Some(b"hunter2".to_vec())
        }));
    }
    assert_eq!(read.get(), 0, "the secret was read");
    assert!(h.items().is_empty());
    assert_eq!(PASSWORD_HINT, "x-kde-passwordManagerHint");
}

#[test]
fn cap_50_drops_oldest_unpinned() {
    assert_eq!(CAP, 50);
    let mut h = History::in_memory();
    for n in 1..=50 {
        assert!(copy(&mut h, &format!("item {n}")));
    }
    assert_eq!(h.items().len(), 50);
    // The oldest is pinned: it stays; the oldest unpinned one goes instead.
    let oldest = h.items().last().unwrap().id;
    h.pin(oldest, true).unwrap();
    assert!(copy(&mut h, "item 51"));
    let t = texts(&h);
    assert_eq!(t.len(), 50);
    assert_eq!(t[0], "item 51", "newest first");
    assert!(t.contains(&"item 1".to_owned()), "the pinned one stays");
    assert!(
        !t.contains(&"item 2".to_owned()),
        "the oldest unpinned one goes"
    );
    assert!(t.contains(&"item 3".to_owned()));
    // And again: item 3 goes next.
    assert!(copy(&mut h, "item 52"));
    let t = texts(&h);
    assert_eq!(t.len(), 50);
    assert!(!t.contains(&"item 3".to_owned()));
    assert!(t.contains(&"item 1".to_owned()));
}

#[test]
fn pins_survive_reload_unpinned_do_not() {
    let dir = scratch("reload");
    // The folder doesn't exist yet: it is made private (0700).
    let path = dir.join("share/pikko/clipboard-pins.json");
    let mut h = History::load(&path);
    assert!(h.items().is_empty());
    assert!(copy(&mut h, "keep me\nsecond line"));
    assert!(copy(&mut h, "just this once"));
    let keep = h.items()[1].id;
    h.pin(keep, true).unwrap();
    assert!(h.get(keep).unwrap().pinned);
    let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600, "the pins file is private");
    assert_eq!(mode(path.parent().unwrap()), 0o700, "its folder is private");
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("keep me"));
    assert!(
        !saved.contains("just this once"),
        "unpinned items stay in memory"
    );

    let again = History::load(&path);
    assert_eq!(texts(&again), ["keep me\nsecond line"]);
    assert!(again.items()[0].pinned);

    // Unpinned: gone from the file (and so from the next session).
    let mut again = again;
    let id = again.items()[0].id;
    again.pin(id, false).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains("keep me"));
    assert!(History::load(&path).items().is_empty());

    // A pinned image is kept for this session only (pins are text).
    let mut h = History::load(&path);
    assert!(h.offer(&mimes(&["image/png"]), |_| Some(png(640, 480, 2000))));
    let img = h.items()[0].id;
    h.pin(img, true).unwrap();
    assert!(History::load(&path).items().is_empty());

    // A damaged file counts as no pins.
    fs::write(&path, "{not json").unwrap();
    assert!(History::load(&path).items().is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn text_and_images_within_their_limits() {
    let mut h = History::in_memory();
    assert_eq!(MAX_TEXT, 64 * 1024);
    assert_eq!(MAX_IMAGE, 2 * 1024 * 1024);
    assert!(!copy(&mut h, &"x".repeat(MAX_TEXT + 1)), "over 64 KB");
    assert!(copy(&mut h, &"y".repeat(MAX_TEXT)), "64 KB exactly");
    // Blank text and invalid UTF-8 aren't kept.
    assert!(!copy(&mut h, "  \n\t "));
    assert!(!h.offer(&mimes(&TEXT), |_| Some(vec![0xff, 0xfe, b'a'])));
    // The reader is asked for a text type first, and asked to read no more
    // than one byte over the limit.
    let asked = std::cell::RefCell::new(Vec::new());
    assert!(h.offer(
        &mimes(&["image/png", "text/html", "text/plain;charset=utf-8"]),
        |m| {
            asked.borrow_mut().push(m.to_owned());
            Some(b"caption".to_vec())
        }
    ));
    assert_eq!(*asked.borrow(), ["text/plain;charset=utf-8"]);
    assert_eq!(read_cap("text/plain"), MAX_TEXT + 1);
    assert_eq!(read_cap("image/png"), MAX_IMAGE + 1);
    // Images: PNG only, at most 2 MB, with its size read from the header.
    assert!(h.offer(&mimes(&["image/png"]), |_| Some(png(640, 480, 5000))));
    match &*h.items()[0].content {
        Content::Image { width, height, png } => {
            assert_eq!((*width, *height, png.len()), (640, 480, 5000));
        }
        other => panic!("{other:?}"),
    }
    assert!(!h.offer(&mimes(&["image/png"]), |_| Some(png(10, 10, MAX_IMAGE + 1))));
    assert!(!h.offer(&mimes(&["image/png"]), |_| Some(b"GIF89a....".to_vec())));
    // Nothing it can keep (no text, no PNG): nothing is read.
    assert!(!h.offer(&mimes(&["text/html", "image/jpeg"]), |_| panic!("read")));
    // A reader that fails keeps nothing.
    assert!(!h.offer(&mimes(&TEXT), |_| None));
}

#[test]
fn the_same_text_again_moves_to_the_top() {
    let mut h = History::in_memory();
    copy(&mut h, "a");
    copy(&mut h, "b");
    let a = h.items()[1].id;
    h.pin(a, true).unwrap();
    copy(&mut h, "a");
    assert_eq!(texts(&h), ["a", "b"]);
    // Same item: its id and pin stay.
    assert_eq!(h.items()[0].id, a);
    assert!(h.items()[0].pinned);
    // Copied back from the bar: to the top as well.
    let b = h.items()[1].id;
    assert!(h.promote(b).is_some());
    assert_eq!(texts(&h), ["b", "a"]);
    assert!(h.promote(999).is_none());
    assert_eq!(h.pin(999, true), Err(ClipError::Gone));
}

#[test]
fn matching_puts_pins_first_and_views_are_plain() {
    let mut h = History::in_memory();
    copy(&mut h, "Meeting at 10");
    copy(&mut h, "<b>bold</b>\u{202e}evil\nline two");
    copy(&mut h, "grocery list");
    let meeting = h.items()[2].id;
    h.pin(meeting, true).unwrap();
    let all: Vec<_> = matching(h.items(), "").iter().map(|i| i.id).collect();
    assert_eq!(all[0], meeting, "pinned first");
    assert_eq!(all.len(), 3);
    let found: Vec<_> = matching(h.items(), "MEET").iter().map(|i| i.id).collect();
    assert_eq!(found, [meeting]);
    assert!(matching(h.items(), "nothing like it").is_empty());

    let hostile = h
        .items()
        .iter()
        .find(|i| i.id != meeting && view(i).title.contains("bold"))
        .unwrap();
    let v = view(hostile);
    assert_eq!(v.kind, ClipKind::Text);
    // Shown as text: markup stays as characters, control and bidi go.
    assert_eq!(v.title, "<b>bold</b>evil");
    assert_eq!(v.body, "<b>bold</b>evil\nline two");
    assert_eq!(v.detail, "2 lines");
    assert!(!v.pinned);
    let v = view(&h.items()[0]);
    assert_eq!(v.detail, "12 characters");

    let mut h = History::in_memory();
    h.offer(&mimes(&["image/png"]), |_| Some(png(640, 480, 100)));
    let v = view(&h.items()[0]);
    assert_eq!(v.kind, ClipKind::Image);
    assert_eq!(
        (v.title.as_str(), v.detail.as_str(), v.body.as_str()),
        ("Image", "640 × 480", "")
    );
    // Images match no text.
    assert!(matching(h.items(), "image").is_empty());
}
