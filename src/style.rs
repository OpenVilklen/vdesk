use crate::config::Config;
use gtk::prelude::*;

fn rgba(color: &str, alpha: f64) -> String {
    let c = color.parse::<gtk::gdk::RGBA>().unwrap_or(gtk::gdk::RGBA::new(0.17, 0.17, 0.18, 1.0));
    let f = |x: f64| (x * 255.0).round() as u8;
    format!("rgba({},{},{},{alpha:.2})", f(c.red()), f(c.green()), f(c.blue()))
}

pub fn css(c: &Config) -> String {
    let t = &c.theme;
    let bg = rgba(&t.background, t.opacity);
    let fg = rgba(&t.foreground, 1.0);
    let accent = rgba(&t.accent, 1.0);
    let hover = rgba(&t.foreground, 0.12);
    let soft = rgba(&t.accent, 0.28);
    // من غير compositor (picom) الشفافية بتطلع سواد، فنخلي كل حاجة معتمة
    let composited = gtk::gdk::Screen::default().is_some_and(|s| s.is_composited());
    let (bg, window_bg, r) = if composited {
        (bg, "transparent".to_string(), t.radius)
    } else {
        (rgba(&t.background, 1.0), rgba(&t.background, 1.0), t.radius)
    };
    let outer = if composited { r } else { 0 };
    format!(
        "#vdesk-panel, #vdesk-menu {{ background: {window_bg}; }}
.menu-body {{ padding: 10px; }}
.panel-body, .menu-body {{ background: {bg}; color: {fg}; }}
.panel-body.floating, .menu-body {{ border-radius: {outer}px; }}
.panel-body {{ padding: 2px 4px; }}
.panel-body button, .menu-body button {{ background: none; border: none; box-shadow: none; text-shadow: none; color: {fg}; padding: 2px 8px; min-height: 0; min-width: 0; border-radius: {r}px; }}
.panel-body button:hover, .menu-body button:hover {{ background: {hover}; }}
.panel-body button.task {{ border-bottom: 2px solid transparent; }}
.panel-body button.task.active {{ background: {soft}; border-bottom-color: {accent}; }}
.panel-body button.task.minimized {{ opacity: 0.55; }}
.panel-body button.workspace.active {{ background: {accent}; }}
.menu-button {{ font-weight: bold; }}
.clock {{ font-weight: bold; }}
.sidebar {{ background: {hover}; border-radius: {r}px; padding: 4px; }}
.menu-body entry {{ background: {hover}; color: {fg}; border: 1px solid {soft}; border-radius: {r}px; box-shadow: none; }}
.menu-body entry:focus {{ border-color: {accent}; }}
.menu-body scrolledwindow, .menu-body viewport {{ background: transparent; }}
.dim {{ opacity: 0.6; font-size: smaller; }}
#vdesk-notification {{ background: {window_bg}; }}
.notification {{ background: {bg}; color: {fg}; padding: 12px; border: 1px solid {soft}; border-left: 3px solid {accent}; border-radius: {outer}px; }}
.notification .title {{ font-weight: bold; }}
"
    )
}

/// بيطبق الثيم، وبيرجع الـ provider عشان نشيله عند إعادة التحميل
pub fn apply(c: &Config) -> Vec<gtk::CssProvider> {
    let screen = gtk::gdk::Screen::default().expect("no screen");
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_icon_theme_name(Some(&c.theme.icon_theme));
        s.set_gtk_font_name(Some(&c.theme.font));
    }
    let mut out = Vec::new();
    // CSS المستخدم في provider لوحده: لو فيه غلط مايبوظش الثيم الأساسي
    for (text, priority) in [(css(c), gtk::STYLE_PROVIDER_PRIORITY_APPLICATION), (c.theme.custom_css.clone(), gtk::STYLE_PROVIDER_PRIORITY_USER)] {
        let p = gtk::CssProvider::new();
        if let Err(e) = p.load_from_data(text.as_bytes()) {
            eprintln!("vdesk: CSS error: {e}");
            continue;
        }
        gtk::StyleContext::add_provider_for_screen(&screen, &p, priority);
        out.push(p);
    }
    out
}
