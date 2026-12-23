//! خدمة الإشعارات org.freedesktop.Notifications
use gtk::gio;
use gtk::glib::{self, prelude::*, Variant};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::time::Duration;

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";
const XML: &str = r#"<node><interface name="org.freedesktop.Notifications">
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
</interface></node>"#;

struct Popup {
    id: u32,
    serial: u64,
    window: gtk::Window,
}

thread_local! {
    static POPUPS: RefCell<Vec<Popup>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u32> = const { Cell::new(1) };
    static SERIAL: Cell<u64> = const { Cell::new(0) };
}

fn layout() {
    let area = crate::screen_area();
    let mut y = area.y() + 48;
    POPUPS.with_borrow(|list| {
        for p in list.iter() {
            let (w, h) = p.window.size();
            let x = if crate::i18n::rtl() { area.x() + 12 } else { area.x() + area.width() - w - 12 };
            p.window.move_(x, y);
            y += h + 8;
        }
    });
}

/// reason: 1 انتهى الوقت، 2 المستخدم قفله، 3 البرنامج طلب
fn close(conn: &gio::DBusConnection, id: u32, reason: u32) {
    let found = POPUPS.with_borrow_mut(|l| l.iter().position(|p| p.id == id).map(|i| l.remove(i)));
    if let Some(p) = found {
        unsafe { p.window.destroy() };
        let _ = conn.emit_signal(None, PATH, NAME, "NotificationClosed", Some(&(id, reason).to_variant()));
        layout();
    }
}

fn show(conn: &gio::DBusConnection, params: &Variant) -> u32 {
    let replaces: u32 = params.child_value(1).get().unwrap_or(0);
    let icon: String = params.child_value(2).get().unwrap_or_default();
    let summary: String = params.child_value(3).get().unwrap_or_default();
    let body: String = params.child_value(4).get().unwrap_or_default();
    let actions: Vec<String> = params.child_value(5).get().unwrap_or_default();
    let timeout: i32 = params.child_value(7).get().unwrap_or(-1);
    let hints = glib::VariantDict::new(Some(&params.child_value(6)));
    let critical = hints.lookup_value("urgency", None).and_then(|v| v.get::<u8>()) == Some(2);

    let id = if replaces != 0 {
        replaces
    } else {
        NEXT.with(|n| n.replace(n.get().wrapping_add(1).max(1)))
    };
    let serial = SERIAL.with(|s| s.replace(s.get() + 1));

    let window = gtk::Window::new(gtk::WindowType::Popup);
    window.set_type_hint(gtk::gdk::WindowTypeHint::Notification);
    window.set_widget_name("vdesk-notification");
    let h = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    h.style_context().add_class("notification");
    let image = if icon.starts_with('/') {
        gtk::gdk_pixbuf::Pixbuf::from_file_at_size(&icon, 40, 40).map(|p| gtk::Image::from_pixbuf(Some(&p))).ok()
    } else {
        None
    };
    let image = image.unwrap_or_else(|| {
        let name = if icon.is_empty() || icon.contains('/') { "dialog-information" } else { &icon };
        let i = gtk::Image::from_icon_name(Some(name), gtk::IconSize::Dialog);
        i.set_pixel_size(40);
        i
    });
    image.set_valign(gtk::Align::Start);
    h.add(&image);
    let v = gtk::Box::new(gtk::Orientation::Vertical, 4);
    for (text, class) in [(&summary, "title"), (&body, "body")] {
        if text.is_empty() {
            continue;
        }
        // نص عادي من غير markup عشان المحتوى جاي من برامج تانية
        let l = gtk::Label::new(Some(text));
        l.style_context().add_class(class);
        l.set_xalign(0.0);
        l.set_line_wrap(true);
        l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
        l.set_width_chars(34);
        l.set_max_width_chars(34);
        l.set_lines(6);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        v.add(&l);
    }
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for pair in actions.chunks_exact(2).filter(|p| p[0] != "default").take(3) {
        let b = gtk::Button::with_label(&pair[1]);
        let (conn, key) = (conn.clone(), pair[0].clone());
        b.connect_clicked(move |_| {
            let _ = conn.emit_signal(None, PATH, NAME, "ActionInvoked", Some(&(id, key.as_str()).to_variant()));
            close(&conn, id, 2);
        });
        buttons.add(&b);
    }
    v.add(&buttons);
    h.pack_start(&v, true, true, 0);
    let x = gtk::Button::from_icon_name(Some("window-close-symbolic"), gtk::IconSize::Button);
    x.set_relief(gtk::ReliefStyle::None);
    x.set_valign(gtk::Align::Start);
    let c = conn.clone();
    x.connect_clicked(move |_| close(&c, id, 2));
    h.pack_end(&x, false, false, 0);
    window.add(&h);
    window.show_all();

    POPUPS.with_borrow_mut(|list| {
        let popup = Popup { id, serial, window };
        match list.iter().position(|p| p.id == id) {
            Some(i) => unsafe { std::mem::replace(&mut list[i], popup).window.destroy() },
            None => list.push(popup),
        }
        while list.len() > 4 {
            unsafe { list.remove(0).window.destroy() };
        }
    });
    layout();

    let ms = match timeout {
        0 => 0,
        t if t > 0 => t as u64,
        _ if critical => 0,
        _ => 5000,
    };
    if ms > 0 {
        let conn = conn.clone();
        glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            // لو الإشعار اتحدّث، المؤقت القديم مايقفلوش
            if POPUPS.with_borrow(|l| l.iter().any(|p| p.id == id && p.serial == serial)) {
                close(&conn, id, 1);
            }
        });
    }
    id
}

pub fn serve() {
    gio::bus_own_name(
        gio::BusType::Session,
        NAME,
        gio::BusNameOwnerFlags::NONE,
        |conn, _| {
            let Some(info) = gio::DBusNodeInfo::for_xml(XML).ok().and_then(|n| n.lookup_interface(NAME)) else { return };
            let result = conn.register_object(
                PATH,
                &info,
                |conn, _sender, _path, _iface, method, params, invocation| match method {
                    "GetCapabilities" => invocation.return_value(Some(&(vec!["body", "actions", "persistence"],).to_variant())),
                    "Notify" => {
                        let id = show(&conn, &params);
                        invocation.return_value(Some(&(id,).to_variant()));
                    }
                    "CloseNotification" => {
                        close(&conn, params.child_value(0).get().unwrap_or(0), 3);
                        invocation.return_value(None);
                    }
                    _ => invocation.return_value(Some(&("vdesk", "vdesk", "0.2", "1.2").to_variant())),
                },
                |_, _, _, _, _| false.to_variant(),
                |_, _, _, _, _, _| false,
            );
            if let Err(e) = result {
                eprintln!("vdesk: notifications: {e}");
            }
        },
        |_, _| {},
        |_, _| eprintln!("vdesk: another notification service is running"),
    );
}
