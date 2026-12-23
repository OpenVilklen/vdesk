mod pam;

use gtk::{gdk, gio, glib, prelude::*};
use std::{cell::Cell, rc::Rc};
use vkit::tr;

fn main() {
    if let Err(e) = vkit::init("vlock") {
        eprintln!("vlock: {e}");
        std::process::exit(1);
    }
    // Without its PAM file the lock could never be opened.
    if !std::path::Path::new("/etc/pam.d/vlock").exists() {
        eprintln!("vlock: /etc/pam.d/vlock is missing, not locking");
        std::process::exit(1);
    }
    let user = glib::user_name().to_string_lossy().into_owned();
    // A popup window bypasses the window manager.
    let window = gtk::Window::new(gtk::WindowType::Popup);
    let Some(screen) = gdk::Screen::default() else { std::process::exit(1) };
    let root_window = screen.root_window();
    let (w, h) = root_window.map(|r| (r.width(), r.height())).unwrap_or((1920, 1080));
    window.set_default_size(w, h);
    window.move_(0, 0);
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10)
        .halign(gtk::Align::Center).valign(gtk::Align::Center).build();
    let name = gtk::Label::new(Some(&user));
    let entry = gtk::Entry::builder().visibility(false).width_chars(24)
        .placeholder_text(tr("Password", "كلمة المرور")).build();
    let status = gtk::Label::new(None);
    column.add(&name);
    column.add(&entry);
    column.add(&status);
    window.add(&column);

    let busy = Rc::new(Cell::new(false));
    entry.connect_activate(move |e| {
        if busy.replace(true) {
            return;
        }
        let password = e.text().to_string();
        e.set_text("");
        status.set_text(tr("Checking…", "جار التحقق…"));
        let user = user.clone();
        let job = gio::spawn_blocking(move || pam::check(&user, &password));
        let (status, busy) = (status.clone(), busy.clone());
        glib::spawn_future_local(async move {
            if job.await.unwrap_or(false) {
                gtk::main_quit();
            } else {
                status.set_text(tr("Wrong password", "كلمة مرور خاطئة"));
                busy.set(false);
            }
        });
    });
    window.show_all();

    // Lock only counts when both keyboard and pointer are grabbed.
    let mut grabbed = false;
    if let (Some(seat), Some(win)) = (gdk::Display::default().and_then(|d| d.default_seat()), window.window()) {
        for _ in 0..50 {
            if seat.grab(&win, gdk::SeatCapabilities::ALL, true, None, None, None) == gdk::GrabStatus::Success {
                grabbed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    if !grabbed {
        eprintln!("vlock: cannot grab the keyboard, the screen is NOT locked");
        std::process::exit(1);
    }
    entry.grab_focus();
    let win = window.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        if let Some(g) = win.window() {
            g.raise();
        }
        glib::ControlFlow::Continue
    });
    gtk::main();
}
