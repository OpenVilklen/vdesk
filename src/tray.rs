//! System tray بمعيار XEmbed: البرامج بتطلب "ترسى" وإحنا بنحط أيقونتها في GtkSocket
use gdkx11::X11Window;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

fn atom(conn: &RustConnection, name: &str) -> Option<Atom> {
    Some(conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom)
}

/// بيمسك ملكية الـ tray طول ما الـ widget موجود، ولما يتهدم بيسيبها
pub fn attach(holder: &gtk::Box, icon: i32, alpha: bool) {
    if let Err(e) = start(holder, icon, alpha) {
        eprintln!("vdesk: tray: {e}");
    }
}

fn start(holder: &gtk::Box, icon: i32, alpha: bool) -> Result<(), Box<dyn std::error::Error>> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;
    let selection = atom(&conn, &format!("_NET_SYSTEM_TRAY_S{screen_num}")).ok_or("atom")?;
    let opcode = atom(&conn, "_NET_SYSTEM_TRAY_OPCODE").ok_or("atom")?;
    let manager = atom(&conn, "MANAGER").ok_or("atom")?;
    let visual_atom = atom(&conn, "_NET_SYSTEM_TRAY_VISUAL").ok_or("atom")?;

    if conn.get_selection_owner(selection)?.reply()?.owner != x11rb::NONE {
        return Err("another tray is already running".into());
    }
    let win = conn.generate_id()?;
    conn.create_window(0, win, root, -10, -10, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::new())?;
    // لازم الأيقونة تتعمل بنفس عمق لون الشريط (32 بت لو فيه شفافية) وإلا بتقع
    let screen = &conn.setup().roots[screen_num];
    let alpha = alpha && gtk::gdk::Screen::default().and_then(|s| s.rgba_visual()).is_some();
    let visual = screen
        .allowed_depths
        .iter()
        .find(|d| alpha && d.depth == 32)
        .and_then(|d| d.visuals.first())
        .map_or(screen.root_visual, |v| v.visual_id);
    conn.change_property32(PropMode::REPLACE, win, visual_atom, AtomEnum::VISUALID, &[visual])?;
    conn.set_selection_owner(win, selection, x11rb::CURRENT_TIME)?;
    let announce = ClientMessageEvent::new(32, root, manager, [x11rb::CURRENT_TIME, selection, win, 0, 0]);
    conn.send_event(false, root, EventMask::STRUCTURE_NOTIFY, announce)?;
    conn.flush()?;

    // لازم نسيب الملكية فوراً لما الشريط يتهدم، عشان الشريط الجديد ياخدها
    let conn = Rc::new(RefCell::new(Some(conn)));
    let owner = conn.clone();
    holder.connect_destroy(move |_| {
        if let Some(conn) = owner.borrow_mut().take() {
            if let Ok(cookie) = conn.set_selection_owner(x11rb::NONE, selection, x11rb::CURRENT_TIME) {
                let _ = cookie.check(); // استنى السيرفر يأكد
            }
        }
    });
    let weak = holder.downgrade();
    let size = icon * 4 / 5;
    glib::timeout_add_local(Duration::from_millis(200), move || {
        let guard = conn.borrow();
        let (Some(holder), Some(conn)) = (weak.upgrade(), guard.as_ref()) else {
            return glib::ControlFlow::Break;
        };
        while let Ok(Some(event)) = conn.poll_for_event() {
            let Event::ClientMessage(m) = event else { continue };
            let data = m.data.as_data32();
            // 0 = SYSTEM_TRAY_REQUEST_DOCK
            if m.type_ != opcode || data[1] != 0 || holder.window().and_then(|w| w.downcast::<X11Window>().ok()).is_none() {
                continue;
            }
            let socket = gtk::Socket::new();
            socket.set_size_request(size, size);
            socket.set_valign(gtk::Align::Center);
            holder.add(&socket);
            socket.show();
            socket.connect_plug_removed(|s| {
                let s = s.clone();
                glib::idle_add_local_once(move || unsafe { s.destroy() });
                true
            });
            socket.add_id(data[2] as _);
        }
        glib::ControlFlow::Continue
    });
    Ok(())
}
