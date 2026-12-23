mod apps;
mod config;
mod i18n;
mod menu;
mod notify;
mod panel;
mod settings;
mod shell;
mod status;
mod style;
mod theme;
mod tray;
mod x11;

use gtk::prelude::*;
use i18n::tr;
use std::io::Write;
use std::os::unix::process::CommandExt;

/// مساحة الشاشة الأساسية
pub fn screen_area() -> gtk::gdk::Rectangle {
    gtk::gdk::Display::default()
        .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
        .map(|m| m.geometry())
        .unwrap_or(gtk::gdk::Rectangle::new(0, 0, 1280, 720))
}

/// يسمح بالشفافية (محتاج compositor زي picom)
pub fn enable_alpha(w: &gtk::Window) {
    if let Some(v) = gtk::prelude::WidgetExt::screen(w).and_then(|s| s.rgba_visual()) {
        w.set_visual(Some(&v));
    }
}

pub fn open_settings() {
    let exe = std::env::current_exe().unwrap_or_else(|_| "vdesk".into());
    status::spawn(&exe.to_string_lossy(), &["settings"]);
}

/// exec مش spawn: xss-lock محتاج يفضل متابع عملية القفل نفسها
fn lock(cfg: &config::Config) -> std::io::Error {
    if !cfg.session.lock_command.is_empty() {
        return std::process::Command::new("sh").args(["-c", &cfg.session.lock_command]).exec();
    }
    let color = theme::palette(cfg).base.trim_start_matches('#').to_string();
    std::process::Command::new("i3lock").args(["--nofork", "--ignore-empty-password", "--show-failed-attempts", "--color", &color]).exec()
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let cfg = config::Config::load().unwrap_or_default();
    i18n::set(&cfg.language);
    match arg.as_str() {
        "menu" => {
            let ok = std::os::unix::net::UnixStream::connect(shell::socket_path()).and_then(|mut s| s.write_all(b"menu"));
            if ok.is_err() {
                eprintln!("{}", tr("vdesk is not running", "vdesk مش شغال"));
                std::process::exit(1);
            }
            return;
        }
        "lock" => {
            eprintln!("vdesk: lock: {}", lock(&cfg));
            std::process::exit(1);
        }
        // توليد ملفات الثيم قبل ما openbox يبدأ
        "theme" => {
            if let Err(e) = theme::apply(&cfg) {
                eprintln!("vdesk: theme: {e}");
                std::process::exit(1);
            }
            return;
        }
        "" | "settings" => {}
        _ => {
            eprintln!("usage: vdesk [settings|menu|lock|theme]");
            std::process::exit(2);
        }
    }
    if gtk::init().is_err() {
        eprintln!("vdesk: no X display");
        std::process::exit(1);
    }
    gtk::Widget::set_default_direction(i18n::direction());
    if arg == "settings" {
        settings::run();
    } else if let Err(e) = shell::run() {
        eprintln!("vdesk: {e}");
        std::process::exit(1);
    }
}
