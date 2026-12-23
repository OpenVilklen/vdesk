//! الشريط: مجموعة "applets" مترتبة حسب الإعدادات
use crate::apps;
use crate::config::{Config, Panel, Position};
use crate::i18n::tr;
use crate::x11::{Task, Wm};
use crate::{status, tray};
use gdkx11::X11Window;
use gtk::gdk_pixbuf::{Colorspace, InterpType, Pixbuf};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// دالة بتتنده دورياً لتحديث جزء من الشريط
pub type Updater = Box<dyn Fn()>;

pub struct Built {
    pub window: gtk::Window,
    pub updaters: Vec<Updater>,
}

fn flat() -> gtk::Button {
    let b = gtk::Button::new();
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    b
}

fn themed(icon: &str, size: i32) -> gtk::Image {
    let i = gtk::Image::from_icon_name(Some(icon), gtk::IconSize::LargeToolbar);
    i.set_pixel_size(size);
    i
}

pub fn build(cfg: Rc<Config>, p: &Panel, wm: Rc<Wm>, toggle_menu: Rc<dyn Fn()>) -> Built {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
    window.set_decorated(false);
    window.set_accept_focus(false);
    window.set_widget_name("vdesk-panel");
    window.stick();
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    // أيقونات الـ tray القديمة (XEmbed) مابتتعاملش كويس مع الشفافية،
    // فالشريط الملزوق اللي فيه tray بيبقى معتم. الشريط العائم يفضل شفاف عشان حوافه المدورة.
    let floating = p.margin > 0 || p.length < 100;
    let alpha = floating || !p.applets.iter().any(|a| a == "tray");
    if alpha {
        crate::enable_alpha(&window);
    }

    let vertical = p.position.vertical();
    let orient = if vertical { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal };
    let bar = gtk::Box::new(orient, 4);
    bar.style_context().add_class("panel-body");
    if floating {
        bar.style_context().add_class("floating");
    }

    let icon = (p.size * 3 / 5).clamp(16, 64);
    let mut updaters: Vec<Updater> = Vec::new();

    for name in &p.applets {
        match name.as_str() {
            "menu" => {
                let b = flat();
                b.style_context().add_class("menu-button");
                let h = gtk::Box::new(orient, 6);
                h.set_halign(gtk::Align::Center);
                h.add(&themed(&cfg.menu.icon, icon));
                if !vertical && cfg.task_labels {
                    let label = if cfg.menu.label.is_empty() { tr("Menu", "القائمة") } else { &cfg.menu.label };
                    h.add(&gtk::Label::new(Some(label)));
                }
                b.add(&h);
                b.set_tooltip_text(Some(tr("Applications", "التطبيقات")));
                let t = toggle_menu.clone();
                b.connect_clicked(move |_| t());
                bar.pack_start(&b, false, false, 0);
            }
            "launchers" => {
                let all = apps::all();
                for id in &cfg.menu.favorites {
                    if let Some(app) = all.iter().find(|a| &a.id == id) {
                        let b = flat();
                        b.add(&app.image(icon));
                        b.set_tooltip_text(Some(&app.name));
                        let app = app.clone();
                        b.connect_clicked(move |_| app.launch());
                        bar.pack_start(&b, false, false, 0);
                    }
                }
            }
            "tasks" => {
                let tasks = gtk::Box::new(orient, 3);
                bar.pack_start(&tasks, false, false, 0);
                updaters.push(task_list(tasks, wm.clone(), cfg.task_labels && !vertical, icon));
            }
            "spacer" => {
                let s = gtk::Box::new(orient, 0);
                bar.pack_start(&s, true, true, 0);
            }
            "separator" => {
                let o = if vertical { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical };
                bar.pack_start(&gtk::Separator::new(o), false, false, 4);
            }
            "workspaces" => {
                let holder = gtk::Box::new(orient, 2);
                bar.pack_start(&holder, false, false, 0);
                updaters.push(workspaces(holder, wm.clone()));
            }
            "tray" => {
                let holder = gtk::Box::new(orient, 4);
                holder.set_valign(gtk::Align::Center);
                bar.pack_start(&holder, false, false, 2);
                tray::attach(&holder, icon, alpha);
            }
            "volume" => updaters.push(status::volume(&bar, icon * 3 / 4)),
            "network" => updaters.push(status::network(&bar, icon * 3 / 4)),
            "battery" => updaters.extend(status::battery(&bar, icon * 3 / 4)),
            "clock" => {
                let label = gtk::Label::new(None);
                label.style_context().add_class("clock");
                label.set_justify(gtk::Justification::Center);
                bar.pack_start(&label, false, false, 6);
                let format = cfg.clock_format.clone();
                let update = move || {
                    use std::fmt::Write;
                    let mut text = String::new();
                    // صيغة غلط من المستخدم ماينفعش توقع الشريط
                    if write!(text, "{}", chrono::Local::now().format(&format)).is_err() {
                        text = chrono::Local::now().format("%H:%M").to_string();
                    }
                    if vertical {
                        text = text.replace(':', "\n").replace(' ', "\n");
                    }
                    if label.text() != text.as_str() {
                        label.set_text(&text);
                    }
                };
                update();
                updaters.push(Box::new(update));
            }
            "show-desktop" => {
                let b = flat();
                b.add(&themed("user-desktop", icon * 3 / 4));
                b.set_tooltip_text(Some(tr("Show desktop", "إظهار سطح المكتب")));
                let wm = wm.clone();
                b.connect_clicked(move |_| wm.toggle_show_desktop());
                bar.pack_start(&b, false, false, 0);
            }
            other => eprintln!("vdesk: unknown applet: {other}"),
        }
    }

    window.add(&bar);
    place(&window, p, &wm);
    Built { window, updaters }
}

fn place(window: &gtk::Window, p: &Panel, wm: &Wm) {
    let area = crate::screen_area();
    let (sw, sh) = (area.width(), area.height());
    let vertical = p.position.vertical();
    let full = if vertical { sh } else { sw };
    let len = (full * p.length / 100) - 2 * p.margin;
    let (w, h) = if vertical { (p.size, len) } else { (len, p.size) };
    let (mx, my) = ((sw - w) / 2, (sh - h) / 2);
    let (x, y) = match p.position {
        Position::Top => (mx, p.margin),
        Position::Bottom => (mx, sh - p.size - p.margin),
        Position::Left => (p.margin, my),
        Position::Right => (sw - p.size - p.margin, my),
    };
    window.set_size_request(w, h);
    window.resize(w, h);
    window.move_(area.x() + x, area.y() + y);
    window.show_all();

    let scale = window.scale_factor() as u32;
    let thick = (p.size + p.margin) as u32 * scale;
    let (x0, x1) = ((area.x() + x) as u32 * scale, (area.x() + x + w - 1) as u32 * scale);
    let (y0, y1) = ((area.y() + y) as u32 * scale, (area.y() + y + h - 1) as u32 * scale);
    // الترتيب: left, right, top, bottom ثم بداية/نهاية كل واحد
    let mut s = [0u32; 12];
    match p.position {
        Position::Left => (s[0], s[4], s[5]) = (thick, y0, y1),
        Position::Right => (s[1], s[6], s[7]) = (thick, y0, y1),
        Position::Top => (s[2], s[8], s[9]) = (thick, x0, x1),
        Position::Bottom => (s[3], s[10], s[11]) = (thick, x0, x1),
    }
    if let Some(xw) = window.window().and_then(|w| w.downcast::<X11Window>().ok()) {
        wm.set_strut(xw.xid() as u32, s);
    }
}

fn task_image(wm: &Wm, t: &Task, size: i32) -> gtk::Image {
    if let Some((w, h, data)) = wm.icon(t.id, size as u32) {
        let pix = Pixbuf::from_bytes(&gtk::glib::Bytes::from_owned(data), Colorspace::Rgb, true, 8, w, h, w * 4);
        if let Some(scaled) = pix.scale_simple(size, size, InterpType::Bilinear) {
            return gtk::Image::from_pixbuf(Some(&scaled));
        }
    }
    let name = t.class.to_lowercase();
    let known = gtk::IconTheme::default().is_some_and(|th| th.has_icon(&name));
    themed(if known { &name } else { "application-x-executable" }, size)
}

fn task_list(holder: gtk::Box, wm: Rc<Wm>, labels: bool, icon: i32) -> Updater {
    let last: RefCell<Option<Vec<Task>>> = RefCell::new(None);
    let update = move || {
        let now = wm.tasks();
        // مانعيدش الرسم إلا لو حاجة اتغيرت (توفير معالج)
        if last.borrow().as_ref() == Some(&now) {
            return;
        }
        for c in holder.children() {
            unsafe { c.destroy() };
        }
        for t in &now {
            let b = flat();
            let ctx = b.style_context();
            ctx.add_class("task");
            if t.active {
                ctx.add_class("active");
            }
            if t.minimized {
                ctx.add_class("minimized");
            }
            let h = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            h.set_halign(gtk::Align::Center);
            h.add(&task_image(&wm, t, icon * 4 / 5));
            if labels {
                let l = gtk::Label::new(Some(&t.title));
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                l.set_width_chars(14);
                l.set_max_width_chars(14);
                l.set_xalign(0.0);
                h.add(&l);
            }
            b.add(&h);
            b.set_tooltip_text(Some(&t.title));
            let (w, id, active) = (wm.clone(), t.id, t.active);
            b.connect_clicked(move |_| if active { w.minimize(id) } else { w.activate(id) });
            // كليك بالعجلة يقفل النافذة
            let w = wm.clone();
            b.connect_button_press_event(move |_, e| {
                if e.button() == 2 {
                    w.close(id);
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
            holder.add(&b);
        }
        holder.show_all();
        *last.borrow_mut() = Some(now);
    };
    update();
    Box::new(update)
}

fn workspaces(holder: gtk::Box, wm: Rc<Wm>) -> Updater {
    let last = RefCell::new((0u32, u32::MAX));
    let update = move || {
        let now = (wm.desktop_count().min(16), wm.current_desktop());
        if *last.borrow() == now {
            return;
        }
        for c in holder.children() {
            unsafe { c.destroy() };
        }
        for n in 0..now.0 {
            let b = flat();
            b.add(&gtk::Label::new(Some(&(n + 1).to_string())));
            b.style_context().add_class("workspace");
            if n == now.1 {
                b.style_context().add_class("active");
            }
            let wm = wm.clone();
            b.connect_clicked(move |_| wm.switch_desktop(n));
            holder.add(&b);
        }
        holder.show_all();
        *last.borrow_mut() = now;
    };
    update();
    Box::new(update)
}
