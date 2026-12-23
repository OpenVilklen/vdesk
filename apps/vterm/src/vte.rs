//! Minimal safe wrapper over the few VTE functions we use.
use gtk::glib::translate::{from_glib_none, ToGlibPtr};
use gtk::{gdk, pango, prelude::*};
use std::ffi::CString;
use std::os::raw::{c_char, c_double, c_int, c_long, c_void};
use std::ptr::{null, null_mut};

type Raw = *mut gtk::ffi::GtkWidget;

extern "C" {
    fn vte_terminal_new() -> Raw;
    fn vte_terminal_spawn_async(
        t: Raw, pty_flags: c_int, cwd: *const c_char, argv: *const *const c_char,
        envv: *const *const c_char, spawn_flags: c_int, setup: *const c_void,
        setup_data: *mut c_void, setup_destroy: *const c_void, timeout: c_int,
        cancel: *mut c_void, callback: *const c_void, user_data: *mut c_void);
    fn vte_terminal_set_font(t: Raw, font: *const pango::ffi::PangoFontDescription);
    fn vte_terminal_set_font_scale(t: Raw, scale: c_double);
    fn vte_terminal_get_font_scale(t: Raw) -> c_double;
    fn vte_terminal_set_scrollback_lines(t: Raw, lines: c_long);
    fn vte_terminal_set_colors(
        t: Raw, fg: *const gdk::ffi::GdkRGBA, bg: *const gdk::ffi::GdkRGBA,
        palette: *const gdk::ffi::GdkRGBA, len: usize);
    fn vte_terminal_copy_clipboard_format(t: Raw, format: c_int);
    fn vte_terminal_paste_clipboard(t: Raw);
}

#[derive(Clone)]
pub struct Terminal(pub gtk::Widget);

impl Terminal {
    pub fn new() -> Self {
        // SAFETY: returns a new floating GtkWidget which from_glib_none sinks.
        Self(unsafe { from_glib_none(vte_terminal_new()) })
    }
    fn raw(&self) -> Raw {
        self.0.to_glib_none().0
    }
    pub fn spawn(&self, cwd: &str, argv: &[String]) {
        let cwd = CString::new(cwd).unwrap_or_default();
        let args: Vec<CString> =
            argv.iter().filter_map(|a| CString::new(a.as_str()).ok()).collect();
        let mut ptrs: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(null());
        const SEARCH_PATH: c_int = 1 << 2; // G_SPAWN_SEARCH_PATH
        // SAFETY: argv is NULL-terminated and VTE copies it before returning.
        unsafe {
            vte_terminal_spawn_async(
                self.raw(), 0, cwd.as_ptr(), ptrs.as_ptr(), null(), SEARCH_PATH,
                null(), null_mut(), null(), -1, null_mut(), null(), null_mut());
        }
    }
    pub fn style(&self, font: &str, scrollback: i32, fg: &gdk::RGBA, bg: &gdk::RGBA) {
        let font = pango::FontDescription::from_string(font);
        // SAFETY: all pointers are valid for the duration of each call.
        unsafe {
            vte_terminal_set_font(self.raw(), font.to_glib_none().0);
            vte_terminal_set_scrollback_lines(self.raw(), scrollback as c_long);
            vte_terminal_set_colors(
                self.raw(), fg.to_glib_none().0, bg.to_glib_none().0, null(), 0);
        }
    }
    pub fn zoom(&self, step: Option<f64>) {
        // SAFETY: self.raw() is a live VteTerminal.
        unsafe {
            let s = match step {
                Some(d) => (vte_terminal_get_font_scale(self.raw()) + d).clamp(0.5, 3.0),
                None => 1.0,
            };
            vte_terminal_set_font_scale(self.raw(), s);
        }
    }
    pub fn copy(&self) {
        // SAFETY: 1 is VTE_FORMAT_TEXT.
        unsafe { vte_terminal_copy_clipboard_format(self.raw(), 1) }
    }
    pub fn paste(&self) {
        // SAFETY: self.raw() is a live VteTerminal.
        unsafe { vte_terminal_paste_clipboard(self.raw()) }
    }
    pub fn on_exit<F: Fn() + 'static>(&self, f: F) {
        self.0.connect_local("child-exited", false, move |_| {
            f();
            None
        });
    }
    pub fn focus(&self) {
        self.0.grab_focus();
    }
}
