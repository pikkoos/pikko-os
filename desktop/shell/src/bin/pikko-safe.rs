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
//!   the apps' socket, in a scope of its own (`terminal.rs`, shared with
//!   `pikko-shellctl open-terminal`).
//! - **Log out**: logind `TerminateSession($XDG_SESSION_ID)`.
//!
//! No command, no shell, no agentd, no network. A failure is said on the
//! card, which stays.
//!
//! **Keyboard.** The card takes the keyboard when it shows (`Exclusive`),
//! Try again focused; Tab and Shift+Tab move through the three buttons
//! (wrapping); Esc does nothing (there is nothing to cancel, and the card
//! stays). A press in its first `ARMED_AFTER` (600 ms) does nothing: the card
//! appears by itself, maybe while someone is typing. It lets go of the
//! keyboard (`OnDemand`: a click on it takes it back) once a terminal is
//! open, so the terminal can be typed in, and when the pointer leaves it,
//! so a click in an app window works there.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use pikko_shell_core::safe::{
    COPY, Choice, NAMESPACE, NO_TERMINAL, NOT_LOGGED_OUT, NOT_RESTARTED, SystemdCall,
    TRY_AGAIN_CALLS, armed, valid_session_id,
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
    let app = gtk4::Application::builder()
        .application_id("org.pikkoos.Safe")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(build);
    // No arguments of ours reach GTK either.
    app.run_with_args::<&str>(&[])
}

/// The card's state: when it showed, and whether a button's call is under
/// way (one at a time: a second press while one runs does nothing).
struct Card {
    window: gtk4::Window,
    status: gtk4::Label,
    shown: Cell<Option<Instant>>,
    busy: Cell<bool>,
}

impl Card {
    /// Whether a press now counts (armed, nothing else under way); marks
    /// the card busy when it does.
    fn begin(&self) -> bool {
        let ready = self.shown.get().is_some_and(|t| armed(t, Instant::now()));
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

    /// The keyboard goes back to the compositor's choice: a click on the
    /// card takes it again.
    fn let_go_of_keyboard(&self) {
        self.window.set_keyboard_mode(KeyboardMode::OnDemand);
    }
}

fn build(app: &gtk4::Application) {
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
    window.set_keyboard_mode(KeyboardMode::Exclusive);

    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    card.add_css_class("pikko-safe");
    // Fixed words, as text (never markup).
    let words = gtk4::Label::new(None);
    words.set_text(COPY);
    words.set_wrap(true);
    words.set_max_width_chars(36);
    words.set_xalign(0.0);
    words.add_css_class("words");
    let status = gtk4::Label::new(None);
    status.set_wrap(true);
    status.set_xalign(0.0);
    status.add_css_class("status");
    status.set_visible(false);
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    card.append(&words);
    card.append(&status);
    card.append(&row);
    window.set_child(Some(&card));

    let state = Rc::new(Card {
        window: window.clone(),
        status,
        shown: Cell::new(None),
        busy: Cell::new(false),
    });
    let mut buttons = Vec::new();
    for choice in Choice::ALL {
        let button = gtk4::Button::with_label(choice.label());
        if choice == Choice::TryAgain {
            button.add_css_class("suggested-action");
        }
        let card = state.clone();
        let app = app.clone();
        button.connect_clicked(move |_| pressed(&card, &app, choice));
        row.append(&button);
        buttons.push(button);
    }

    // Esc: nothing to cancel, and the card stays (seen before the buttons).
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    keys.connect_key_pressed(|_, key, _, _| {
        if key == gdk::Key::Escape {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);
    // The pointer went to something else: a click there should work.
    let pointer = gtk4::EventControllerMotion::new();
    let card = state.clone();
    pointer.connect_leave(move |_| card.let_go_of_keyboard());
    window.add_controller(pointer);
    // Only the card ends itself (Try again).
    window.connect_close_request(|_| glib::Propagation::Stop);
    let card = state.clone();
    window.connect_map(move |_| card.shown.set(Some(Instant::now())));

    window.present();
    // Try again: a stray Enter only restarts the shell.
    if let Some(b) = buttons.first() {
        b.grab_focus();
    }
}

fn pressed(card: &Rc<Card>, app: &gtk4::Application, choice: Choice) {
    if !card.begin() {
        return;
    }
    match choice {
        Choice::TryAgain => {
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
        Choice::OpenTerminal => match terminal::open_terminal() {
            Ok(started) => {
                card.let_go_of_keyboard();
                let card = card.clone();
                glib::spawn_future_local(async move {
                    terminal::scope(&started).await;
                    card.end(None);
                });
            }
            Err(why) => {
                eprintln!("pikko-safe: {why}");
                card.end(Some(format!("{NO_TERMINAL}: {why}.").as_str()));
            }
        },
        Choice::LogOut => {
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
    }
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
         .pikko-safe .status { color: #FFE2BE; }\n\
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
