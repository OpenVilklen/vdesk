//! التعامل مع مدير النوافذ عن طريق معيار EWMH (يشتغل مع openbox و xfwm4 وغيرهم)
use std::rc::Rc;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_CLIENT_LIST, _NET_ACTIVE_WINDOW, _NET_WM_NAME, _NET_WM_ICON, _NET_WM_STATE,
        _NET_WM_STATE_SKIP_TASKBAR, _NET_WM_STATE_HIDDEN, _NET_CLOSE_WINDOW, WM_CHANGE_STATE,
        _NET_NUMBER_OF_DESKTOPS, _NET_CURRENT_DESKTOP, _NET_WM_DESKTOP, _NET_SHOWING_DESKTOP,
        _NET_WM_STRUT_PARTIAL, _NET_WM_STRUT, UTF8_STRING,
    }
}

pub struct Wm {
    conn: RustConnection,
    root: Window,
    a: Atoms,
}

#[derive(Clone, PartialEq)]
pub struct Task {
    pub id: Window,
    pub title: String,
    pub class: String,
    pub active: bool,
    pub minimized: bool,
}

impl Wm {
    pub fn connect() -> Result<Rc<Wm>, Box<dyn std::error::Error>> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let a = Atoms::new(&conn)?.reply()?;
        Ok(Rc::new(Wm { conn, root, a }))
    }

    fn cardinals(&self, w: Window, prop: Atom, max: u32) -> Vec<u32> {
        self.conn
            .get_property(false, w, prop, AtomEnum::ANY, 0, max)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    fn text(&self, w: Window, prop: impl Into<Atom>) -> Option<String> {
        let r = self.conn.get_property(false, w, prop.into(), AtomEnum::ANY, 0, 1024).ok()?.reply().ok()?;
        (!r.value.is_empty()).then(|| String::from_utf8_lossy(&r.value).into_owned())
    }

    /// النوافذ اللي تظهر في شريط المهام على سطح المكتب الحالي
    pub fn tasks(&self) -> Vec<Task> {
        let active = self.cardinals(self.root, self.a._NET_ACTIVE_WINDOW, 1).first().copied();
        let current = self.current_desktop();
        self.cardinals(self.root, self.a._NET_CLIENT_LIST, 4096)
            .into_iter()
            .filter_map(|id| {
                let state = self.cardinals(id, self.a._NET_WM_STATE, 32);
                if state.contains(&self.a._NET_WM_STATE_SKIP_TASKBAR) {
                    return None;
                }
                let desk = self.cardinals(id, self.a._NET_WM_DESKTOP, 1).first().copied().unwrap_or(current);
                if desk != current && desk != u32::MAX {
                    return None;
                }
                let title = self.text(id, self.a._NET_WM_NAME).or_else(|| self.text(id, AtomEnum::WM_NAME)).unwrap_or_default();
                // WM_CLASS = "instance\0Class\0"
                let class = self.text(id, AtomEnum::WM_CLASS).unwrap_or_default();
                let class = class.split('\0').filter(|s| !s.is_empty()).last().unwrap_or("").to_string();
                Some(Task { id, title, class, active: active == Some(id), minimized: state.contains(&self.a._NET_WM_STATE_HIDDEN) })
            })
            .collect()
    }

    /// أيقونة النافذة نفسها (عرض، ارتفاع، RGBA)
    pub fn icon(&self, w: Window, want: u32) -> Option<(i32, i32, Vec<u8>)> {
        let data = self.cardinals(w, self.a._NET_WM_ICON, 1 << 20);
        let mut best: Option<(u32, u32, usize)> = None;
        let mut i = 0usize;
        while i + 2 <= data.len() {
            let (width, height) = (data[i], data[i + 1]);
            let n = (width as usize).checked_mul(height as usize)?;
            if width == 0 || height == 0 || width > 1024 || height > 1024 || i + 2 + n > data.len() {
                break;
            }
            let better = match best {
                None => true,
                Some((bw, _, _)) => (bw < want && width > bw) || (width >= want && width < bw),
            };
            if better {
                best = Some((width, height, i + 2));
            }
            i += 2 + n;
        }
        let (width, height, start) = best?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for &p in &data[start..start + (width * height) as usize] {
            rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
        }
        Some((width as i32, height as i32, rgba))
    }

    fn message(&self, w: Window, kind: Atom, data: [u32; 5]) {
        let ev = ClientMessageEvent::new(32, w, kind, data);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.conn.send_event(false, self.root, mask, ev);
        let _ = self.conn.flush();
    }

    pub fn activate(&self, w: Window) {
        self.message(w, self.a._NET_ACTIVE_WINDOW, [2, 0, 0, 0, 0]);
    }
    pub fn minimize(&self, w: Window) {
        self.message(w, self.a.WM_CHANGE_STATE, [3, 0, 0, 0, 0]); // IconicState
    }
    pub fn close(&self, w: Window) {
        self.message(w, self.a._NET_CLOSE_WINDOW, [0, 2, 0, 0, 0]);
    }
    pub fn desktop_count(&self) -> u32 {
        self.cardinals(self.root, self.a._NET_NUMBER_OF_DESKTOPS, 1).first().copied().unwrap_or(1)
    }
    pub fn current_desktop(&self) -> u32 {
        self.cardinals(self.root, self.a._NET_CURRENT_DESKTOP, 1).first().copied().unwrap_or(0)
    }
    pub fn switch_desktop(&self, n: u32) {
        self.message(self.root, self.a._NET_CURRENT_DESKTOP, [n, 0, 0, 0, 0]);
    }
    pub fn toggle_show_desktop(&self) {
        let on = self.cardinals(self.root, self.a._NET_SHOWING_DESKTOP, 1).first() == Some(&1);
        self.message(self.root, self.a._NET_SHOWING_DESKTOP, [u32::from(!on), 0, 0, 0, 0]);
    }

    /// حجز مساحة للشريط عشان النوافذ المكبّرة ماتغطيهوش
    pub fn set_strut(&self, w: Window, strut: [u32; 12]) {
        let _ = self.conn.change_property32(PropMode::REPLACE, w, self.a._NET_WM_STRUT_PARTIAL, AtomEnum::CARDINAL, &strut);
        let _ = self.conn.change_property32(PropMode::REPLACE, w, self.a._NET_WM_STRUT, AtomEnum::CARDINAL, &strut[..4]);
        let _ = self.conn.flush();
    }
}
