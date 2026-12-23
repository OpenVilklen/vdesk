//! قائمة التطبيقات بشكل Cinnamon: شريط جانبي + أقسام + تطبيقات + بحث
use crate::apps::{self, App};
use crate::config::{Config, Position};
use crate::i18n::tr;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

fn icon_button(icon: &str, size: i32, tip: &str) -> gtk::Button {
    let b = gtk::Button::new();
    let img = gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Dnd);
    img.set_pixel_size(size);
    b.set_image(Some(&img));
    b.set_tooltip_text(Some(tip));
    b.set_relief(gtk::ReliefStyle::None);
    b
}

fn row(app: &App, cfg: &Config, window: &gtk::Window) -> gtk::Button {
    let b = gtk::Button::new();
    b.set_relief(gtk::ReliefStyle::None);
    let h = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    h.add(&app.image(cfg.menu.icon_size));
    let v = gtk::Box::new(gtk::Orientation::Vertical, 0);
    v.set_valign(gtk::Align::Center);
    let name = gtk::Label::new(Some(&app.name));
    name.set_xalign(0.0);
    v.add(&name);
    if cfg.menu.show_descriptions && !app.description.is_empty() {
        let d = gtk::Label::new(Some(&app.description));
        d.set_xalign(0.0);
        d.set_ellipsize(gtk::pango::EllipsizeMode::End);
        d.set_max_width_chars(30);
        d.style_context().add_class("dim");
        v.add(&d);
    }
    h.pack_start(&v, true, true, 0);
    b.add(&h);
    let (app, window) = (app.clone(), window.clone());
    b.connect_clicked(move |_| {
        app.launch();
        window.close();
    });
    b
}

fn fill(list: &gtk::Box, shown: &[App], cfg: &Config, window: &gtk::Window) {
    for child in list.children() {
        // destroy عشان الذاكرة تتحرر فعلاً
        unsafe { child.destroy() };
    }
    for app in shown {
        list.add(&row(app, cfg, window));
    }
    list.show_all();
}

pub fn build(cfg: Rc<Config>, edge: Position, offset: i32) -> gtk::Window {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_decorated(false);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_keep_above(true);
    window.set_type_hint(gtk::gdk::WindowTypeHint::Dialog);
    window.set_default_size(cfg.menu.width, cfg.menu.height);
    window.set_widget_name("vdesk-menu");
    crate::enable_alpha(&window);

    let all = Rc::new(apps::all());
    let shown: Rc<RefCell<Vec<App>>> = Rc::new(RefCell::new(all.as_ref().clone()));

    let outer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    outer.style_context().add_class("menu-body");

    // الشريط الجانبي: المفضلة وأزرار الطاقة
    let side = gtk::Box::new(gtk::Orientation::Vertical, 4);
    side.style_context().add_class("sidebar");
    for id in &cfg.menu.favorites {
        if let Some(app) = all.iter().find(|a| &a.id == id) {
            let b = gtk::Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            b.set_tooltip_text(Some(&app.name));
            b.set_image(Some(&app.image(32)));
            let (app, w) = (app.clone(), window.clone());
            b.connect_clicked(move |_| {
                app.launch();
                w.close();
            });
            side.add(&b);
        }
    }
    let settings = icon_button("preferences-system", 24, tr("Desktop settings", "إعدادات سطح المكتب"));
    let w = window.clone();
    settings.connect_clicked(move |_| {
        crate::open_settings();
        w.close();
    });
    let lock = icon_button("system-lock-screen", 24, tr("Lock screen", "قفل الشاشة"));
    let w = window.clone();
    lock.connect_clicked(move |_| {
        w.close();
        crate::status::spawn("vdesk", &["lock"]);
    });
    let se = &cfg.session;
    let logout = icon_button("system-log-out", 24, tr("Log out", "تسجيل الخروج"));
    let cmd = se.logout_command.clone();
    logout.connect_clicked(move |_| confirm(tr("Log out?", "تسجيل الخروج؟"), cmd.clone()));
    let reboot = icon_button("system-reboot", 24, tr("Restart", "إعادة التشغيل"));
    let cmd = se.reboot_command.clone();
    reboot.connect_clicked(move |_| confirm(tr("Restart the computer?", "إعادة تشغيل الجهاز؟"), cmd.clone()));
    let off = icon_button("system-shutdown", 24, tr("Shut down", "إيقاف التشغيل"));
    let cmd = se.poweroff_command.clone();
    off.connect_clicked(move |_| confirm(tr("Shut down the computer?", "إيقاف تشغيل الجهاز؟"), cmd.clone()));
    for b in [&off, &reboot, &logout, &lock, &settings] {
        side.pack_end(b, false, false, 0);
    }
    outer.pack_start(&side, false, false, 0);

    let main = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(tr("Search...", "ابحث...")));
    main.pack_start(&search, false, false, 0);

    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);

    if cfg.menu.show_categories {
        let cats = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let mut entries = vec![("", "All applications", "كل التطبيقات", "view-app-grid")];
        entries.extend(apps::CATEGORIES.iter().copied().filter(|c| all.iter().any(|a| a.categories.split(';').any(|x| x == c.0))));
        for (key, en, ar, icon) in entries {
            let b = gtk::Button::new();
            b.set_relief(gtk::ReliefStyle::None);
            let h = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            h.add(&gtk::Image::from_icon_name(Some(icon), gtk::IconSize::LargeToolbar));
            h.add(&gtk::Label::new(Some(tr(en, ar))));
            b.add(&h);
            let (all, shown, list, cfg, window, search) = (all.clone(), shown.clone(), list.clone(), cfg.clone(), window.clone(), search.clone());
            b.connect_clicked(move |_| {
                search.set_text("");
                let next: Vec<App> = all.iter().filter(|a| key.is_empty() || a.categories.split(';').any(|x| x == key)).cloned().collect();
                fill(&list, &next, &cfg, &window);
                *shown.borrow_mut() = next;
            });
            cats.add(&b);
        }
        let s = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        s.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        s.add(&cats);
        columns.pack_start(&s, false, false, 0);
    }

    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.add(&list);
    columns.pack_start(&scroll, true, true, 0);
    main.pack_start(&columns, true, true, 0);
    outer.pack_start(&main, true, true, 0);
    window.add(&outer);
    fill(&list, &shown.borrow(), &cfg, &window);

    {
        let (all, shown, list, cfg, window) = (all.clone(), shown.clone(), list.clone(), cfg.clone(), window.clone());
        search.connect_changed(move |e| {
            let q = e.text();
            if q.is_empty() {
                return;
            }
            let next: Vec<App> = all.iter().filter(|a| a.matches(&q)).cloned().collect();
            fill(&list, &next, &cfg, &window);
            *shown.borrow_mut() = next;
        });
    }
    // Enter يشغّل أول نتيجة
    {
        let (shown, window) = (shown.clone(), window.clone());
        search.connect_activate(move |_| {
            if let Some(app) = shown.borrow().first() {
                app.launch();
                window.close();
            }
        });
    }
    window.connect_key_press_event(|w, ev| {
        if ev.keyval() == gtk::gdk::keys::constants::Escape {
            w.close();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    window.connect_focus_out_event(|w, _| {
        w.close();
        gtk::glib::Propagation::Proceed
    });

    let area = crate::screen_area();
    let (wd, ht) = (cfg.menu.width, cfg.menu.height);
    let start = if crate::i18n::rtl() { area.width() - wd } else { 0 };
    let (x, y) = match edge {
        // القائمة تفتح من ناحية زرارها: يمين في العربي وشمال في الإنجليزي
        Position::Bottom => (area.x() + start, area.y() + area.height() - offset - ht),
        Position::Top => (area.x() + start, area.y() + offset),
        Position::Left => (area.x() + offset, area.y()),
        Position::Right => (area.x() + area.width() - offset - wd, area.y()),
    };
    window.move_(x, y);
    window.show_all();
    window.present();
    search.grab_focus();
    window
}

fn confirm(question: &str, command: String) {
    let d = gtk::MessageDialog::new(None::<&gtk::Window>, gtk::DialogFlags::MODAL, gtk::MessageType::Question, gtk::ButtonsType::None, question);
    d.add_button(tr("Cancel", "إلغاء"), gtk::ResponseType::No);
    d.add_button(tr("Yes", "أيوه"), gtk::ResponseType::Yes);
    d.connect_response(move |d, r| {
        if r == gtk::ResponseType::Yes {
            crate::status::spawn("sh", &["-c", &command]);
        }
        d.close();
    });
    d.show_all();
}
