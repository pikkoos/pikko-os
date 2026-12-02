//! The command bar's keyboard safety and its file searches: Esc always
//! closes the bar from the host's side (a hung page can't keep the
//! keyboard), except that a page with its Actions menu open gets a short
//! moment to close the menu itself; and at most one search reads files at
//! a time, newer queries replacing the one waiting.

use std::time::Duration;

use pikko_shell_core::cmdbar::{ESC_GRACE, Escape, OneSearch, Turn, on_escape};

#[test]
fn esc_closes_the_bar_unless_the_page_has_a_menu_open() {
    assert_eq!(on_escape(false), Escape::CloseNow);
    assert_eq!(on_escape(true), Escape::PageFirst);
    // Long enough for a working page to answer (a key and one bridge
    // message), short enough that Esc still feels like it works.
    assert_eq!(ESC_GRACE, Duration::from_millis(300));
}

#[test]
fn one_file_search_at_a_time_newer_queries_replace_the_waiting_one() {
    let mut s = OneSearch::default();
    assert!(!s.is_running());
    assert_eq!(s.request(1), Turn::Run);
    assert!(s.is_running());
    // Typing fast: each new query replaces the one waiting, which is dropped.
    assert_eq!(s.request(2), Turn::Wait { dropped: None });
    assert_eq!(s.request(3), Turn::Wait { dropped: Some(2) });
    assert_eq!(s.request(4), Turn::Wait { dropped: Some(3) });
    // The running one ends: only the newest runs next.
    assert_eq!(s.done(), Some(4));
    assert!(s.is_running());
    assert_eq!(s.done(), None);
    assert!(!s.is_running());
    // Idle again: the next one runs at once.
    assert_eq!(s.request(5), Turn::Run);
    assert_eq!(s.done(), None);
}
