//! العملية الرئيسية: الخلفية + الأشرطة + إعادة التحميل الفوري + أوامر خارجية
use crate::config::{self, Config, Position};
use crate::x11::Wm;
use crate::i18n::{self, tr};
use crate::{menu, notify, panel, style, theme};
use gtk::gdk_pixbuf::{InterpType, Pixbuf};
use gtk::prelude::*;
use std::cell::RefCell;
use std::os::unix::net::{UnixListener, UnixStream};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

#[derive(Default)]
struct State {
    config: Rc<Config>,
    panels: Vec<panel::Built>,
    desktop: Option<gtk::Window>,
    menu: Option<gtk::Window>,
    css: Vec<gtk::CssProvider>,
    stamp: Option<SystemTime>,
}

type Shared = Rc<RefCell<State>>;

pub fn socket_path() -> std::path::PathBuf {
    let display = std::env::var("DISPLAY").unwrap_or_default().replace(['/', ':'], "_");
    gtk::glib::user_runtime_dir().join(format!("vdesk{display}.sock"))
}

fn desktop_window(cfg: &Config, state: &Shared) -> gtk::Window {
    let w = gtk::Window::new(gtk::WindowType::Toplevel);
    w.set_type_hint(gtk::gdk::WindowTypeHint::Desktop);
    w.set_decorated(false);
    w.set_skip_taskbar_hint(true);
    w.set_skip_pager_hint(true);
    let area = crate::screen_area();
    let (width, height) = (area.width(), area.height());
    w.set_size_request(width, height);
    w.move_(area.x(), area.y());

    let d = cfg.desktop.clone();
    let picture: Option<Pixbuf> = (!d.wallpaper.is_empty())
        .then(|| Pixbuf::from_file(&d.wallpaper).map_err(|e| eprintln!("vdesk: wallpaper: {e}")).ok())
        .flatten()
        .and_then(|p| {
            // تكبير يملا الشاشة مع قص الزيادة
            let k = f64::max(width as f64 / p.width() as f64, height as f64 / p.height() as f64);
            p.scale_simple((p.width() as f64 * k).ceil() as i32, (p.height() as f64 * k).ceil() as i32, InterpType::Bilinear)
        });
    let canvas = gtk::DrawingArea::new();
    canvas.connect_draw(move |_, cr| {
        if let Some(p) = &picture {
            cr.set_source_pixbuf(p, ((width - p.width()) / 2) as f64, ((height - p.height()) / 2) as f64);
            let _ = cr.paint();
        } else {
            let g = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, height as f64);
            for (stop, c) in [(0.0, &d.color_top), (1.0, &d.color_bottom)] {
                if let Ok(c) = c.parse::<gtk::gdk::RGBA>() {
                    g.add_color_stop_rgb(stop, c.red(), c.green(), c.blue());
                }
            }
            let _ = cr.set_source(&g);
            let _ = cr.paint();
        }
        gtk::glib::Propagation::Proceed
    });
    canvas.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
    let state = state.clone();
    canvas.connect_button_press_event(move |_, e| {
        if e.button() == 3 {
            let m = gtk::Menu::new();
            let apps = gtk::MenuItem::with_label(tr("Applications", "التطبيقات"));
            let s = state.clone();
            apps.connect_activate(move |_| toggle_menu(&s));
            let set = gtk::MenuItem::with_label(tr("Customize desktop", "تخصيص سطح المكتب"));
            set.connect_activate(|_| crate::open_settings());
            m.append(&apps);
            m.append(&set);
            m.show_all();
            m.popup_at_pointer(Some(e));
        }
        gtk::glib::Propagation::Proceed
    });
    w.add(&canvas);
    w.show_all();
    w
}

fn toggle_menu(state: &Shared) {
    let open = state.borrow_mut().menu.take();
    if let Some(m) = open {
        if m.is_visible() {
            m.close();
            return;
        }
    }
    let (cfg, edge, offset) = {
        let s = state.borrow();
        let cfg = s.config.clone();
        // القائمة تفتح من الشريط اللي فيه زرارها
        let p = cfg.panels.iter().find(|p| p.applets.iter().any(|a| a == "menu")).or(cfg.panels.first());
        let (edge, offset) = p.map_or((Position::Bottom, 0), |p| (p.position, p.size + p.margin + 4));
        (cfg, edge, offset)
    };
    let m = menu::build(cfg, edge, offset);
    let s = state.clone();
    m.connect_delete_event(move |w, _| {
        if let Ok(mut st) = s.try_borrow_mut() {
            if st.menu.as_ref() == Some(w) {
                st.menu = None;
            }
        }
        gtk::glib::Propagation::Proceed
    });
    state.borrow_mut().menu = Some(m);
}

fn reload(state: &Shared, wm: &Rc<Wm>, cfg: Config) {
    let old = std::mem::take(&mut *state.borrow_mut());
    let screen = gtk::gdk::Screen::default().expect("no screen");
    for p in old.css {
        gtk::StyleContext::remove_provider_for_screen(&screen, &p);
    }
    for w in old.panels.into_iter().map(|p| p.window).chain(old.desktop).chain(old.menu) {
        unsafe { w.destroy() };
    }
    let cfg = Rc::new(cfg);
    i18n::set(&cfg.language);
    gtk::Widget::set_default_direction(i18n::direction());
    if let Err(e) = theme::apply(&cfg) {
        eprintln!("vdesk: theme: {e}");
    }
    // قفل تلقائي بعد فترة خمول (xss-lock بيسمع للحدث ده)
    let seconds = (cfg.session.lock_after_minutes * 60).to_string();
    crate::status::spawn("xset", &["s", &seconds]);
    let css = style::apply(&cfg);
    let desktop = desktop_window(&cfg, state);
    let weak = Rc::downgrade(state);
    let toggle: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(s) = weak.upgrade() {
            toggle_menu(&s);
        }
    });
    let panels = cfg.panels.iter().map(|p| panel::build(cfg.clone(), p, wm.clone(), toggle.clone())).collect();
    *state.borrow_mut() = State { config: cfg, panels, desktop: Some(desktop), menu: None, css, stamp: old.stamp };
}

fn modified() -> Option<SystemTime> {
    std::fs::metadata(config::path()).and_then(|m| m.modified()).ok()
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let sock = socket_path();
    if UnixStream::connect(&sock).is_ok() {
        return Err("vdesk is already running".into());
    }
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock)?;
    listener.set_nonblocking(true)?;

    let wm = Wm::connect()?;
    let state: Shared = Rc::default();
    let first = Config::load().unwrap_or_else(|e| {
        eprintln!("vdesk: settings error, using defaults:\n{e}");
        Config::default()
    });
    if !config::path().exists() {
        first.save()?;
    }
    notify::serve();
    reload(&state, &wm, first);
    state.borrow_mut().stamp = modified();

    // تحديث النوافذ والساعة، وأوامر `vdesk menu`
    let s = state.clone();
    gtk::glib::timeout_add_local(Duration::from_millis(250), move || {
        while let Ok((mut c, _)) = listener.accept() {
            let mut text = String::new();
            let _ = c.set_nonblocking(false);
            let _ = c.set_read_timeout(Some(Duration::from_millis(200)));
            let _ = std::io::Read::read_to_string(&mut c, &mut text);
            if text == "menu" {
                toggle_menu(&s);
            }
        }
        // مانقدرش نستعير الحالة وإحنا بنعيد بناءها
        if let Ok(st) = s.try_borrow() {
            st.panels.iter().flat_map(|p| &p.updaters).for_each(|u| u());
        }
        gtk::glib::ControlFlow::Continue
    });

    // إعادة تحميل الإعدادات أول ما الملف يتغير
    let s = state.clone();
    let w = wm.clone();
    gtk::glib::timeout_add_local(Duration::from_millis(500), move || {
        let now = modified();
        if now != s.borrow().stamp {
            s.borrow_mut().stamp = now;
            match Config::load() {
                Ok(c) => reload(&s, &w, c),
                Err(e) => eprintln!("vdesk: settings error, keeping the previous ones:\n{e}"),
            }
        }
        gtk::glib::ControlFlow::Continue
    });

    gtk::main();
    Ok(())
}
