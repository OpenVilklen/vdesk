use gtk::{gdk, gio, glib, prelude::*};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};
use vkit::{button, confirm, error, tr};

/// One edit: where it happened, the text, and whether it was an insertion.
struct Edit { at: i32, text: String, insert: bool }

#[derive(Default)]
struct History { undo: Vec<Edit>, redo: Vec<Edit>, replaying: bool }

impl History {
    fn record(&mut self, e: Edit) {
        if !self.replaying {
            self.undo.push(e);
            self.redo.clear();
        }
    }
}

fn replay(buffer: &gtk::TextBuffer, history: &Rc<RefCell<History>>, undo: bool) {
    let edit = {
        let mut h = history.borrow_mut();
        let e = if undo { h.undo.pop() } else { h.redo.pop() };
        h.replaying = e.is_some();
        e
    };
    let Some(e) = edit else { return };
    let mut start = buffer.iter_at_offset(e.at);
    if e.insert != undo {
        buffer.insert(&mut start, &e.text);
    } else {
        let mut end = buffer.iter_at_offset(e.at + e.text.chars().count() as i32);
        buffer.delete(&mut start, &mut end);
    }
    let mut h = history.borrow_mut();
    h.replaying = false;
    if undo { h.redo.push(e) } else { h.undo.push(e) }
}

struct App {
    window: gtk::Window,
    buffer: gtk::TextBuffer,
    history: Rc<RefCell<History>>,
    path: RefCell<Option<PathBuf>>,
}

impl App {
    fn title(&self) {
        let name = self.path.borrow().as_ref()
            .and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("Untitled", "بدون اسم").into());
        let mark = if self.buffer.is_modified() { "• " } else { "" };
        self.window.set_title(&format!("{mark}{name} — {}", tr("Editor", "المحرر")));
    }

    fn may_discard(&self) -> bool {
        !self.buffer.is_modified()
            || confirm(&self.window, tr("Discard unsaved changes?", "تجاهل التغييرات غير المحفوظة؟"))
    }

    fn set(&self, text: &str, path: Option<PathBuf>) {
        self.history.borrow_mut().replaying = true;
        self.buffer.set_text(text);
        *self.history.borrow_mut() = History::default();
        self.buffer.set_modified(false);
        *self.path.borrow_mut() = path;
        self.title();
    }

    fn load(&self, p: &Path) {
        if !p.exists() {
            return self.set("", Some(p.into()));
        }
        // Refuse non UTF-8 content so saving can never corrupt it.
        match std::fs::read_to_string(p) {
            Ok(t) if !t.contains('\0') => self.set(&t, Some(p.into())),
            Ok(_) => error(&self.window, tr("Not a text file", "ليس ملفا نصيا")),
            Err(e) => error(&self.window, &e.to_string()),
        }
    }

    fn choose(&self, save: bool) -> Option<PathBuf> {
        let (title, action, ok) = if save {
            (tr("Save as", "حفظ باسم"), gtk::FileChooserAction::Save, tr("Save", "حفظ"))
        } else {
            (tr("Open", "فتح"), gtk::FileChooserAction::Open, tr("Open", "فتح"))
        };
        let d = gtk::FileChooserDialog::with_buttons(
            Some(title), Some(&self.window), action,
            &[(tr("Cancel", "إلغاء"), gtk::ResponseType::Cancel), (ok, gtk::ResponseType::Accept)]);
        d.set_do_overwrite_confirmation(true);
        let r = (d.run() == gtk::ResponseType::Accept).then(|| d.filename()).flatten();
        // SAFETY: the dialog is not used after this.
        unsafe { d.destroy() };
        r
    }

    fn save(&self, ask: bool) {
        let current = self.path.borrow().clone();
        let Some(p) = current.filter(|_| !ask).or_else(|| self.choose(true)) else { return };
        let (a, b) = self.buffer.bounds();
        let text = self.buffer.text(&a, &b, true).unwrap_or_default();
        // replace_contents writes a temporary file and renames it into place.
        match gio::File::for_path(&p).replace_contents(
            text.as_bytes(), None, false, gio::FileCreateFlags::NONE, gio::Cancellable::NONE)
        {
            Ok(_) => {
                *self.path.borrow_mut() = Some(p);
                self.buffer.set_modified(false);
                self.title();
            }
            Err(e) => error(&self.window, &e.to_string()),
        }
    }

    fn open(&self) {
        if self.may_discard() {
            if let Some(p) = self.choose(false) {
                self.load(&p);
            }
        }
    }
}

fn main() {
    if let Err(e) = vkit::init("vedit") {
        eprintln!("vedit: {e}");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(760, 520);
    window.set_icon_name(Some("accessories-text-editor"));
    let view = gtk::TextView::new();
    view.set_monospace(true);
    view.set_left_margin(6);
    let Some(buffer) = view.buffer() else { std::process::exit(1) };
    let history = Rc::new(RefCell::new(History::default()));
    let h = history.clone();
    buffer.connect_insert_text(move |_, at, text| {
        h.borrow_mut().record(Edit { at: at.offset(), text: text.into(), insert: true });
    });
    let h = history.clone();
    buffer.connect_delete_range(move |b, start, end| {
        let text = b.text(start, end, true).unwrap_or_default().to_string();
        h.borrow_mut().record(Edit { at: start.offset(), text, insert: false });
    });
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let new = button(&bar, "document-new", tr("New", "جديد"));
    let open = button(&bar, "document-open", tr("Open", "فتح"));
    let save = button(&bar, "document-save", tr("Save", "حفظ"));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.pack_start(&bar, false, false, 2);
    root.pack_start(&gtk::ScrolledWindow::builder().child(&view).build(), true, true, 0);
    window.add(&root);
    let app = Rc::new(App { window, buffer, history, path: RefCell::new(None) });

    let a = app.clone();
    new.connect_clicked(move |_| if a.may_discard() { a.set("", None) });
    let a = app.clone();
    open.connect_clicked(move |_| a.open());
    let a = app.clone();
    save.connect_clicked(move |_| a.save(false));
    let a = app.clone();
    app.buffer.connect_modified_changed(move |_| a.title());
    let a = app.clone();
    app.window.connect_key_press_event(move |_, k| {
        if !k.state().contains(gdk::ModifierType::CONTROL_MASK) {
            return glib::Propagation::Proceed;
        }
        // Keycodes keep shortcuts working with an Arabic keyboard layout.
        let shift = k.state().contains(gdk::ModifierType::SHIFT_MASK);
        match k.hardware_keycode() {
            39 => a.save(shift),                                  // S
            32 => a.open(),                                       // O
            52 => replay(&a.buffer, &a.history, !shift),           // Z
            29 => replay(&a.buffer, &a.history, false),            // Y
            57 => if a.may_discard() { a.set("", None) },         // N
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    let a = app.clone();
    app.window.connect_delete_event(move |_, _| {
        if a.may_discard() { glib::Propagation::Proceed } else { glib::Propagation::Stop }
    });
    app.window.connect_destroy(|_| gtk::main_quit());
    app.set("", None);
    app.window.show_all();
    view.grab_focus();
    if let Some(p) = std::env::args_os().nth(1) {
        app.load(Path::new(&p));
    }
    gtk::main();
}
