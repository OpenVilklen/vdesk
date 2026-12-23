mod vte;

use gtk::{gdk, glib, prelude::*};
use std::rc::Rc;
use vkit::{tr, Settings};
use vte::Terminal;

struct App {
    window: gtk::Window,
    tabs: gtk::Notebook,
    settings: Settings,
}

impl App {
    fn color(&self, key: &str, default: &str) -> gdk::RGBA {
        self.settings
            .text(key, default)
            .parse()
            .or_else(|_| default.parse())
            .unwrap_or(gdk::RGBA::BLACK)
    }

    fn style(&self, t: &Terminal) {
        t.style(
            &self.settings.text("font", "Monospace 11"),
            self.settings.int("scrollback", 10000),
            &self.color("foreground", "#e6e6e6"),
            &self.color("background", "#1e1e1e"),
        );
    }

    fn current(&self) -> Option<Terminal> {
        self.tabs.nth_page(self.tabs.current_page()).map(Terminal)
    }

    fn close(&self, page: &gtk::Widget) {
        if let Some(n) = self.tabs.page_num(page) {
            self.tabs.remove_page(Some(n));
        }
        match self.tabs.n_pages() {
            0 => gtk::main_quit(),
            n => self.tabs.set_show_tabs(n > 1),
        }
    }

    fn open(self: &Rc<Self>, command: Vec<String>) {
        let t = Terminal::new();
        self.style(&t);
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let argv = if command.is_empty() { vec![shell] } else { command };
        let cwd = std::env::current_dir().unwrap_or_else(|_| glib::home_dir());
        t.spawn(&cwd.to_string_lossy(), &argv);

        let title = format!("{} {}", tr("Terminal", "طرفية"), self.tabs.n_pages() + 1);
        let n = self.tabs.append_page(&t.0, Some(&gtk::Label::new(Some(&title))));
        self.tabs.set_tab_reorderable(&t.0, true);
        let app = Rc::clone(self);
        let page = t.0.clone();
        t.on_exit(move || app.close(&page));
        t.0.show();
        self.tabs.set_show_tabs(self.tabs.n_pages() > 1);
        self.tabs.set_current_page(Some(n));
        t.focus();
    }

    fn preferences(self: &Rc<Self>) {
        let dialog = gtk::Dialog::with_buttons(
            Some(tr("Preferences", "التفضيلات")),
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            &[
                (tr("Cancel", "إلغاء"), gtk::ResponseType::Cancel),
                (tr("Save", "حفظ"), gtk::ResponseType::Accept),
            ],
        );
        let grid = gtk::Grid::builder().row_spacing(8).column_spacing(12).margin(12).build();
        let row = |n: i32, label: &str, w: &gtk::Widget| {
            let l = gtk::Label::builder().label(label).halign(gtk::Align::Start).build();
            grid.attach(&l, 0, n, 1, 1);
            grid.attach(w, 1, n, 1, 1);
        };
        let font = gtk::FontButton::with_font(&self.settings.text("font", "Monospace 11"));
        let fg = gtk::ColorButton::with_rgba(&self.color("foreground", "#e6e6e6"));
        let bg = gtk::ColorButton::with_rgba(&self.color("background", "#1e1e1e"));
        let lines = gtk::SpinButton::with_range(100.0, 100000.0, 100.0);
        lines.set_value(self.settings.int("scrollback", 10000) as f64);
        row(0, tr("Font", "الخط"), font.upcast_ref());
        row(1, tr("Text color", "لون النص"), fg.upcast_ref());
        row(2, tr("Background", "الخلفية"), bg.upcast_ref());
        row(3, tr("Scrollback lines", "سطور السجل"), lines.upcast_ref());
        dialog.content_area().add(&grid);
        dialog.show_all();

        if dialog.run() == gtk::ResponseType::Accept {
            if let Some(f) = font.font() {
                self.settings.set_text("font", &f);
            }
            self.settings.set_text("foreground", &fg.rgba().to_string());
            self.settings.set_text("background", &bg.rgba().to_string());
            self.settings.set_int("scrollback", lines.value_as_int());
            if let Err(e) = self.settings.save() {
                eprintln!("vterm: cannot save settings: {e}");
            }
            for page in self.tabs.children() {
                self.style(&Terminal(page));
            }
        }
        // SAFETY: the dialog is not used after this.
        unsafe { dialog.destroy() };
    }

    /// Returns true when the key was a terminal shortcut.
    fn shortcut(self: &Rc<Self>, key: &gdk::EventKey) -> bool {
        use gdk::keys::constants as k;
        let state = key.state();
        if !state.contains(gdk::ModifierType::CONTROL_MASK) {
            return false;
        }
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
        // Use the Latin key so shortcuts work with an Arabic keyboard layout.
        let pressed = gdk::Display::default()
            .and_then(|d| gdk::Keymap::for_display(&d))
            .and_then(|m| {
                m.translate_keyboard_state(
                    key.hardware_keycode() as u32, gdk::ModifierType::empty(), 0)
            })
            .map(|r| gdk::keys::Key::from(r.0))
            .unwrap_or_else(|| key.keyval());
        let Some(t) = self.current() else { return false };
        match pressed {
            k::t if shift => self.open(Vec::new()),
            k::w if shift => self.close(&t.0),
            k::c if shift => t.copy(),
            k::v if shift => t.paste(),
            k::p if shift => self.preferences(),
            k::equal | k::plus | k::KP_Add => t.zoom(Some(0.1)),
            k::minus | k::KP_Subtract => t.zoom(Some(-0.1)),
            k::_0 | k::KP_0 => t.zoom(None),
            _ => return false,
        }
        true
    }
}

fn main() {
    if let Err(e) = vkit::init("vterm") {
        eprintln!("vterm: cannot start the graphical interface: {e}");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("Terminal", "الطرفية"));
    window.set_default_size(820, 500);
    window.set_icon_name(Some("utilities-terminal"));
    let tabs = gtk::Notebook::new();
    tabs.set_scrollable(true);
    tabs.set_show_border(false);
    window.add(&tabs);

    let app = Rc::new(App { window, tabs, settings: Settings::load("vterm") });
    let a = Rc::clone(&app);
    app.window.connect_key_press_event(move |_, key| {
        if a.shortcut(key) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    app.tabs.connect_switch_page(|_, page, _| {
        let t = Terminal(page.clone());
        glib::idle_add_local_once(move || t.focus());
    });
    app.window.connect_destroy(|_| gtk::main_quit());

    // `vterm -e cmd args...` runs a command instead of the shell.
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "-e") {
        args.remove(0);
    }
    app.window.show_all();
    app.open(args);
    gtk::main();
}
