//! The command bar's keyboard safety and its file searches (design 9.2.8;
//! Task 13's ruling I5: no page-only release, a hung web process never
//! keeps the keyboard).
//!
//! The bar holds the keyboard exclusively, so the host sees Esc first and
//! closes the bar itself ([`on_escape`]), unless the page has said its
//! Actions menu is open: then Esc goes to the page, which closes the menu,
//! and the host closes the bar anyway if the page hasn't said the menu is
//! closed within [`ESC_GRACE`].
//!
//! At most one search reads files (recent files, the name search) at a
//! time ([`OneSearch`]): a query typed meanwhile waits, and a newer one
//! replaces it, so fast typing never piles work up on GIO's blocking pool.

use std::time::Duration;

/// How long a page with its Actions menu open has to close the menu on Esc
/// before the host closes the bar itself. A working page answers in a few
/// milliseconds (one key event, one bridge message), tens under load;
/// 300 ms is ample for that and still short enough that Esc feels
/// immediate on a hung page.
pub const ESC_GRACE: Duration = Duration::from_millis(300);

/// What the host does with Esc while the bar is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    /// Close the bar now (the page never sees this Esc).
    CloseNow,
    /// Let the page close its menu; close the bar after [`ESC_GRACE`] if
    /// the page doesn't say the menu closed.
    PageFirst,
}

/// Esc, given whether the page last said its Actions menu is open.
pub fn on_escape(menu_open: bool) -> Escape {
    if menu_open {
        Escape::PageFirst
    } else {
        Escape::CloseNow
    }
}

/// What a search should do about reading files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Nothing else is reading: read now (then call [`OneSearch::done`]).
    Run,
    /// Another search is reading: wait. `dropped` is the search that was
    /// waiting before and is now replaced (it reads nothing).
    Wait { dropped: Option<u32> },
}

/// One file search at a time; of those that wait, only the newest.
#[derive(Debug, Default)]
pub struct OneSearch {
    running: bool,
    waiting: Option<u32>,
}

impl OneSearch {
    /// Search `id` wants to read files.
    pub fn request(&mut self, id: u32) -> Turn {
        if !self.running {
            self.running = true;
            return Turn::Run;
        }
        Turn::Wait {
            dropped: self.waiting.replace(id),
        }
    }

    /// The reading search finished: the waiting one, if any, runs next
    /// (and is now the one reading).
    pub fn done(&mut self) -> Option<u32> {
        let next = self.waiting.take();
        self.running = next.is_some();
        next
    }

    pub fn is_running(&self) -> bool {
        self.running
    }
}
