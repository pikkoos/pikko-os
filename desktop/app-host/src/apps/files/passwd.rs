//! The password prompt for network folders: a native GTK window drawn by
//! `pikko-app`, never a field in the web page. What is typed goes from the
//! entry to a [`Secret`] and from there straight to
//! `MountOperation::set_password`. It is never written to a log, a bridge
//! message, an event or a reply.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{Ordering, compiler_fence};

use gtk4::prelude::*;
use gtk4::{glib, gdk};

/// A password the person typed. It has no `Debug`, `Display`, `Clone` or
/// `Serialize` (so it can't be printed, copied around or sent anywhere by
/// accident), and its memory is zeroed when it is dropped.
pub struct Secret {
    bytes: Vec<u8>,
    user: Option<String>,
    remember: bool,
}

impl Secret {
    pub fn new(password: &str, user: Option<String>, remember: bool) -> Secret {
        Secret {
            bytes: password.as_bytes().to_vec(),
            user,
            remember,
        }
    }

    /// The text, for `set_password` and nothing else.
    pub fn expose(&self) -> &str {
        std::str::from_utf8(&self.bytes).unwrap_or("")
    }

    /// The user name the person confirmed or typed (not secret).
    pub fn user(&self) -> Option<&str> {
        self.user.as_deref()
    }

    /// Whether the person ticked "Remember" (gvfs keeps it in the keyring).
    pub fn remember(&self) -> bool {
        self.remember
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        for b in self.bytes.iter_mut() {
            // Volatile, so the writes are not optimised away.
            unsafe { std::ptr::write_volatile(b, 0) };
        }
        compiler_fence(Ordering::SeqCst);
    }
}

/// Something that can ask the person for a password. `None`: they cancelled.
pub trait SecretPrompt {
    fn ask(&self, message: &str, user: Option<&str>, remember_allowed: bool) -> Option<Secret>;
}

/// The production prompt: a modal GTK4 window with a `gtk::PasswordEntry`,
/// above the app window.
pub struct NativePrompt {
    parent: Option<gtk4::Window>,
}

impl NativePrompt {
    pub fn new(parent: Option<gtk4::Window>) -> NativePrompt {
        NativePrompt { parent }
    }
}

impl SecretPrompt for NativePrompt {
    fn ask(&self, message: &str, user: Option<&str>, remember_allowed: bool) -> Option<Secret> {
        let window = gtk4::Window::builder()
            .title("Password needed")
            .modal(true)
            .resizable(false)
            .default_width(380)
            .build();
        window.set_transient_for(self.parent.as_ref());

        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        body.set_margin_top(20);
        body.set_margin_bottom(20);
        body.set_margin_start(20);
        body.set_margin_end(20);

        let label = gtk4::Label::new(Some(&shown_message(message)));
        label.set_wrap(true);
        label.set_xalign(0.0);
        body.append(&label);

        let user_entry = gtk4::Entry::new();
        user_entry.set_placeholder_text(Some("User name"));
        user_entry.set_text(user.unwrap_or(""));
        body.append(&user_entry);

        let entry = gtk4::PasswordEntry::new();
        entry.set_show_peek_icon(true);
        entry.set_activates_default(true);
        body.append(&entry);

        let remember = gtk4::CheckButton::with_label("Remember this password");
        remember.set_visible(remember_allowed);
        body.append(&remember);

        let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        buttons.set_halign(gtk4::Align::End);
        let cancel = gtk4::Button::with_label("Cancel");
        let connect = gtk4::Button::with_label("Connect");
        connect.add_css_class("suggested-action");
        buttons.append(&cancel);
        buttons.append(&connect);
        body.append(&buttons);

        window.set_child(Some(&body));
        window.set_default_widget(Some(&connect));

        // None while open; Some(None) cancelled; Some(Some(secret)) answered.
        let answer: Rc<RefCell<Option<Option<Secret>>>> = Rc::new(RefCell::new(None));
        let main_loop = glib::MainLoop::new(None, false);

        let finish = {
            let answer = answer.clone();
            let main_loop = main_loop.clone();
            let window = window.clone();
            Rc::new(move |secret: Option<Secret>| {
                if answer.borrow().is_none() {
                    *answer.borrow_mut() = Some(secret);
                }
                window.set_visible(false);
                main_loop.quit();
            })
        };

        {
            let finish = finish.clone();
            cancel.connect_clicked(move |_| finish(None));
        }
        {
            let finish = finish.clone();
            let entry = entry.clone();
            let user_entry = user_entry.clone();
            let remember = remember.clone();
            connect.connect_clicked(move |_| {
                let text = entry.text();
                if text.is_empty() {
                    // Nothing typed: stay open rather than send an empty one.
                    entry.grab_focus();
                    return;
                }
                let u = user_entry.text();
                let secret = Secret::new(
                    text.as_str(),
                    (!u.is_empty()).then(|| u.to_string()),
                    remember_allowed && remember.is_active(),
                );
                // The widget's own copy is cleared as soon as it is read.
                entry.set_text("");
                finish(Some(secret));
            });
        }
        {
            let finish = finish.clone();
            window.connect_close_request(move |_| {
                finish(None);
                glib::Propagation::Stop
            });
        }
        {
            let finish = finish.clone();
            let keys = gtk4::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    finish(None);
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(keys);
        }

        window.present();
        entry.grab_focus();
        // The prompt blocks only this call's answer; the rest of the app
        // keeps drawing while the loop runs.
        main_loop.run();

        entry.set_text("");
        window.destroy();
        answer.borrow_mut().take().flatten()
    }
}

/// The server's question, as plain text of a sane length (a server picks the
/// words; they are never treated as markup).
fn shown_message(m: &str) -> String {
    let clean: String = m.chars().filter(|c| !c.is_control() || *c == '\n').take(300).collect();
    if clean.trim().is_empty() {
        "This folder needs a password.".to_owned()
    } else {
        clean
    }
}
