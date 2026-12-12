//! One window: undecorated (labwc draws the 40 px bar), tabs in a notebook,
//! the keyboard shortcuts, and zoom.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use pikko_apps_core::term::profiles::Profile;
use vte4::prelude::TerminalExt;

use crate::app::Ctx;
use crate::pane::Pane;
use crate::tab::{Dir, Tab};

const ZOOM_STEP: f64 = 1.1;

pub struct Window {
    pub win: gtk4::ApplicationWindow,
    pub notebook: gtk4::Notebook,
    pub ctx: Rc<Ctx>,
    tabs: RefCell<Vec<Rc<Tab>>>,
    zoom: Cell<f64>,
    new_menu: gio::Menu,
    me: Weak<Window>,
}

impl Window {
    pub fn new(ctx: &Rc<Ctx>, app: &gtk4::Application) -> Rc<Window> {
        let win = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("Terminal")
            .decorated(false)
            .default_width(960)
            .default_height(600)
            .build();
        let notebook = gtk4::Notebook::new();
        notebook.set_scrollable(true);
        notebook.set_show_tabs(false);
        notebook.set_show_border(false);
        win.set_child(Some(&notebook));

        let new_menu = gio::Menu::new();
        let plus = gtk4::MenuButton::new();
        plus.set_icon_name("tab-new-symbolic");
        plus.set_tooltip_text(Some("New tab"));
        plus.add_css_class("flat");
        plus.set_menu_model(Some(&new_menu));
        notebook.set_action_widget(&plus, gtk4::PackType::End);
        plus.set_visible(true);

        let w = Rc::new_cyclic(|me| Window {
            win,
            notebook,
            ctx: ctx.clone(),
            tabs: RefCell::new(Vec::new()),
            zoom: Cell::new(1.0),
            new_menu,
            me: me.clone(),
        });
        w.build_menu();
        w.install_actions();
        w.install_shortcuts();

        let me = Rc::downgrade(&w);
        w.notebook.connect_switch_page(move |_, page, _| {
            if let Some(w) = me.upgrade()
                && let Some(t) = w.tab_of_widget(page)
            {
                t.sync_title();
                t.grab_focus();
            }
        });
        let me = Rc::downgrade(&w);
        w.win.connect_close_request(move |_| {
            if let Some(w) = me.upgrade() {
                w.ctx.windows.borrow_mut().retain(|x| !Rc::ptr_eq(x, &w));
            }
            glib::Propagation::Proceed
        });
        w
    }

    pub fn zoom(&self) -> f64 {
        self.zoom.get()
    }

    fn tab_of_widget(&self, page: &gtk4::Widget) -> Option<Rc<Tab>> {
        self.tabs
            .borrow()
            .iter()
            .find(|t| t.root.upcast_ref::<gtk4::Widget>() == page)
            .cloned()
    }

    /// Tabs in the order the notebook shows them (a drag reorders it).
    pub fn tabs(&self) -> Vec<Rc<Tab>> {
        (0..self.notebook.n_pages())
            .filter_map(|i| self.notebook.nth_page(Some(i)))
            .filter_map(|p| self.tab_of_widget(&p))
            .collect()
    }

    pub fn current_tab(&self) -> Option<Rc<Tab>> {
        self.notebook
            .nth_page(self.notebook.current_page())
            .and_then(|p| self.tab_of_widget(&p))
    }

    pub fn all_panes(&self) -> Vec<Rc<Pane>> {
        self.tabs()
            .iter()
            .flat_map(|t| t.panes.borrow().clone())
            .collect()
    }

    pub fn add_tab(self: &Rc<Self>, profile: &Profile, cwd: Option<&str>) {
        let tab = Tab::new(self, profile, cwd);
        self.tabs.borrow_mut().push(tab.clone());
        let page = self.notebook.append_page(&tab.root, Some(&tab.tab_widget));
        self.notebook.set_tab_reorderable(&tab.root, true);
        self.notebook.set_show_tabs(self.tabs.borrow().len() > 1);
        self.notebook.set_current_page(Some(page));
        tab.grab_focus();
    }

    /// Ctrl+Shift+T: same folder as the focused pane, default profile.
    fn new_tab_here(self: &Rc<Self>, profile_id: Option<&str>) {
        let cwd = self
            .current_tab()
            .and_then(|t| t.focused_pane())
            .and_then(|p| p.cwd());
        let profile = self.ctx.profile(profile_id);
        self.add_tab(&profile, cwd.as_deref());
    }

    pub fn close_tab(&self, tab: &Rc<Tab>) {
        if let Some(i) = self.notebook.page_num(&tab.root) {
            self.notebook.remove_page(Some(i));
        }
        self.tabs.borrow_mut().retain(|t| !Rc::ptr_eq(t, tab));
        let n = self.tabs.borrow().len();
        if n == 0 {
            self.win.close();
        } else {
            self.notebook.set_show_tabs(n > 1);
        }
    }

    pub fn title_changed(&self, tab: &Tab, title: &str) {
        if self
            .current_tab()
            .is_some_and(|c| std::ptr::eq(Rc::as_ptr(&c), tab))
        {
            self.win.set_title(Some(title));
        }
    }

    fn set_zoom(&self, z: f64) {
        let z = z.clamp(crate::pane::ZOOM_MIN, crate::pane::ZOOM_MAX);
        self.zoom.set(z);
        for p in self.all_panes() {
            p.set_zoom(z);
        }
    }

    /// Fonts, colours and the new-tab menu again, after a profile or system change.
    pub fn refresh(&self) {
        for p in self.all_panes() {
            p.apply_look();
        }
        self.build_menu();
    }

    fn build_menu(&self) {
        self.new_menu.remove_all();
        let cfg = self.ctx.config.borrow();
        for p in &cfg.profiles {
            let item = gio::MenuItem::new(Some(&format!("New tab: {}", p.name)), None);
            item.set_action_and_target_value(Some("win.new-tab"), Some(&p.id.to_variant()));
            self.new_menu.append_item(&item);
        }
        self.new_menu
            .append(Some("Profiles…"), Some("win.profiles"));
    }

    fn install_actions(self: &Rc<Self>) {
        let new_tab = gio::SimpleAction::new("new-tab", Some(glib::VariantTy::STRING));
        let me = self.me.clone();
        new_tab.connect_activate(move |_, v| {
            if let Some(w) = me.upgrade() {
                let id = v.and_then(|v| v.get::<String>());
                w.new_tab_here(id.as_deref());
            }
        });
        self.win.add_action(&new_tab);
        let profiles = gio::SimpleAction::new("profiles", None);
        let me = self.me.clone();
        profiles.connect_activate(move |_, _| {
            if let Some(w) = me.upgrade() {
                crate::profile_ui::show(&w);
            }
        });
        self.win.add_action(&profiles);
    }

    /// The keyboard shortcuts, in the capture phase so VTE never sees them.
    /// Matched on the key and the modifiers by hand: a keyboard that sends
    /// no shifted level for a key (a virtual one) still matches Ctrl+Shift+E.
    fn install_shortcuts(self: &Rc<Self>) {
        use gdk::{Key, ModifierType as M};
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let me = self.me.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(w) = me.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let mods = state
                & (M::CONTROL_MASK | M::SHIFT_MASK | M::ALT_MASK | M::SUPER_MASK | M::META_MASK);
            let cs = M::CONTROL_MASK | M::SHIFT_MASK;
            let ctrl = M::CONTROL_MASK;
            let k = key.to_lower();
            let zoom_in = matches!(k, Key::plus | Key::equal | Key::KP_Add);
            let zoom_out = matches!(k, Key::minus | Key::KP_Subtract);
            let zoom_reset = matches!(k, Key::_0 | Key::KP_0);
            if mods == cs && k == Key::e {
                w.split(gtk4::Orientation::Horizontal);
            } else if mods == cs && k == Key::o {
                w.split(gtk4::Orientation::Vertical);
            } else if mods == cs && k == Key::t {
                w.new_tab_here(None);
            } else if mods == cs && k == Key::w {
                w.close_current();
            } else if mods == cs && k == Key::f {
                if let Some(t) = w.current_tab() {
                    t.open_search();
                }
            } else if mods == cs && k == Key::Up {
                w.jump(-1);
            } else if mods == cs && k == Key::Down {
                w.jump(1);
            } else if mods == cs && k == Key::y {
                w.copy_last_output();
            } else if mods == cs && k == Key::k {
                w.with_pane(|p| p.copy_block_command());
            } else if mods == cs && k == Key::r {
                w.with_pane(|p| p.rerun_block());
            } else if mods == cs && k == Key::q {
                w.with_pane(|p| p.toggle_mode());
            } else if mods == cs && k == Key::b {
                if let Some(t) = w.current_tab() {
                    t.toggle_broadcast();
                }
            } else if mods == cs && k == Key::p {
                crate::profile_ui::show(&w);
            } else if mods == ctrl && k == Key::Page_Down {
                w.switch(1);
            } else if mods == ctrl && k == Key::Page_Up {
                w.switch(-1);
            } else if mods == M::ALT_MASK && k == Key::Left {
                w.focus_dir(Dir::Left);
            } else if mods == M::ALT_MASK && k == Key::Right {
                w.focus_dir(Dir::Right);
            } else if mods == M::ALT_MASK && k == Key::Up {
                w.focus_dir(Dir::Up);
            } else if mods == M::ALT_MASK && k == Key::Down {
                w.focus_dir(Dir::Down);
            } else if (mods == ctrl || mods == cs) && zoom_in {
                w.set_zoom(w.zoom() * ZOOM_STEP);
            } else if mods == ctrl && zoom_out {
                w.set_zoom(w.zoom() / ZOOM_STEP);
            } else if mods == ctrl && zoom_reset {
                w.set_zoom(1.0);
            } else {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        });
        self.win.add_controller(keys);
    }

    /// An item chosen from the Terminal's menu in the menu bar: the same
    /// action as its key. Nothing here takes text from anywhere: Paste goes
    /// through the same guard as Ctrl+Shift+V, and Copy sends the selection
    /// to the clipboard only when there is one.
    pub fn menu_item(self: &Rc<Self>, item: &str) {
        self.win.present();
        match item {
            "file.new_tab" => self.new_tab_here(None),
            "file.close" => self.close_current(),
            "edit.copy" => {
                if let Some(p) = self.current_tab().and_then(|t| t.focused_pane())
                    && p.term.has_selection()
                {
                    p.term.copy_clipboard_format(vte4::Format::Text);
                }
            }
            "edit.paste" => {
                if let Some(p) = self.current_tab().and_then(|t| t.focused_pane()) {
                    p.request_paste(false);
                }
            }
            "edit.find" => {
                if let Some(t) = self.current_tab() {
                    t.open_search();
                }
            }
            "view.split_right" => self.split(gtk4::Orientation::Horizontal),
            "view.split_down" => self.split(gtk4::Orientation::Vertical),
            "view.zoom" => self.set_zoom(self.zoom() * ZOOM_STEP),
            "terminal.copy_last_output" => self.copy_last_output(),
            "terminal.copy_command" => self.with_pane(|p| p.copy_block_command()),
            "terminal.rerun" => self.with_pane(|p| p.rerun_block()),
            "terminal.prev_block" => self.jump(-1),
            "terminal.next_block" => self.jump(1),
            "terminal.toggle_ask" => self.with_pane(|p| p.toggle_mode()),
            "terminal.broadcast" => {
                if let Some(t) = self.current_tab() {
                    t.toggle_broadcast();
                }
            }
            _ => {}
        }
    }

    fn split(self: &Rc<Self>, o: gtk4::Orientation) {
        if let Some(t) = self.current_tab() {
            t.split(o);
        }
    }

    /// Ctrl+Shift+W: the focused pane's tab.
    fn close_current(self: &Rc<Self>) {
        if let Some(t) = self.current_tab() {
            self.close_tab(&t);
        }
    }

    fn switch(&self, by: i32) {
        let n = self.notebook.n_pages() as i32;
        if n < 2 {
            return;
        }
        let cur = self.notebook.current_page().unwrap_or(0) as i32;
        self.notebook
            .set_current_page(Some(((cur + by).rem_euclid(n)) as u32));
    }

    /// Ctrl+Shift+Up/Down: the previous or next prompt.
    fn jump(&self, dir: i32) {
        if let Some(p) = self.current_tab().and_then(|t| t.focused_pane()) {
            p.jump(dir);
        }
    }

    /// Runs `f` on the focused pane of the current tab.
    fn with_pane(&self, f: impl Fn(&Rc<crate::pane::Pane>)) {
        if let Some(p) = self.current_tab().and_then(|t| t.focused_pane()) {
            f(&p);
        }
    }

    /// Ctrl+Shift+Y: the last command's output to the clipboard.
    fn copy_last_output(&self) {
        if let Some(p) = self.current_tab().and_then(|t| t.focused_pane()) {
            p.copy_last_output();
        }
    }

    fn focus_dir(&self, d: Dir) {
        if let Some(t) = self.current_tab() {
            t.move_focus(d);
        }
    }
}
