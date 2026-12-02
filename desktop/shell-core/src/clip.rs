//! The clipboard history behind the command bar's Clipboard mode (design
//! 9.2.8): the last [`CAP`] things copied, newest first, in memory only;
//! pinned text is also saved (`~/.local/share/pikko/clipboard-pins.json`,
//! readable by the user alone) so it comes back next session.
//!
//! Privacy:
//! - anything offered with the password managers' hint
//!   ([`PASSWORD_HINT`]) is never read, so it never enters the history;
//! - the contents never go to agentd, a log or the network: the shell shows
//!   them in the command bar as plain text ([`view`]), and puts them back
//!   on the clipboard when asked;
//! - images are kept as the PNG bytes copied, at most [`MAX_IMAGE`]; the
//!   page is told only their size, never given the image or a file.
//!
//! The shell's Wayland worker (`pikko-shell`'s `wl::clip`) watches the
//! selection and hands each new one to [`History::offer`] with the types
//! offered and a reader; the reader is called at most once, and only for a
//! type this history keeps.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pikko_bridge::{ClipKind, ClipView};
use serde::{Deserialize, Serialize};

use crate::dock::card_text;
use crate::menubar::plain_text;

/// How many items the history keeps (pinned ones included).
pub const CAP: usize = 50;
/// The most text kept from one copy, in bytes.
pub const MAX_TEXT: usize = 64 * 1024;
/// The largest image kept, in bytes of PNG.
pub const MAX_IMAGE: usize = 2 * 1024 * 1024;
/// All images kept together, in bytes (ruling P20): a new image that would
/// go over it drops the oldest unpinned images first, and isn't kept if it
/// still doesn't fit. Text isn't counted. Images are never written to disk.
pub const IMAGE_BUDGET: usize = 16 * 1024 * 1024;
/// Offered by password managers (KeePassXC, KDE's, and others) with a
/// secret: the selection is never read, so the secret is never kept.
pub const PASSWORD_HINT: &str = "x-kde-passwordManagerHint";
/// The image type kept.
pub const PNG: &str = "image/png";
/// The text types read, best first; the same ones are offered when an item
/// is put back on the clipboard.
pub const TEXT_MIMES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
/// The pins file, under `$XDG_DATA_HOME` (`~/.local/share`).
pub const PINS_FILE: &str = "pikko/clipboard-pins.json";
/// How much of an item's text the command bar shows: one line in the list,
/// the start of the text in the detail pane (graphemes).
pub const MAX_TITLE: usize = 120;
pub const MAX_BODY: usize = 1000;

/// An item's id: the history's own counter (a `u32`, ruling P19), valid
/// while the item is in the history. It never repeats an id in use.
pub type ClipId = u32;

/// What was copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Text(String),
    Image {
        png: Vec<u8>,
        width: u32,
        height: u32,
    },
}

impl Content {
    /// The bytes to hand out for a request of `mime` (`None`: not offered).
    pub fn bytes_for(&self, mime: &str) -> Option<&[u8]> {
        match self {
            Content::Text(t) if TEXT_MIMES.contains(&mime) => Some(t.as_bytes()),
            Content::Image { png, .. } if mime == PNG => Some(png),
            _ => None,
        }
    }

    /// The types this content is offered as when put on the clipboard.
    pub fn mimes(&self) -> &'static [&'static str] {
        match self {
            Content::Text(_) => &TEXT_MIMES,
            Content::Image { .. } => &[PNG],
        }
    }
}

/// One item. `content` is shared (the shell hands the list to the main
/// loop without copying it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: ClipId,
    pub content: Arc<Content>,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipError {
    /// No item has that id (it was dropped, or never was).
    Gone,
    /// The pin is set, but the pins file couldn't be written.
    NotSaved,
}

impl ClipError {
    pub fn words(&self) -> &'static str {
        match self {
            ClipError::Gone => "That item is no longer in the clipboard history.",
            ClipError::NotSaved => "Pikko couldn't save your pinned items.",
        }
    }
}

/// The clipboard history: newest first.
#[derive(Debug, Default)]
pub struct History {
    items: Vec<Item>,
    last_id: ClipId,
    /// Where pins are saved; `None`: nowhere (memory only).
    pins: Option<PathBuf>,
}

/// The pins file: pinned text, newest first.
#[derive(Serialize, Deserialize)]
struct PinsFile {
    pins: Vec<String>,
}

impl History {
    /// An empty history that saves nothing.
    pub fn in_memory() -> History {
        History::default()
    }

    /// The history at the start of a session: the pins saved at `pins`
    /// (none if the file is missing or damaged), which later pins update.
    pub fn load(pins: impl AsRef<Path>) -> History {
        let path = pins.as_ref().to_path_buf();
        let saved: Vec<String> = read_capped(&path, CAP * (MAX_TEXT + 8) + 64)
            .and_then(|b| serde_json::from_slice::<PinsFile>(&b).ok())
            .map(|f| f.pins)
            .unwrap_or_default();
        let mut h = History {
            pins: Some(path),
            ..History::default()
        };
        for text in saved
            .into_iter()
            .filter(|t| t.len() <= MAX_TEXT && !t.trim().is_empty())
            .take(CAP)
        {
            if h.items
                .iter()
                .any(|i| *i.content == Content::Text(text.clone()))
            {
                continue;
            }
            let id = h.next_id();
            h.items.push(Item {
                id,
                content: Arc::new(Content::Text(text)),
                pinned: true,
            });
        }
        h
    }

    /// The one type to read from a selection offered as `mimes`, or `None`
    /// to read nothing: a password manager marked it secret, or it offers
    /// no type kept here. Text comes first ([`TEXT_MIMES`]), then PNG.
    pub fn wants(&self, mimes: &[String]) -> Option<&'static str> {
        if mimes.iter().any(|m| m == PASSWORD_HINT) {
            return None;
        }
        TEXT_MIMES
            .iter()
            .find(|t| mimes.iter().any(|m| m == *t))
            .copied()
            .or_else(|| mimes.iter().any(|m| m == PNG).then_some(PNG))
    }

    /// A new selection was offered as `mimes`. Returns whether the history
    /// changed. Nothing is read when a password manager marked it secret,
    /// nor when it offers no type kept here; otherwise `read` is called
    /// once, with the best type, and should return at most
    /// [`read_cap`]`(mime)` bytes (`None`: it couldn't be read).
    pub fn offer(&mut self, mimes: &[String], read: impl FnOnce(&str) -> Option<Vec<u8>>) -> bool {
        let Some(mime) = self.wants(mimes) else {
            return false;
        };
        let Some(bytes) = read(mime) else {
            return false;
        };
        let content = if mime == PNG {
            if bytes.len() > MAX_IMAGE {
                return false;
            }
            let Some((width, height)) = png_size(&bytes) else {
                return false;
            };
            Content::Image {
                png: bytes,
                width,
                height,
            }
        } else {
            if bytes.len() > MAX_TEXT {
                return false;
            }
            let Ok(text) = String::from_utf8(bytes) else {
                return false;
            };
            if text.trim().is_empty() {
                return false;
            }
            Content::Text(text)
        };
        self.add(content)
    }

    /// `content` goes to the top: the item already holding it moves there
    /// (its id and pin kept), else a new item; then the oldest unpinned
    /// items go until at most [`CAP`] are left. A new image first makes room
    /// within [`IMAGE_BUDGET`] (false: even with every unpinned image gone
    /// it wouldn't fit, and nothing changes).
    fn add(&mut self, content: Content) -> bool {
        if let Some(i) = self.items.iter().position(|i| *i.content == content) {
            let item = self.items.remove(i);
            self.items.insert(0, item);
            return true;
        }
        if let Content::Image { png, .. } = &content
            && !self.room_for_image(png.len())
        {
            return false;
        }
        let id = self.next_id();
        self.items.insert(
            0,
            Item {
                id,
                content: Arc::new(content),
                pinned: false,
            },
        );
        while self.items.len() > CAP {
            match self.items.iter().rposition(|i| !i.pinned) {
                Some(i) => {
                    self.items.remove(i);
                }
                None => break,
            }
        }
        true
    }

    /// Drops the oldest unpinned images until `len` more bytes of image fit
    /// in [`IMAGE_BUDGET`]; false when they can't (pinned images fill it).
    fn room_for_image(&mut self, len: usize) -> bool {
        let image_len = |i: &Item| match &*i.content {
            Content::Image { png, .. } => png.len(),
            Content::Text(_) => 0,
        };
        // Pinned images alone leave no room: nothing is dropped for it.
        let pinned: usize = self.items.iter().filter(|i| i.pinned).map(image_len).sum();
        if pinned + len > IMAGE_BUDGET {
            return false;
        }
        let mut used: usize = self.items.iter().map(image_len).sum();
        while used + len > IMAGE_BUDGET {
            let oldest = self
                .items
                .iter()
                .rposition(|i| !i.pinned && image_len(i) > 0);
            match oldest {
                Some(i) => used -= image_len(&self.items.remove(i)),
                None => return false,
            }
        }
        true
    }

    fn next_id(&mut self) -> ClipId {
        loop {
            self.last_id = self.last_id.wrapping_add(1);
            if self.last_id != 0 && !self.items.iter().any(|i| i.id == self.last_id) {
                return self.last_id;
            }
        }
    }

    /// Pins or unpins item `id`, and saves the pinned text.
    pub fn pin(&mut self, id: ClipId, on: bool) -> Result<(), ClipError> {
        let item = self
            .items
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or(ClipError::Gone)?;
        if item.pinned == on {
            return Ok(());
        }
        item.pinned = on;
        self.save_pins()
    }

    fn save_pins(&self) -> Result<(), ClipError> {
        let Some(path) = &self.pins else {
            return Ok(());
        };
        let pins = PinsFile {
            pins: self
                .items
                .iter()
                .filter(|i| i.pinned)
                .filter_map(|i| match &*i.content {
                    Content::Text(t) => Some(t.clone()),
                    Content::Image { .. } => None,
                })
                .collect(),
        };
        let json = serde_json::to_vec(&pins).map_err(|_| ClipError::NotSaved)?;
        write_private(path, &json).map_err(|_| ClipError::NotSaved)
    }

    /// Item `id` was put back on the clipboard: it moves to the top. Its
    /// content, or `None` when no item has that id.
    pub fn promote(&mut self, id: ClipId) -> Option<Arc<Content>> {
        let i = self.items.iter().position(|i| i.id == id)?;
        let item = self.items.remove(i);
        let content = item.content.clone();
        self.items.insert(0, item);
        Some(content)
    }

    pub fn get(&self, id: ClipId) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Every item, newest first.
    pub fn items(&self) -> &[Item] {
        &self.items
    }
}

/// How many bytes to read at most for `mime`: one more than is kept, so an
/// over-long copy is seen as such without reading all of it.
pub fn read_cap(mime: &str) -> usize {
    if mime == PNG {
        MAX_IMAGE + 1
    } else {
        MAX_TEXT + 1
    }
}

/// A PNG's width and height, from its signature and IHDR chunk.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

/// The items whose text contains `query` (any case), pinned ones first,
/// then newest first; every item when `query` is blank.
pub fn matching<'a>(items: &'a [Item], query: &str) -> Vec<&'a Item> {
    let q = query.trim().to_lowercase();
    let hit = |i: &Item| {
        q.is_empty()
            || match &*i.content {
                Content::Text(t) => t.to_lowercase().contains(&q),
                Content::Image { .. } => false,
            }
    };
    let pinned = items.iter().filter(|i| i.pinned && hit(i));
    let rest = items.iter().filter(|i| !i.pinned && hit(i));
    pinned.chain(rest).collect()
}

/// An item as the command bar shows it: plain text only.
pub fn view(item: &Item) -> ClipView {
    match &*item.content {
        Content::Text(t) => {
            let first = t.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
            let lines = t.trim_end().lines().count();
            let detail = if lines > 1 {
                format!("{lines} lines")
            } else {
                let n = t.trim().chars().count();
                format!("{n} character{}", if n == 1 { "" } else { "s" })
            };
            ClipView {
                id: item.id,
                kind: ClipKind::Text,
                title: plain_text(first, MAX_TITLE),
                body: card_text(t, MAX_BODY),
                detail,
                pinned: item.pinned,
            }
        }
        Content::Image { width, height, .. } => ClipView {
            id: item.id,
            kind: ClipKind::Image,
            title: "Image".to_owned(),
            body: String::new(),
            detail: format!("{width} × {height}"),
            pinned: item.pinned,
        },
    }
}

/// The file at `path` if it is at most `max` bytes.
pub(crate) fn read_capped(path: &Path, max: usize) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > max as u64 {
        return None;
    }
    fs::read(path).ok()
}

/// Writes `bytes` to `path` for the user alone: the file is replaced
/// atomically and is mode 0600; its folder, when missing, is made 0700.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    if !dir.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        // Whatever the umask: private.
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.tmp"));
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.set_permissions(fs::Permissions::from_mode(0o600))?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}
