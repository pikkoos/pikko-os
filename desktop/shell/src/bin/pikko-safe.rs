//! pikko-safe: the safe desktop (design 9.5.6). systemd starts it
//! (`pikko-safe.service`, from `pikko-shell.service`'s `OnFailure=`) once
//! the shell has failed three times in a minute. It takes no arguments.
//!
//! A native GTK card on a layer-shell surface (no WebKit, nothing from the
//! shell), at the bottom centre of the screen where the dock was, above
//! the windows. Its words are fixed plain text ([`COPY`]); its three
//! buttons are fixed calls (`pikko_shell_core::safe`):
//!
//! - **Try again**: systemd `ResetFailedUnit("pikko-shell.service")`, then
//!   `StartUnit("pikko-shell.service", "replace")`; then the card exits.
//! - **Open Terminal**: the first installed terminal of the fixed list, on
//!   the apps' socket, as a unit of its own (`terminal.rs`, shared with
//!   `pikko-shellctl open-terminal`).
//! - **Log out** asks a second time ([`LOG_OUT_QUESTION`], Cancel focused,
//!   the confirm armed after 600 ms); its Log out is logind
//!   `TerminateSession($XDG_SESSION_ID)`, once.
//!
//! No command, no shell, no agentd, no network. A failure is said on the
//! card, which stays.
//!
//! **Keyboard.** The card never takes the keyboard by itself (keyboard
//! interactivity `None`; labwc would give an `OnDemand` top-layer surface
//! the keyboard as it maps): someone typing in an app when it appears goes
//! on typing there, and its buttons still work by pointer. It takes the
//! keyboard when it is clicked, or on **Super**: labwc runs
//! `pikko-shellctl focus-ask-bar`, which with the shell down activates this
//! application (`org.pikkoos.Safe`), and the card holds the keyboard
//! (`Exclusive`) with Try again focused. Tab and Shift+Tab move through the
//! buttons (wrapping). **Esc** always gives the keyboard back to the apps
//! (and cancels the Log out question); so do a finished Open Terminal or
//! Log out, and the pointer leaving the card while it holds the keyboard.
//! A press in the card's first 600 ms does nothing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use pikko_shell_core::safe::{
    CANCEL, COPY, Choice, LOG_OUT_QUESTION, NAMESPACE, NOT_LOGGED_OUT, NOT_RESTARTED,
    SAFE_BUS_NAME, SystemdCall, TRY_AGAIN_CALLS, armed, terminal_failure, valid_session_id,
};

#[path = "../terminal.rs"]
mod terminal;

const SYSTEMD: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";

/// Space between the card and the bottom of the screen.
const BOTTOM_MARGIN: i32 = 48;

fn main() -> glib::ExitCode {
    if std::env::args_os().len() > 1 {
        eprintln!("pikko-safe: takes no arguments");
        return glib::ExitCode::from(2);
    }
    // AT-SPI names the application after the program.
    glib::set_prgname(Some(NAMESPACE));
    // Unique on the session bus: Super's `pikko-shellctl focus-ask-bar`
    // activates the running card.
    let app = gtk4::Application::builder()
        .application_id(SAFE_BUS_NAME)
        .build();
    let card: Rc<RefCell<Option<Rc<Card>>>> = Rc::default();
    app.connect_activate(move |app| {
        let existing = card.borrow().clone();
        match existing {
            Some(c) => c.take_keyboard(),
            None => *card.borrow_mut() = Some(build(app)),
        }
    });
    // No arguments of ours reach GTK either.
    app.run_with_args::<&str>(&[])
}

/// The card's state.
struct Card {
    window: gtk4::Window,
    status: gtk4::Label,
    /// The three buttons' row, and the Log out question (one shows).
    choices: gtk4::Box,
    question: gtk4::Box,
    try_again: gtk4::Button,
    cancel: gtk4::Button,
    /// When the card showed, and when the question did (arming).
    shown: Cell<Option<Instant>>,
    asked: Cell<Option<Instant>>,
    /// A call under way: a second press does nothing.
    busy: Cell<bool>,
    /// The card holds the keyboard (`Exclusive`).
    holding: Cell<bool>,
}

impl Card {
    /// Whether a press now counts (the card armed, nothing under way);
    /// marks the card busy when it does.
    fn begin(&self, since: Option<Instant>) -> bool {
        let ready = since.is_some_and(|t| armed(t, Instant::now()));
        if !ready || self.busy.get() {
            return false;
        }
        self.busy.set(true);
        self.say("");
        true
    }

    fn end(&self, problem: Option<&str>) {
        self.busy.set(false);
        if let Some(words) = problem {
            self.say(words);
        }
    }

    /// Plain text under the words (or nothing).
    fn say(&self, words: &str) {
        self.status.set_text(words);
        self.status.set_visible(!words.is_empty());
    }

    /// The card holds the keyboard.
    fn hold_keyboard(&self) {
        self.holding.set(true);
        self.window.set_keyboard_mode(KeyboardMode::Exclusive);
    }

    /// Super: the card holds the keyboard, Try again (or the question's
    /// Cancel) focused.
    fn take_keyboard(&self) {
        self.hold_keyboard();
        if self.question.is_visible() {
            self.cancel.grab_focus();
        } else {
            self.try_again.grab_focus();
        }
    }

    /// The keyboard goes back to the apps (labwc focuses the topmost
    /// window); a click or Super takes it again.
    fn release_keyboard(&self) {
        self.holding.set(false);
        self.window.set_keyboard_mode(KeyboardMode::None);
    }

    fn ask(&self) {
        self.choices.set_visible(false);
        self.question.set_visible(true);
        self.asked.set(Some(Instant::now()));
        self.cancel.grab_focus();
    }

    fn unask(&self) {
        self.question.set_visible(false);
        self.asked.set(None);
        self.choices.set_visible(true);
        self.try_again.grab_focus();
    }
}

fn label(words: &str, class: &str) -> gtk4::Label {
    // Fixed words, as text (never markup).
    let l = gtk4::Label::new(None);
    l.set_text(words);
    l.set_wrap(true);
    l.set_max_width_chars(36);
    l.set_xalign(0.0);
    l.add_css_class(class);
    l
}

fn build(app: &gtk4::Application) -> Rc<Card> {
    add_css();
    let window = gtk4::Window::builder()
        .application(app)
        .title("Pikko safe desktop")
        .css_classes(["pikko-safe-window"])
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_namespace(Some(NAMESPACE));
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, BOTTOM_MARGIN);
    window.set_keyboard_mode(KeyboardMode::None);

    let card_box = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    card_box.add_css_class("pikko-safe");
    let status = label("", "status");
    status.set_visible(false);
    let choices = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    choices.set_halign(gtk4::Align::End);
    let question = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    question.append(&label(LOG_OUT_QUESTION, "question"));
    let answers = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    answers.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_label(CANCEL);
    let confirm = gtk4::Button::with_label(Choice::LogOut.label());
    confirm.add_css_class("suggested-action");
    answers.append(&cancel);
    answers.append(&confirm);
    question.append(&answers);
    question.set_visible(false);
    card_box.append(&label(COPY, "words"));
    card_box.append(&status);
    card_box.append(&choices);
    card_box.append(&question);
    window.set_child(Some(&card_box));

    let mut buttons = Vec::new();
    for choice in Choice::ALL {
        let b = gtk4::Button::with_label(choice.label());
        if choice == Choice::TryAgain {
            b.add_css_class("suggested-action");
        }
        choices.append(&b);
        buttons.push((choice, b));
    }
    let card = Rc::new(Card {
        window: window.clone(),
        status,
        choices,
        question,
        try_again: buttons[0].1.clone(),
        cancel: cancel.clone(),
        shown: Cell::new(None),
        asked: Cell::new(None),
        busy: Cell::new(false),
        holding: Cell::new(false),
    });
    for (choice, b) in buttons {
        let c = card.clone();
        let app = app.clone();
        b.connect_clicked(move |_| pressed(&c, &app, choice));
    }
    let c = card.clone();
    cancel.connect_clicked(move |_| c.unask());
    let c = card.clone();
    confirm.connect_clicked(move |_| confirmed(&c));

    // Esc, seen before the buttons: the question (if any) is cancelled and
    // the keyboard goes back to the apps. The card stays.
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let c = card.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key != gdk::Key::Escape {
            return glib::Propagation::Proceed;
        }
        if c.question.is_visible() {
            c.unask();
        }
        c.release_keyboard();
        glib::Propagation::Stop
    });
    window.add_controller(keys);
    // A click on the card gives it the keyboard (the button clicked works
    // either way).
    let click = gtk4::GestureClick::new();
    click.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let c = card.clone();
    click.connect_pressed(move |_, _, _, _| {
        if !c.holding.get() {
            c.hold_keyboard();
        }
    });
    window.add_controller(click);
    // Holding the keyboard, the pointer went to something else: a click
    // there should work.
    let pointer = gtk4::EventControllerMotion::new();
    let c = card.clone();
    pointer.connect_leave(move |_| {
        if c.holding.get() {
            c.release_keyboard();
        }
    });
    window.add_controller(pointer);
    // Only the card ends itself (Try again).
    window.connect_close_request(|_| glib::Propagation::Stop);
    let c = card.clone();
    window.connect_map(move |_| c.shown.set(Some(Instant::now())));

    window.present();
    card.try_again.grab_focus();
    card
}

fn pressed(card: &Rc<Card>, app: &gtk4::Application, choice: Choice) {
    match choice {
        Choice::TryAgain => {
            if !card.begin(card.shown.get()) {
                return;
            }
            let card = card.clone();
            let app = app.clone();
            glib::spawn_future_local(async move {
                match try_again().await {
                    Ok(()) => app.quit(),
                    Err(e) => {
                        eprintln!("pikko-safe: the shell didn't start: {e}");
                        card.end(Some(NOT_RESTARTED));
                    }
                }
            });
        }
        Choice::OpenTerminal => {
            if !card.begin(card.shown.get()) {
                return;
            }
            // The keyboard goes back at once, for the terminal to come.
            card.release_keyboard();
            let card = card.clone();
            glib::spawn_future_local(async move {
                match terminal::open_terminal().await {
                    Ok(_) => card.end(None),
                    Err(why) => {
                        eprintln!("pikko-safe: {why}");
                        card.end(Some(&terminal_failure(&why)));
                    }
                }
            });
        }
        // Asks a second time; nothing ends yet.
        Choice::LogOut => {
            if card.shown.get().is_some_and(|t| armed(t, Instant::now())) && !card.busy.get() {
                card.ask();
            }
        }
    }
}

/// The question's Log out: once, armed.
fn confirmed(card: &Rc<Card>) {
    if !card.begin(card.asked.get()) {
        return;
    }
    // Answered: the question goes and the keyboard goes back at once, so
    // nothing typed meanwhile lands on the card.
    card.unask();
    card.release_keyboard();
    let card = card.clone();
    glib::spawn_future_local(async move {
        match log_out().await {
            // The session is ending; the card stays until it does.
            Ok(()) => card.end(None),
            Err(e) => {
                eprintln!("pikko-safe: logind TerminateSession failed: {e}");
                card.end(Some(NOT_LOGGED_OUT));
            }
        }
    });
}

/// [`TRY_AGAIN_CALLS`], in order. Resetting a unit that isn't failed may
/// be refused; starting it is what counts.
async fn try_again() -> Result<(), String> {
    let conn = zbus::Connection::session()
        .await
        .map_err(|e| e.to_string())?;
    for call in TRY_AGAIN_CALLS {
        let sent = match call {
            SystemdCall::ResetFailedUnit(unit) => {
                conn.call_method(
                    Some(SYSTEMD),
                    SYSTEMD_PATH,
                    Some(MANAGER),
                    call.method(),
                    &(unit,),
                )
                .await
            }
            SystemdCall::StartUnit(unit, mode) => {
                conn.call_method(
                    Some(SYSTEMD),
                    SYSTEMD_PATH,
                    Some(MANAGER),
                    call.method(),
                    &(unit, mode),
                )
                .await
            }
        };
        match (call, sent) {
            (_, Ok(_)) => {}
            (SystemdCall::ResetFailedUnit(_), Err(e)) => {
                eprintln!("pikko-safe: ResetFailedUnit: {e}");
            }
            (SystemdCall::StartUnit(..), Err(e)) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// logind `TerminateSession` for this session only.
async fn log_out() -> Result<(), String> {
    let raw = std::env::var("XDG_SESSION_ID").ok();
    let id = valid_session_id(raw.as_deref()).ok_or("no plain XDG_SESSION_ID")?;
    let conn = zbus::Connection::system()
        .await
        .map_err(|e| e.to_string())?;
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "TerminateSession",
        &(id,),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn add_css() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let css = gtk4::CssProvider::new();
    css.load_from_string(
        "window.pikko-safe-window { background: transparent; }\n\
         .pikko-safe { background: rgba(11, 21, 32, 0.96); color: #EAF0F5; \
           border-radius: 16px; padding: 24px; min-width: 420px; font-family: Inter; }\n\
         .pikko-safe .words { font-family: Sora; font-size: 18px; font-weight: 600; }\n\
         .pikko-safe .status, .pikko-safe .question { color: #FFE2BE; }\n\
         .pikko-safe button { border-radius: 10px; padding: 6px 16px; }\n\
         .pikko-safe button.suggested-action { background: #FF8A66; color: #0B1520; }\n\
         .pikko-safe *:focus-visible { outline: 2px solid #9FD3FF; }",
    );
    gtk4::style_context_add_provider_for_display(
        &display,
        &css,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
