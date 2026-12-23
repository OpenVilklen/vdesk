//! Shared base for vdesk apps: language, settings and window style.
use gtk::{gdk, glib, prelude::*};
use std::{fs, path::PathBuf};

/// True when the desktop setting, or else the system language, is Arabic.
pub fn is_arabic() -> bool {
    let chosen = fs::read_to_string(glib::user_config_dir().join("vdesk/config.toml"))
        .unwrap_or_default()
        .lines()
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| Some(l.strip_prefix("language")?.trim_start().strip_prefix('=')?.trim().trim_matches('"').to_string()));
    match chosen.as_deref() {
        Some("ar") => true,
        Some("en") => false,
        _ => ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .is_some_and(|l| l.starts_with("ar")),
    }
}

/// Pick the English or Arabic text according to the system language.
pub fn tr(en: &'static str, ar: &'static str) -> &'static str {
    if is_arabic() { ar } else { en }
}

/// Start GTK with the right text direction. The GTK theme is the system one,
/// so apps follow whatever theme the desktop sets.
pub fn init(app: &str) -> Result<(), glib::BoolError> {
    glib::set_prgname(Some(app));
    gtk::init()?;
    gtk::Widget::set_default_direction(if is_arabic() {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    });
    let css = gtk::CssProvider::new();
    if css.load_from_data(b"notebook tab { padding: 2px 8px; }").is_ok() {
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
    }
    Ok(())
}

fn path(app: &str) -> PathBuf {
    glib::user_config_dir().join("vdesk").join(format!("{app}.ini"))
}

/// Per-app settings stored in ~/.config/vdesk/<app>.ini
pub struct Settings {
    app: String,
    file: glib::KeyFile,
}

impl Settings {
    pub fn load(app: &str) -> Self {
        let file = glib::KeyFile::new();
        // A missing file simply means default values.
        let _ = file.load_from_file(path(app), glib::KeyFileFlags::NONE);
        Self { app: app.into(), file }
    }
    pub fn text(&self, key: &str, default: &str) -> String {
        self.file.string("main", key).map(|s| s.to_string()).unwrap_or_else(|_| default.into())
    }
    pub fn int(&self, key: &str, default: i32) -> i32 {
        self.file.integer("main", key).unwrap_or(default)
    }
    pub fn set_text(&self, key: &str, value: &str) {
        self.file.set_string("main", key, value);
    }
    pub fn set_int(&self, key: &str, value: i32) {
        self.file.set_integer("main", key, value);
    }
    pub fn save(&self) -> std::io::Result<()> {
        let p = path(&self.app);
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(p, self.file.to_data().as_str())
    }
}

/// Ask a yes/no question. Returns true only on an explicit "yes".
pub fn confirm(parent: &gtk::Window, question: &str) -> bool {
    let d = gtk::MessageDialog::new(
        Some(parent), gtk::DialogFlags::MODAL, gtk::MessageType::Question,
        gtk::ButtonsType::None, question);
    d.add_button(tr("No", "لا"), gtk::ResponseType::No);
    d.add_button(tr("Yes", "نعم"), gtk::ResponseType::Yes);
    let answer = d.run() == gtk::ResponseType::Yes;
    // SAFETY: the dialog is not used after this.
    unsafe { d.destroy() };
    answer
}

/// Show an error message.
pub fn error(parent: &gtk::Window, message: &str) {
    let d = gtk::MessageDialog::new(
        Some(parent), gtk::DialogFlags::MODAL, gtk::MessageType::Error,
        gtk::ButtonsType::None, message);
    d.add_button(tr("Close", "إغلاق"), gtk::ResponseType::Close);
    d.run();
    // SAFETY: the dialog is not used after this.
    unsafe { d.destroy() };
}

/// A toolbar button with a themed icon and a tooltip.
pub fn button(bar: &gtk::Box, icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::SmallToolbar);
    b.set_tooltip_text(Some(tip));
    b.set_relief(gtk::ReliefStyle::None);
    bar.pack_start(&b, false, false, 0);
    b
}

/// Run a command, sending its output line by line to `line`, then call `done`.
/// `input` is written to its standard input (used for passwords).
pub fn stream<L: Fn(&str) + 'static, D: FnOnce(bool) + 'static>(
    argv: &[&str], input: Option<&str>, line: L, done: D) {
    use gtk::gio::{self, prelude::*};
    let args: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
    let flags = gio::SubprocessFlags::STDIN_PIPE
        | gio::SubprocessFlags::STDOUT_PIPE
        | gio::SubprocessFlags::STDERR_MERGE;
    let child = match gio::Subprocess::newv(&args, flags) {
        Ok(c) => c,
        Err(e) => {
            line(&e.to_string());
            return done(false);
        }
    };
    if let Some(pipe) = child.stdin_pipe() {
        if let Some(text) = input {
            let _ = pipe.write_all(text.as_bytes(), gio::Cancellable::NONE);
        }
        let _ = pipe.close(gio::Cancellable::NONE);
    }
    let Some(out) = child.stdout_pipe() else { return done(false) };
    let reader = gio::DataInputStream::new(&out);
    glib::spawn_future_local(async move {
        while let Ok(bytes) = reader.read_line_future(glib::Priority::DEFAULT).await {
            // An empty result with nothing left means end of output.
            if bytes.is_empty() && reader.available() == 0 {
                if reader.fill_future(1, glib::Priority::DEFAULT).await.map_or(true, |n| n == 0) {
                    break;
                }
                continue;
            }
            line(&String::from_utf8_lossy(&bytes));
        }
        done(child.wait_future().await.is_ok() && child.is_successful());
    });
}

/// A read-only log view and a function that appends a line to it.
pub fn log_view() -> (gtk::ScrolledWindow, std::rc::Rc<dyn Fn(&str)>) {
    let view = gtk::TextView::builder().editable(false).monospace(true).build();
    let scroll = gtk::ScrolledWindow::builder().child(&view).min_content_height(140).build();
    let append = std::rc::Rc::new(move |s: &str| {
        if let Some(b) = view.buffer() {
            b.insert(&mut b.end_iter(), &format!("{s}\n"));
            view.scroll_to_iter(&mut b.end_iter(), 0.0, false, 0.0, 0.0);
        }
    });
    (scroll, append)
}
