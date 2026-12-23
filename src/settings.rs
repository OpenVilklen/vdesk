//! برنامج الإعدادات. كل تغيير بيتحفظ ويتطبق فوراً.
use crate::config::{Config, Panel, Position, APPLETS};
use gtk::prelude::*;
use crate::i18n::tr;
use std::cell::RefCell;
use std::rc::Rc;

type Shared = Rc<RefCell<Config>>;

fn save(c: &Shared) {
    if let Err(e) = c.borrow().save() {
        eprintln!("vdesk: save failed: {e}");
    }
}

fn page() -> gtk::Grid {
    let g = gtk::Grid::new();
    g.set_row_spacing(10);
    g.set_column_spacing(16);
    g.set_border_width(16);
    g
}

fn add(g: &gtk::Grid, row: i32, label: &str, w: &impl IsA<gtk::Widget>) {
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    g.attach(&l, 0, row, 1, 1);
    w.set_hexpand(true);
    g.attach(w, 1, row, 1, 1);
}

fn text(c: &Shared, value: &str, set: fn(&mut Config, String)) -> gtk::Entry {
    let e = gtk::Entry::new();
    e.set_text(value);
    let c = c.clone();
    e.connect_changed(move |e| {
        set(&mut c.borrow_mut(), e.text().to_string());
        save(&c);
    });
    e
}

fn number(c: &Shared, value: f64, (min, max, step): (f64, f64, f64), set: fn(&mut Config, f64)) -> gtk::SpinButton {
    let s = gtk::SpinButton::with_range(min, max, step);
    if step < 1.0 {
        s.set_digits(2);
    }
    s.set_value(value);
    let c = c.clone();
    s.connect_value_changed(move |s| {
        set(&mut c.borrow_mut(), s.value());
        save(&c);
    });
    s
}

fn toggle(c: &Shared, value: bool, set: fn(&mut Config, bool)) -> gtk::Switch {
    let s = gtk::Switch::new();
    s.set_active(value);
    s.set_halign(gtk::Align::Start);
    let c = c.clone();
    s.connect_active_notify(move |s| {
        set(&mut c.borrow_mut(), s.is_active());
        save(&c);
    });
    s
}

fn color(c: &Shared, value: &str, set: fn(&mut Config, String)) -> gtk::ColorButton {
    let b = gtk::ColorButton::new();
    if let Ok(rgba) = value.parse::<gtk::gdk::RGBA>() {
        b.set_rgba(&rgba);
    }
    let c = c.clone();
    b.connect_color_set(move |b| {
        let v = b.rgba();
        let f = |x: f64| (x * 255.0).round() as u8;
        set(&mut c.borrow_mut(), format!("#{:02x}{:02x}{:02x}", f(v.red()), f(v.green()), f(v.blue())));
        save(&c);
    });
    b
}

/// محرر الأشرطة: أي عدد، أي مكان، وأي ترتيب للعناصر
fn panels_page(c: &Shared) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_border_width(12);
    rebuild_panels(&root, c);
    root
}

fn rebuild_panels(root: &gtk::Box, c: &Shared) {
    for w in root.children() {
        unsafe { w.destroy() };
    }
    let tabs = gtk::Notebook::new();
    let panels = c.borrow().panels.clone();
    for (i, p) in panels.iter().enumerate() {
        tabs.append_page(&panel_editor(root, c, i, p), Some(&gtk::Label::new(Some(&format!("{} {}", tr("Panel", "شريط"), i + 1)))));
    }
    root.pack_start(&tabs, true, true, 0);
    let new = gtk::Button::with_label(tr("Add panel", "إضافة شريط"));
    let (r, c) = (root.clone(), c.clone());
    new.connect_clicked(move |_| {
        c.borrow_mut().panels.push(Panel { position: Position::Top, size: 32, ..Panel::default() });
        save(&c);
        defer_rebuild(&r, &c);
    });
    root.pack_start(&new, false, false, 0);
    root.show_all();
}

// إعادة البناء بعد انتهاء الحدث الحالي، عشان مانهدمش الزرار وهو شغال
fn defer_rebuild(root: &gtk::Box, c: &Shared) {
    let (r, c) = (root.clone(), c.clone());
    gtk::glib::idle_add_local_once(move || rebuild_panels(&r, &c));
}

fn panel_editor(root: &gtk::Box, c: &Shared, i: usize, p: &Panel) -> gtk::Box {
    let v = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let g = page();
    let pos = gtk::ComboBoxText::new();
    for (id, l) in [("bottom", tr("Bottom", "تحت")), ("top", tr("Top", "فوق")), ("left", tr("Left", "شمال")), ("right", tr("Right", "يمين"))] {
        pos.append(Some(id), l);
    }
    pos.set_active_id(Some(match p.position {
        Position::Top => "top",
        Position::Bottom => "bottom",
        Position::Left => "left",
        Position::Right => "right",
    }));
    let cc = c.clone();
    pos.connect_changed(move |w| {
        cc.borrow_mut().panels[i].position = match w.active_id().as_deref() {
            Some("top") => Position::Top,
            Some("left") => Position::Left,
            Some("right") => Position::Right,
            _ => Position::Bottom,
        };
        save(&cc);
    });
    add(&g, 0, tr("Position", "المكان"), &pos);
    for (row, label, value, min, max, which) in [(1, tr("Thickness", "السُمك"), p.size, 24.0, 128.0, 0), (2, tr("Length %", "الطول %"), p.length, 20.0, 100.0, 1), (3, tr("Edge margin", "البعد عن الحافة"), p.margin, 0.0, 64.0, 2)] {
        let s = gtk::SpinButton::with_range(min, max, 1.0);
        s.set_value(value as f64);
        let cc = c.clone();
        s.connect_value_changed(move |s| {
            {
                let mut cfg = cc.borrow_mut();
                let p = &mut cfg.panels[i];
                let n = s.value() as i32;
                match which {
                    0 => p.size = n,
                    1 => p.length = n,
                    _ => p.margin = n,
                }
            }
            save(&cc);
        });
        add(&g, row, label, &s);
    }
    v.pack_start(&g, false, false, 0);

    // العناصر وترتيبها
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    for (k, a) in p.applets.iter().enumerate() {
        let h = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let name = APPLETS.iter().find(|x| x.0 == a).map_or(a.as_str(), |x| tr(x.1, x.2));
        let l = gtk::Label::new(Some(name));
        l.set_xalign(0.0);
        h.pack_start(&l, true, true, 8);
        for (icon, delta) in [("go-up-symbolic", -1i32), ("go-down-symbolic", 1), ("list-remove-symbolic", 0)] {
            let b = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
            let (r, cc) = (root.clone(), c.clone());
            b.connect_clicked(move |_| {
                {
                    let mut cfg = cc.borrow_mut();
                    let list = &mut cfg.panels[i].applets;
                    if delta == 0 {
                        list.remove(k);
                    } else {
                        let j = k as i32 + delta;
                        if j >= 0 && (j as usize) < list.len() {
                            list.swap(k, j as usize);
                        }
                    }
                }
                save(&cc);
                defer_rebuild(&r, &cc);
            });
            h.pack_start(&b, false, false, 0);
        }
        list.add(&h);
    }
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.add(&list);
    v.pack_start(&scroll, true, true, 0);

    let h = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let pick = gtk::ComboBoxText::new();
    for (id, en, ar) in APPLETS {
        pick.append(Some(id), tr(en, ar));
    }
    pick.set_active(Some(0));
    let plus = gtk::Button::with_label(tr("Add item", "إضافة عنصر"));
    let (r, cc, pk) = (root.clone(), c.clone(), pick.clone());
    plus.connect_clicked(move |_| {
        if let Some(id) = pk.active_id() {
            cc.borrow_mut().panels[i].applets.push(id.to_string());
            save(&cc);
            defer_rebuild(&r, &cc);
        }
    });
    let del = gtk::Button::with_label(tr("Delete panel", "حذف الشريط"));
    del.set_sensitive(c.borrow().panels.len() > 1);
    let (r, cc) = (root.clone(), c.clone());
    del.connect_clicked(move |_| {
        cc.borrow_mut().panels.remove(i);
        save(&cc);
        defer_rebuild(&r, &cc);
    });
    h.pack_start(&pick, true, true, 0);
    h.pack_start(&plus, false, false, 0);
    h.pack_start(&del, false, false, 0);
    v.pack_start(&h, false, false, 4);
    v
}

/// نعيد بناء النافذة عشان القيم واللغة المعروضة تتحدث
fn reopen(c: &Shared, old: &gtk::Window) {
    let (c, old) = (c.clone(), old.clone());
    gtk::glib::idle_add_local_once(move || {
        crate::i18n::set(&c.borrow().language);
        gtk::Widget::set_default_direction(crate::i18n::direction());
        build(&c);
        unsafe { old.destroy() };
    });
}

pub fn run() {
    let config = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            // مانكتبش فوق ملف المستخدم لو فيه غلط
            let d = gtk::MessageDialog::new(None::<&gtk::Window>, gtk::DialogFlags::MODAL, gtk::MessageType::Error, gtk::ButtonsType::Close, &format!("{}\n{e}", tr("The settings file has an error. Fix it first:", "ملف الإعدادات فيه خطأ، صلّحه الأول:")));
            d.run();
            return;
        }
    };
    let c: Shared = Rc::new(RefCell::new(config));
    build(&c);
    gtk::main();
}

fn build(c: &Shared) {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("vdesk Settings", "إعدادات vdesk"));
    window.set_default_size(560, 560);
    window.set_icon_name(Some("preferences-system"));
    let cfg = c.borrow().clone();
    let tabs = gtk::Notebook::new();
    let tab = |w: &dyn AsRef<gtk::Widget>, name: &str| {
        tabs.append_page(w.as_ref(), Some(&gtk::Label::new(Some(name))));
    };

    let presets = gtk::Box::new(gtk::Orientation::Vertical, 10);
    presets.set_border_width(16);
    for (id, label) in [("cinnamon", tr("Classic (Cinnamon-like)", "كلاسيكي (شبه Cinnamon)")), ("modern", tr("Modern: centered floating panel", "حديث: أيقونات في النص وشريط عائم")), ("dock", tr("Top bar + dock", "شريط علوي + Dock")), ("side", tr("Side panel", "شريط جانبي"))] {
        let b = gtk::Button::with_label(label);
        let (c, w) = (c.clone(), window.clone());
        b.connect_clicked(move |_| {
            c.borrow_mut().apply_preset(id);
            save(&c);
            reopen(&c, &w);
        });
        presets.add(&b);
    }
    tab(&presets.upcast::<gtk::Widget>(), tr("Layouts", "قوالب"));
    tab(&panels_page(c).upcast::<gtk::Widget>(), tr("Panels", "الأشرطة"));

    let t = &cfg.theme;
    let g = page();
    add(&g, 0, tr("Background color", "لون الخلفية"), &color(c, &t.background, |c, v| c.theme.background = v));
    add(&g, 1, tr("Text color", "لون الكتابة"), &color(c, &t.foreground, |c, v| c.theme.foreground = v));
    add(&g, 2, tr("Accent color", "اللون المميز"), &color(c, &t.accent, |c, v| c.theme.accent = v));
    add(&g, 3, tr("Opacity (1 = solid)", "الشفافية (1 = معتم)"), &number(c, t.opacity, (0.1, 1.0, 0.05), |c, v| c.theme.opacity = v));
    add(&g, 4, tr("Corner radius", "استدارة الحواف"), &number(c, t.radius as f64, (0.0, 32.0, 1.0), |c, v| c.theme.radius = v as i32));
    add(&g, 5, tr("Font", "الخط"), &text(c, &t.font, |c, v| c.theme.font = v));
    add(&g, 6, tr("Icon theme", "ثيم الأيقونات"), &text(c, &t.icon_theme, |c, v| c.theme.icon_theme = v));
    add(&g, 7, tr("Clock format", "صيغة الساعة"), &text(c, &cfg.clock_format, |c, v| c.clock_format = v));
    add(&g, 8, tr("Window titles on panel", "أسماء النوافذ في الشريط"), &toggle(c, cfg.task_labels, |c, v| c.task_labels = v));
    add(&g, 9, tr("Extra CSS", "CSS إضافي"), &text(c, &t.custom_css, |c, v| c.theme.custom_css = v));
    add(&g, 10, tr("Theme apps and windows", "تطبيق الثيم على التطبيقات"), &toggle(c, t.apply_to_apps, |c, v| c.theme.apply_to_apps = v));
    let lang = gtk::ComboBoxText::new();
    for (id, label) in [("auto", tr("System language", "لغة النظام")), ("en", "English"), ("ar", "العربية")] {
        lang.append(Some(id), label);
    }
    lang.set_active_id(Some(&cfg.language));
    let (cc, w) = (c.clone(), window.clone());
    lang.connect_changed(move |l| {
        if let Some(id) = l.active_id() {
            cc.borrow_mut().language = id.to_string();
            save(&cc);
            reopen(&cc, &w);
        }
    });
    add(&g, 11, tr("Language", "اللغة"), &lang);
    let styles = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for (label, bg, fg) in [(tr("Dark", "غامق"), "#2b2b2f", "#eeeeee"), (tr("Light", "فاتح"), "#f2f2f4", "#202124")] {
        let b = gtk::Button::with_label(label);
        let (cc, w) = (c.clone(), window.clone());
        b.connect_clicked(move |_| {
            {
                let mut cfg = cc.borrow_mut();
                cfg.theme.background = bg.into();
                cfg.theme.foreground = fg.into();
                cfg.theme.icon_theme = if bg == "#2b2b2f" { "Papirus-Dark" } else { "Papirus-Light" }.into();
            }
            save(&cc);
            reopen(&cc, &w);
        });
        styles.pack_start(&b, true, true, 0);
    }
    add(&g, 12, tr("Style", "النمط"), &styles);
    tab(&g.upcast::<gtk::Widget>(), tr("Appearance", "المظهر"));

    let m = &cfg.menu;
    let g = page();
    add(&g, 0, tr("Menu button text", "اسم زرار القائمة"), &text(c, &m.label, |c, v| c.menu.label = v));
    add(&g, 1, tr("Menu button icon", "أيقونة الزرار"), &text(c, &m.icon, |c, v| c.menu.icon = v));
    add(&g, 2, tr("Width", "العرض"), &number(c, m.width as f64, (300.0, 1200.0, 10.0), |c, v| c.menu.width = v as i32));
    add(&g, 3, tr("Height", "الارتفاع"), &number(c, m.height as f64, (250.0, 900.0, 10.0), |c, v| c.menu.height = v as i32));
    add(&g, 4, tr("Icon size", "حجم الأيقونات"), &number(c, m.icon_size as f64, (16.0, 64.0, 2.0), |c, v| c.menu.icon_size = v as i32));
    add(&g, 5, tr("Categories", "الأقسام"), &toggle(c, m.show_categories, |c, v| c.menu.show_categories = v));
    add(&g, 6, tr("App descriptions", "وصف التطبيقات"), &toggle(c, m.show_descriptions, |c, v| c.menu.show_descriptions = v));
    add(&g, 7, tr("Favorites (comma separated)", "المفضلة (مفصولة بفاصلة)"), &text(c, &m.favorites.join(", "), |c, v| c.menu.favorites = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()));
    tab(&g.upcast::<gtk::Widget>(), tr("Menu", "القائمة"));

    let d = &cfg.desktop;
    let g = page();
    add(&g, 0, tr("Top color", "لون فوق"), &color(c, &d.color_top, |c, v| c.desktop.color_top = v));
    add(&g, 1, tr("Bottom color", "لون تحت"), &color(c, &d.color_bottom, |c, v| c.desktop.color_bottom = v));
    add(&g, 2, tr("Wallpaper image path", "مسار صورة الخلفية"), &text(c, &d.wallpaper, |c, v| c.desktop.wallpaper = v));
    tab(&g.upcast::<gtk::Widget>(), tr("Background", "الخلفية"));

    let se = &cfg.session;
    let g = page();
    add(&g, 0, tr("Lock after (minutes, 0 = never)", "القفل بعد (دقيقة، 0 = أبداً)"), &number(c, se.lock_after_minutes as f64, (0.0, 240.0, 1.0), |c, v| c.session.lock_after_minutes = v as u32));
    add(&g, 1, tr("Lock command (empty = i3lock)", "أمر القفل (فاضي = i3lock)"), &text(c, &se.lock_command, |c, v| c.session.lock_command = v));
    add(&g, 2, tr("Log out command", "أمر الخروج"), &text(c, &se.logout_command, |c, v| c.session.logout_command = v));
    add(&g, 3, tr("Restart command", "أمر إعادة التشغيل"), &text(c, &se.reboot_command, |c, v| c.session.reboot_command = v));
    add(&g, 4, tr("Shut down command", "أمر الإيقاف"), &text(c, &se.poweroff_command, |c, v| c.session.poweroff_command = v));
    tab(&g.upcast::<gtk::Widget>(), tr("Session", "الجلسة"));

    window.add(&tabs);
    window.connect_destroy(|_| {
        // نقفل البرنامج لما آخر نافذة إعدادات تتقفل
        gtk::glib::idle_add_local_once(|| {
            if !gtk::Window::list_toplevels().iter().any(|w| w.downcast_ref::<gtk::Window>().is_some_and(|w| w.is_visible() && w.title().is_some())) {
                gtk::main_quit();
            }
        });
    });
    window.show_all();
    tabs.set_current_page(Some(0));
}
