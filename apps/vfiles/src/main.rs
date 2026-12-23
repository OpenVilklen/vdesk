use gtk::{gdk, gdk_pixbuf::Pixbuf, gio, glib, prelude::*};
use std::{cell::RefCell, fs, io, path::{Path, PathBuf}, rc::Rc};
use vkit::{button, confirm, error, tr};

struct State {
    dir: PathBuf,
    back: Vec<PathBuf>,
    hidden: bool,
    clip: Option<(PathBuf, bool)>, // path, cut
}

struct App {
    window: gtk::Window,
    view: gtk::IconView,
    store: gtk::ListStore,
    location: gtk::Entry,
    state: RefCell<State>,
}

/// Copy a file, link or directory tree. Never overwrites.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let meta = from.symlink_metadata()?;
    if meta.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        fs::set_permissions(to, meta.permissions())
    } else if meta.is_file() {
        fs::copy(from, to).map(drop)
    } else {
        Err(io::ErrorKind::Unsupported.into())
    }
}

fn paste(from: &Path, to: &Path, cut: bool) -> io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let parent = to.parent().unwrap_or(Path::new("/")).canonicalize()?;
    if from.is_dir() && !from.is_symlink() && parent.starts_with(from.canonicalize()?) {
        return Err(io::Error::other(tr(
            "Cannot put a folder inside itself", "لا يمكن وضع مجلد داخل نفسه")));
    }
    if !cut {
        return copy_tree(from, to);
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Different filesystem: delete the source only after a complete copy.
    copy_tree(from, to)?;
    if from.is_dir() && !from.is_symlink() {
        fs::remove_dir_all(from)
    } else {
        fs::remove_file(from)
    }
}

impl App {
    fn reload(&self) {
        let (dir, hidden) = {
            let s = self.state.borrow();
            (s.dir.clone(), s.hidden)
        };
        self.location.set_text(&dir.to_string_lossy());
        self.window.set_title(&format!(
            "{} — {}", tr("Files", "الملفات"), dir.display()));
        self.store.clear();
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => return error(&self.window, &e.to_string()),
        };
        let mut list: Vec<(bool, String, PathBuf)> = entries
            .flatten()
            .map(|e| {
                let p = e.path();
                (!p.is_dir(), e.file_name().to_string_lossy().into_owned(), p)
            })
            .filter(|(_, n, _)| hidden || !n.starts_with('.'))
            .collect();
        list.sort_by_key(|(file, name, _)| (*file, name.to_lowercase()));
        let theme = gtk::IconTheme::default();
        for (file, name, path) in list {
            let icon = if file { "text-x-generic" } else { "folder" };
            let pix = theme.as_ref().and_then(|t| {
                t.load_icon(icon, 48, gtk::IconLookupFlags::FORCE_SIZE).ok().flatten()
            });
            // The path is stored as raw OsStr so non UTF-8 names still work.
            let row = self.store.insert_with_values(None, &[(0, &pix), (1, &name)]);
            self.store.set(&row, &[(2, &path)]);
        }
    }

    fn go(&self, to: PathBuf) {
        if !to.is_dir() {
            return error(&self.window, tr("Not a folder", "ليس مجلدا"));
        }
        {
            let mut s = self.state.borrow_mut();
            let old = std::mem::replace(&mut s.dir, to);
            s.back.push(old);
        }
        self.reload();
    }

    fn path_at(&self, p: &gtk::TreePath) -> Option<PathBuf> {
        let it = self.store.iter(p)?;
        self.store.value(&it, 2).get().ok()
    }

    fn selected(&self) -> Option<PathBuf> {
        self.view.selected_items().first().and_then(|p| self.path_at(p))
    }

    fn open(&self, path: PathBuf) {
        if path.is_dir() {
            return self.go(path);
        }
        let uri = gio::File::for_path(&path).uri();
        if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE) {
            error(&self.window, &e.to_string());
        }
    }

    fn ask_name(&self, title: &str, initial: &str) -> Option<String> {
        let d = gtk::Dialog::with_buttons(
            Some(title), Some(&self.window), gtk::DialogFlags::MODAL,
            &[(tr("Cancel", "إلغاء"), gtk::ResponseType::Cancel),
              (tr("OK", "موافق"), gtk::ResponseType::Accept)]);
        let e = gtk::Entry::builder().text(initial).activates_default(true).margin(12).build();
        d.content_area().add(&e);
        d.set_default_response(gtk::ResponseType::Accept);
        d.show_all();
        let ok = d.run() == gtk::ResponseType::Accept;
        let name = e.text().to_string();
        // SAFETY: the dialog is not used after this.
        unsafe { d.destroy() };
        if !ok || name.is_empty() {
            return None;
        }
        if name.contains('/') || name == "." || name == ".." {
            error(&self.window, tr("Invalid name", "اسم غير صالح"));
            return None;
        }
        Some(name)
    }

    fn report(&self, r: io::Result<()>) {
        if let Err(e) = r {
            error(&self.window, &e.to_string());
        }
        self.reload();
    }

    fn new_folder(&self) {
        if let Some(n) = self.ask_name(tr("New folder", "مجلد جديد"), "") {
            let p = self.state.borrow().dir.join(n);
            self.report(fs::create_dir(p));
        }
    }

    fn rename(&self) {
        let Some(old) = self.selected() else { return };
        let current = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(n) = self.ask_name(tr("Rename", "إعادة تسمية"), &current) {
            if n == current {
                return;
            }
            let new = old.with_file_name(n);
            let r = if new.symlink_metadata().is_ok() {
                Err(io::ErrorKind::AlreadyExists.into())
            } else {
                fs::rename(&old, &new)
            };
            self.report(r);
        }
    }

    fn trash(&self) {
        let Some(p) = self.selected() else { return };
        let q = format!("{}\n{}", tr("Move to trash?", "نقل إلى سلة المهملات؟"), p.display());
        if confirm(&self.window, &q) {
            let r = gio::File::for_path(&p)
                .trash(gio::Cancellable::NONE)
                .map_err(|e| io::Error::other(e.to_string()));
            self.report(r);
        }
    }

    fn copy(&self, cut: bool) {
        if let Some(p) = self.selected() {
            self.state.borrow_mut().clip = Some((p, cut));
        }
    }

    fn paste(self: &Rc<Self>) {
        let (clip, dir) = {
            let s = self.state.borrow();
            (s.clip.clone(), s.dir.clone())
        };
        let Some((from, cut)) = clip else { return };
        let Some(name) = from.file_name() else { return };
        let to = dir.join(name);
        // Copy in a thread so the window stays responsive.
        let job = gio::spawn_blocking(move || paste(&from, &to, cut));
        let app = Rc::clone(self);
        self.window.set_sensitive(false);
        glib::spawn_future_local(async move {
            let r = job.await.unwrap_or_else(|_| Err(io::Error::other("copy failed")));
            app.window.set_sensitive(true);
            if cut && r.is_ok() {
                app.state.borrow_mut().clip = None;
            }
            app.report(r);
        });
    }
}

fn main() {
    if let Err(e) = vkit::init("vfiles") {
        eprintln!("vfiles: {e}");
        std::process::exit(1);
    }
    let dir = std::env::args_os().nth(1).map(PathBuf::from)
        .and_then(|p| p.canonicalize().ok()).filter(|p| p.is_dir())
        .unwrap_or_else(glib::home_dir);
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(820, 500);
    window.set_icon_name(Some("system-file-manager"));
    let store = gtk::ListStore::new(&[
        Pixbuf::static_type(), String::static_type(), PathBuf::static_type()]);
    let view = gtk::IconView::with_model(&store);
    view.set_pixbuf_column(0);
    view.set_text_column(1);
    view.set_item_width(96);
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let back = button(&bar, "go-previous", tr("Back", "رجوع"));
    let up = button(&bar, "go-up", tr("Up", "للأعلى"));
    let home = button(&bar, "go-home", tr("Home", "المنزل"));
    let new = button(&bar, "folder-new", tr("New folder", "مجلد جديد"));
    let hidden = gtk::ToggleButton::with_label(tr("Hidden", "المخفية"));
    bar.pack_start(&hidden, false, false, 0);
    let location = gtk::Entry::new();
    bar.pack_start(&location, true, true, 4);
    let scroll = gtk::ScrolledWindow::builder().child(&view).build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.pack_start(&bar, false, false, 2);
    root.pack_start(&scroll, true, true, 0);
    window.add(&root);

    let app = Rc::new(App {
        window, view, store, location,
        state: RefCell::new(State { dir, back: Vec::new(), hidden: false, clip: None }),
    });
    let a = app.clone();
    back.connect_clicked(move |_| {
        let previous = a.state.borrow_mut().back.pop();
        if let Some(p) = previous {
            a.state.borrow_mut().dir = p;
            a.reload();
        }
    });
    let a = app.clone();
    up.connect_clicked(move |_| {
        let parent = a.state.borrow().dir.parent().map(Path::to_path_buf);
        if let Some(p) = parent {
            a.go(p);
        }
    });
    let a = app.clone();
    home.connect_clicked(move |_| a.go(glib::home_dir()));
    let a = app.clone();
    new.connect_clicked(move |_| a.new_folder());
    let a = app.clone();
    hidden.connect_toggled(move |t| {
        a.state.borrow_mut().hidden = t.is_active();
        a.reload();
    });
    let a = app.clone();
    app.location.connect_activate(move |e| a.go(PathBuf::from(e.text().as_str())));
    let a = app.clone();
    app.view.connect_item_activated(move |_, p| {
        if let Some(path) = a.path_at(p) {
            a.open(path);
        }
    });
    let a = app.clone();
    app.view.connect_key_press_event(move |_, k| {
        use gdk::keys::constants as key;
        let ctrl = k.state().contains(gdk::ModifierType::CONTROL_MASK);
        match k.keyval() {
            key::F2 => a.rename(),
            key::Delete => a.trash(),
            key::BackSpace => {
                let parent = a.state.borrow().dir.parent().map(Path::to_path_buf);
                if let Some(p) = parent { a.go(p) }
            }
            key::c if ctrl => a.copy(false),
            key::x if ctrl => a.copy(true),
            key::v if ctrl => a.paste(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    app.window.connect_destroy(|_| gtk::main_quit());
    app.reload();
    app.window.show_all();
    app.view.grab_focus();
    gtk::main();
}
