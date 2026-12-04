//! What the shell integration's events turn into: prompt marks, the gutter
//! (a failed command's exit code, a long command's duration), jumping between
//! prompts, "Copy last output", the long-command notice and the footer.
//!
//! Events come from the FIFO (`integration.rs`). For each Prompt, Command and
//! Done the cursor row is read once the screen has caught up, then turned into
//! an absolute line with the vertical adjustment.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{gio, glib};
use pikko_apps_core::term::events::ShellEvent;
use pikko_apps_core::term::marks::{MAX_MARKS, PromptMarks, should_notify};
use vte4::prelude::*;

use crate::pane::Pane;

const GUTTER_WIDTH: i32 = 84;
/// A Command or Done row is read at the next screen change, or this long after.
const QUICK: Duration = Duration::from_millis(15);
/// A Prompt row is read once the screen has been quiet this long, so a
/// multi-line prompt has finished printing and the cursor is on its last line.
const SETTLE: Duration = Duration::from_millis(30);
/// Shown in the gutter next to the exit code only above this.
const SHOW_DURATION_MS: u64 = 1000;
const NOTE_SECONDS: u32 = 6;
pub const NO_MARKS_NOTE: &str = "Prompt marks and the danger check on Enter aren't available for this shell.";
const FIRST_WORD_MAX: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Idle,
    AtPrompt,
    Running,
}

#[derive(Clone, Debug)]
pub struct Record {
    pub prompt: i64,
    pub prompt_col: i64,
    pub cmd_line: Option<i64>,
    pub exit: Option<i32>,
    pub millis: u64,
    pub done_line: Option<i64>,
    pub done_col: i64,
    /// The command's first word, read off the screen (never sent by the shell).
    pub first_word: String,
}

struct Pending {
    ev: ShellEvent,
    arrived: Instant,
}

pub struct MarkState {
    pub marks: RefCell<PromptMarks>,
    pub records: RefCell<Vec<Record>>,
    pub phase: Cell<Phase>,
    pub commands_run: Cell<u32>,
    pub last_line: RefCell<String>,
    pub last_truncated: Cell<bool>,
    /// True once the shell has really reported a prompt.
    pub active: Cell<bool>,
    pub shell_cwd: RefCell<Option<String>>,
    pub gutter: gtk4::DrawingArea,
    pub footer: gtk4::Box,
    note: gtk4::Label,
    copy_button: gtk4::Button,
    note_gen: Cell<u32>,
    pending: RefCell<VecDeque<Pending>>,
    last_change: Cell<Instant>,
    timer_running: Cell<bool>,
}

impl MarkState {
    pub fn new() -> MarkState {
        let gutter = gtk4::DrawingArea::new();
        gutter.set_content_width(GUTTER_WIDTH);
        gutter.set_vexpand(true);
        gutter.set_can_target(false);
        gutter.set_visible(false);

        let note = gtk4::Label::new(None);
        note.set_xalign(0.0);
        note.set_hexpand(true);
        note.set_wrap(true);
        note.add_css_class("dim-label");
        note.set_visible(false);
        let copy_button = gtk4::Button::with_label("Copy last output");
        copy_button.add_css_class("flat");
        copy_button.set_tooltip_text(Some("Copy last output (Ctrl+Shift+Y)"));
        copy_button.set_visible(false);
        let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        footer.set_margin_start(6);
        footer.set_margin_end(6);
        footer.append(&note);
        footer.append(&copy_button);
        footer.set_visible(false);

        MarkState {
            marks: RefCell::new(PromptMarks::new()),
            records: RefCell::new(Vec::new()),
            phase: Cell::new(Phase::Idle),
            commands_run: Cell::new(0),
            last_line: RefCell::new(String::new()),
            last_truncated: Cell::new(false),
            active: Cell::new(false),
            shell_cwd: RefCell::new(None),
            gutter,
            footer,
            note,
            copy_button,
            note_gen: Cell::new(0),
            pending: RefCell::new(VecDeque::new()),
            last_change: Cell::new(Instant::now()),
            timer_running: Cell::new(false),
        }
    }
}

impl Default for MarkState {
    fn default() -> Self {
        Self::new()
    }
}

fn duration_text(ms: u64) -> String {
    let s = ms / 1000;
    if s < 10 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    }
}

fn notify_threshold_ms() -> u64 {
    #[cfg(feature = "test-hooks")]
    if let Some(s) = std::env::var("PIKKO_NOTIFY_AFTER_S")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return s.saturating_mul(1000);
    }
    10_000
}

impl Pane {
    /// Wires the gutter, the copy button and the screen watcher. Called once
    /// from `Pane::new`, with the integration decided.
    pub fn wire_marks(self: &Rc<Self>, integration: bool) {
        let m = &self.marks;
        if integration {
            m.gutter.set_visible(true);
            m.footer.set_visible(true);
            m.copy_button.set_visible(true);
        }

        let weak = Rc::downgrade(self);
        m.gutter.set_draw_func(move |da, cr, w, h| {
            if let Some(p) = weak.upgrade() {
                p.draw_gutter(da, cr, w, h);
            }
        });
        if let Some(adj) = self.term.vadjustment() {
            let g = m.gutter.clone();
            adj.connect_value_changed(move |_| g.queue_draw());
            let g = m.gutter.clone();
            adj.connect_changed(move |_| g.queue_draw());
        }
        let weak = Rc::downgrade(self);
        self.term.connect_contents_changed(move |_| {
            if let Some(p) = weak.upgrade() {
                p.marks.last_change.set(Instant::now());
                p.flush_events();
            }
        });
        let weak = Rc::downgrade(self);
        m.copy_button.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                p.copy_last_output();
                p.term.grab_focus();
            }
        });
        if !integration {
            self.say(NO_MARKS_NOTE);
        }
    }

    /// A short line in the footer, gone after a few seconds.
    pub fn say(self: &Rc<Self>, text: &str) {
        let m = &self.marks;
        let gen_ = m.note_gen.get().wrapping_add(1);
        m.note_gen.set(gen_);
        m.note.set_text(text);
        m.note.set_visible(true);
        m.footer.set_visible(true);
        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local_once(NOTE_SECONDS, move || {
            if let Some(p) = weak.upgrade()
                && p.marks.note_gen.get() == gen_
            {
                p.marks.note.set_visible(false);
                p.marks.note.set_text("");
                p.marks.footer.set_visible(p.marks.copy_button.is_visible());
            }
        });
    }

    /// One parsed, nonce-checked event from the FIFO.
    pub fn on_shell_event(self: &Rc<Self>, ev: ShellEvent) {
        let m = &self.marks;
        match ev {
            ShellEvent::Cwd { path } => {
                if path.starts_with('/') {
                    *m.shell_cwd.borrow_mut() = Some(path);
                }
            }
            ShellEvent::Line { text, truncated } => {
                // Only while a line is being typed.
                if m.phase.get() == Phase::AtPrompt {
                    *m.last_line.borrow_mut() = text.clone();
                    m.last_truncated.set(truncated);
                    // The Enter guard may be waiting for exactly this.
                    self.guard_line(&text);
                }
            }
            ev @ (ShellEvent::Prompt | ShellEvent::Command { .. } | ShellEvent::Done { .. }) => {
                if matches!(ev, ShellEvent::Prompt) {
                    m.active.set(true);
                }
                m.pending.borrow_mut().push_back(Pending {
                    ev,
                    arrived: Instant::now(),
                });
                self.ensure_timer();
            }
        }
    }

    fn ensure_timer(self: &Rc<Self>) {
        let m = &self.marks;
        if m.timer_running.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(10), move || {
            let Some(p) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            p.flush_events();
            if p.marks.pending.borrow().is_empty() {
                p.marks.timer_running.set(false);
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// Resolves queued events in order, once the screen has caught up.
    fn flush_events(self: &Rc<Self>) {
        let m = &self.marks;
        loop {
            let now = Instant::now();
            let ready = match m.pending.borrow().front() {
                None => return,
                Some(h) => match h.ev {
                    ShellEvent::Prompt => {
                        now.duration_since(h.arrived.max(m.last_change.get())) >= SETTLE
                    }
                    _ => m.last_change.get() > h.arrived || now.duration_since(h.arrived) >= QUICK,
                },
            };
            if !ready {
                return;
            }
            let Some(h) = m.pending.borrow_mut().pop_front() else {
                return;
            };
            let (col, row) = self.cursor_cell();
            self.apply(h.ev, row, col);
        }
    }

    /// The scrollback line at the top of the screen (the screen is the last
    /// `page_size` lines).
    fn screen_top(&self) -> i64 {
        self.term
            .vadjustment()
            .map(|a| (a.upper() - a.page_size()).round().max(0.0) as i64)
            .unwrap_or(0)
    }

    /// The cursor as (column, absolute line).
    fn cursor_cell(&self) -> (i64, i64) {
        let (col, row) = self.term.cursor_position();
        (col as i64, self.screen_top() + row as i64)
    }

    fn apply(self: &Rc<Self>, ev: ShellEvent, line: i64, col: i64) {
        let m = &self.marks;
        match ev {
            ShellEvent::Prompt => {
                m.marks.borrow_mut().on_prompt(line);
                let mut recs = m.records.borrow_mut();
                recs.push(Record {
                    prompt: line,
                    prompt_col: col,
                    cmd_line: None,
                    exit: None,
                    millis: 0,
                    done_line: None,
                    done_col: 0,
                    first_word: String::new(),
                });
                if recs.len() > MAX_MARKS {
                    recs.remove(0);
                }
                drop(recs);
                m.phase.set(Phase::AtPrompt);
                m.last_line.borrow_mut().clear();
                m.last_truncated.set(false);
            }
            ShellEvent::Command { .. } => {
                m.commands_run.set(m.commands_run.get().saturating_add(1));
                m.phase.set(Phase::Running);
                // The typed text is not kept.
                m.last_line.borrow_mut().clear();
                m.last_truncated.set(false);
                let word = self.first_word_of_last_prompt();
                if let Some(r) = m.records.borrow_mut().last_mut()
                    && r.cmd_line.is_none()
                    && r.exit.is_none()
                {
                    r.cmd_line = Some(line.max(r.prompt + 1));
                    r.first_word = word;
                }
            }
            ShellEvent::Done { exit, millis } => {
                m.marks.borrow_mut().on_done(exit, millis);
                m.phase.set(Phase::Idle);
                let mut word = String::new();
                if let Some(r) = m.records.borrow_mut().last_mut()
                    && r.exit.is_none()
                {
                    r.exit = Some(exit);
                    r.millis = millis;
                    r.done_line = Some(line);
                    r.done_col = col;
                    word = r.first_word.clone();
                }
                self.maybe_notify(&word, exit, millis);
            }
            _ => {}
        }
        m.gutter.queue_draw();
    }

    /// The first word of what was typed after the last prompt, read from the
    /// screen: the shell never sends command text.
    fn first_word_of_last_prompt(&self) -> String {
        let Some((row, col)) = self
            .marks
            .records
            .borrow()
            .last()
            .map(|r| (r.prompt, r.prompt_col))
        else {
            return String::new();
        };
        let (text, _) = self.term.text_range_format(
            vte4::Format::Text,
            row as _,
            col as _,
            row as _,
            self.term.column_count(),
        );
        let text = text.map(|t| t.to_string()).unwrap_or_default();
        text.split_whitespace()
            .next()
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(FIRST_WORD_MAX)
            .collect()
    }

    fn window_focused(&self) -> bool {
        self.term
            .root()
            .and_then(|r| r.downcast::<gtk4::Window>().ok())
            .is_some_and(|w| w.is_active())
    }

    /// A command that ran at least 10 s and ended while the window is not in
    /// front: "<first word> finished" and the exit code, nothing more.
    fn maybe_notify(&self, first_word: &str, exit: i32, millis: u64) {
        let threshold = notify_threshold_ms();
        // `should_notify` holds the rule; shifting by the threshold keeps one
        // place for it when a rig test shortens the time.
        let shifted = millis.saturating_add(10_000u64.saturating_sub(threshold));
        if !should_notify(shifted, self.window_focused()) {
            return;
        }
        let Some(app) = gio::Application::default() else {
            return;
        };
        let title = if first_word.is_empty() {
            "Command finished".to_string()
        } else {
            format!("{first_word} finished")
        };
        let n = gio::Notification::new(&title);
        n.set_body(Some(&format!("Exit code {exit}")));
        app.send_notification(None, &n);
    }

    fn draw_gutter(&self, da: &gtk4::DrawingArea, cr: &gtk4::cairo::Context, _w: i32, h: i32) {
        let Some(adj) = self.term.vadjustment() else {
            return;
        };
        let ch = self.term.char_height() as f64;
        if ch <= 0.0 {
            return;
        }
        let top = adj.value();
        let rows = (h as f64 / ch).ceil() + 1.0;
        let fg = da.color();
        cr.select_font_face(
            "monospace",
            gtk4::cairo::FontSlant::Normal,
            gtk4::cairo::FontWeight::Normal,
        );
        cr.set_font_size((ch * 0.72).max(8.0));
        for r in self.marks.records.borrow().iter() {
            let y = (r.prompt as f64 - top) * ch;
            if y < -ch || y > rows * ch {
                continue;
            }
            let failed = r.exit.is_some_and(|e| e != 0);
            let long = r.exit.is_some() && r.millis > SHOW_DURATION_MS;
            if !failed && !long {
                continue;
            }
            let mid = y + ch / 2.0;
            let mut x = 4.0;
            if failed {
                cr.set_source_rgb(0.89, 0.29, 0.29);
                cr.arc(x + 4.0, mid, 3.5, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
                x += 12.0;
                // The code is written as well as coloured.
                let text = r.exit.unwrap_or(0).to_string();
                cr.move_to(x, y + ch * 0.75);
                let _ = cr.show_text(&text);
                x += 8.0 * text.len() as f64 + 4.0;
            }
            if long {
                cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.7);
                cr.move_to(x, y + ch * 0.75);
                let _ = cr.show_text(&duration_text(r.millis));
            }
        }
    }

    /// Ctrl+Shift+Up/Down: put the previous or next prompt at the top of the
    /// screen. Past the last prompt, return to the live end.
    pub fn jump(&self, dir: i32) {
        let Some(adj) = self.term.vadjustment() else {
            return;
        };
        let here = adj.value().round() as i64;
        let marks = self.marks.marks.borrow();
        let max = (adj.upper() - adj.page_size()).max(0.0);
        if dir < 0 {
            if let Some(l) = marks.prev(here) {
                adj.set_value(l as f64);
            }
        } else if let Some(l) = marks.next(here) {
            adj.set_value((l as f64).min(max));
        } else {
            adj.set_value(max);
        }
    }

    /// The text between the last finished command's Command and Done marks.
    pub fn last_output_text(&self) -> Option<String> {
        let recs = self.marks.records.borrow();
        let r = recs.iter().rev().find(|r| r.exit.is_some())?;
        let (start, end, end_col) = (r.cmd_line?, r.done_line?, r.done_col);
        if end < start {
            return None;
        }
        let (text, _) =
            self.term
                .text_range_format(vte4::Format::Text, start as _, 0, end as _, end_col as _);
        let text = text?.to_string();
        let text = text.trim_end_matches(['\n', '\r']).to_string();
        (!text.is_empty()).then_some(text)
    }

    /// Toolbar button and Ctrl+Shift+Y.
    pub fn copy_last_output(self: &Rc<Self>) {
        match self.last_output_text() {
            Some(text) => {
                self.term.display().clipboard().set_text(&text);
                self.say("Copied the last output.");
            }
            None => self.say("There is no finished command output to copy."),
        }
    }

    /// Asks the shell for the line being typed (Tasks 19 and 20). Only between
    /// a Prompt and its Command; the answer fills `last_line`.
    #[allow(dead_code)] // used by the Ask-the-AI tasks
    pub fn request_line(&self) {
        if self.marks.active.get() && self.marks.phase.get() == Phase::AtPrompt {
            self.feed_child(crate::integration::LINE_REPORT_KEYS);
        }
    }

    /// Test hook: the pane is treated as sitting at a prompt (a shell busy
    /// with something else never reports one).
    #[cfg(feature = "test-hooks")]
    pub fn force_at_prompt(&self) {
        self.marks.active.set(true);
        self.marks.phase.set(Phase::AtPrompt);
    }

    /// Marks, oldest first, for the test hooks.
    #[cfg(feature = "test-hooks")]
    pub fn mark_lines(&self) -> Vec<i64> {
        let marks = self.marks.marks.borrow();
        let mut out = Vec::new();
        let mut at = -1;
        while let Some(n) = marks.next(at) {
            out.push(n);
            at = n;
        }
        out
    }
}
