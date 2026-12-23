use gtk::{gdk, gdk_pixbuf::Pixbuf, glib, prelude::*};
use std::{path::PathBuf, time::Duration};
use vkit::{error, tr};

fn grab() -> Option<Pixbuf> {
    let root = gdk::Screen::default()?.root_window()?;
    root.pixbuf(0, 0, root.width(), root.height())
}

fn save(p: &Pixbuf) -> Result<PathBuf, String> {
    let dir = glib::user_special_dir(glib::UserDirectory::Pictures).unwrap_or_else(glib::home_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = glib::DateTime::now_local()
        .and_then(|d| d.format("%Y-%m-%d_%H-%M-%S"))
        .map_err(|e| e.to_string())?;
    let mut path = dir.join(format!("screenshot_{stamp}.png"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("screenshot_{stamp}_{n}.png"));
        n += 1;
    }
    p.savev(&path, "png", &[]).map_err(|e| e.to_string())?;
    Ok(path)
}

fn main() {
    if let Err(e) = vkit::init("vshot") {
        eprintln!("vshot: {e}");
        std::process::exit(1);
    }
    // `vshot --now` saves immediately, for a keyboard shortcut.
    if std::env::args().any(|a| a == "--now") {
        match grab().ok_or_else(|| "capture failed".to_string()).and_then(|p| save(&p)) {
            Ok(p) => println!("{}", p.display()),
            Err(e) => {
                eprintln!("vshot: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("Screenshot", "لقطة الشاشة"));
    window.set_icon_name(Some("applets-screenshooter"));
    window.set_resizable(false);
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(8).margin(16).build();
    let delay = gtk::SpinButton::with_range(0.0, 30.0, 1.0);
    let take = gtk::Button::with_label(tr("Take screenshot", "التقط"));
    let copy = gtk::CheckButton::with_label(tr("Copy to clipboard", "نسخ للحافظة"));
    let status = gtk::Label::builder().selectable(true).wrap(true).max_width_chars(40).build();
    grid.attach(&gtk::Label::new(Some(tr("Delay (seconds)", "التأخير (ثوان)"))), 0, 0, 1, 1);
    grid.attach(&delay, 1, 0, 1, 1);
    grid.attach(&copy, 0, 1, 2, 1);
    grid.attach(&take, 0, 2, 2, 1);
    grid.attach(&status, 0, 3, 2, 1);
    window.add(&grid);
    let w = window.clone();
    take.connect_clicked(move |_| {
        w.hide();
        let (w, status, copy) = (w.clone(), status.clone(), copy.clone());
        // The extra 300 ms lets our own window disappear first.
        let wait = Duration::from_millis(300 + delay.value_as_int() as u64 * 1000);
        glib::timeout_add_local_once(wait, move || {
            let shot = grab();
            w.show();
            let Some(p) = shot else {
                return error(&w, tr("Capture failed", "فشل التصوير"));
            };
            if copy.is_active() {
                gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_image(&p);
            }
            match save(&p) {
                Ok(path) => status.set_text(&path.to_string_lossy()),
                Err(e) => error(&w, &e),
            }
        });
    });
    window.connect_destroy(|_| gtk::main_quit());
    window.show_all();
    gtk::main();
}
