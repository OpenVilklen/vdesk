//! ثيم واحد من ألوان vdesk لـ: إطارات openbox + تطبيقات GTK 2/3/4
use crate::config::Config;
use gtk::gdk::RGBA;
use gtk::glib;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MARK: &str = "generated-by-vdesk";

fn parse(s: &str, fallback: &str) -> RGBA {
    s.parse().or_else(|_| fallback.parse()).unwrap_or(RGBA::BLACK)
}

fn hex(c: RGBA) -> String {
    let f = |x: f64| (x * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", f(c.red()), f(c.green()), f(c.blue()))
}

/// خلط لونين: t=0 يرجع a و t=1 يرجع b
fn mix(a: RGBA, b: RGBA, t: f64) -> RGBA {
    let m = |x: f64, y: f64| x + (y - x) * t;
    RGBA::new(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()), 1.0)
}

fn luminance(c: RGBA) -> f64 {
    0.299 * c.red() + 0.587 * c.green() + 0.114 * c.blue()
}

pub struct Palette {
    pub dark: bool,
    pub bg: String,
    pub fg: String,
    pub base: String,
    pub raised: String,
    pub border: String,
    pub muted: String,
    pub accent: String,
    pub on_accent: String,
}

pub fn palette(c: &Config) -> Palette {
    let bg = parse(&c.theme.background, "#2b2b2f");
    let fg = parse(&c.theme.foreground, "#eeeeee");
    let accent = parse(&c.theme.accent, "#35a854");
    let dark = luminance(bg) < 0.5;
    let base = if dark { mix(bg, RGBA::BLACK, 0.18) } else { mix(bg, RGBA::WHITE, 0.7) };
    Palette {
        dark,
        bg: hex(bg),
        fg: hex(fg),
        base: hex(base),
        raised: hex(mix(bg, fg, 0.09)),
        border: hex(mix(bg, fg, 0.2)),
        muted: hex(mix(bg, fg, 0.55)),
        accent: hex(accent),
        on_accent: if luminance(accent) > 0.6 { "#111111".into() } else { "#ffffff".into() },
    }
}

fn gtk3_css(p: &Palette, r: i32) -> String {
    let base_theme = if p.dark { "gtk-contained-dark.css" } else { "gtk-contained.css" };
    let Palette { bg, fg, base, raised, border, muted, accent, on_accent, .. } = p;
    format!(
        r#"/* {MARK} */
@import url("resource:///org/gtk/libgtk/theme/Adwaita/{base_theme}");
@define-color theme_bg_color {bg};
@define-color theme_fg_color {fg};
@define-color theme_base_color {base};
@define-color theme_text_color {fg};
@define-color theme_selected_bg_color {accent};
@define-color theme_selected_fg_color {on_accent};
@define-color borders {border};

window, dialog, .background, notebook > stack, assistant {{ background-color: {bg}; color: {fg}; }}
headerbar, .titlebar, menubar, toolbar, actionbar, statusbar, searchbar, .sidebar, placessidebar list, notebook > header {{
  background-image: none; background-color: {bg}; color: {fg}; border-color: {border}; box-shadow: none; }}
.view, iconview, textview text, treeview.view, list, entry, spinbutton, calendar {{ background-color: {base}; color: {fg}; }}
entry, spinbutton {{ background-image: none; border: 1px solid {border}; border-radius: {r}px; box-shadow: none; }}
entry:focus, spinbutton:focus {{ border-color: {accent}; box-shadow: none; }}
button, combobox button {{ background-image: none; background-color: {raised}; color: {fg}; border: 1px solid {border}; border-radius: {r}px; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; }}
button:hover {{ background-color: {border}; }}
button:active, button:checked {{ background-color: {accent}; color: {on_accent}; }}
button.flat, toolbar button, headerbar button.flat, .path-bar button {{ border-color: transparent; background-color: transparent; }}
button.flat:hover, toolbar button:hover, .path-bar button:hover {{ background-color: {raised}; }}
button.suggested-action {{ background-color: {accent}; color: {on_accent}; }}
button:disabled, entry:disabled, label:disabled {{ color: {muted}; }}
menu, .menu, .context-menu, popover, popover.background {{ background-color: {bg}; color: {fg}; border: 1px solid {border}; }}
menuitem:hover, menubar > menuitem:hover {{ background-color: {accent}; color: {on_accent}; box-shadow: none; }}
*:selected, .view:selected, row:selected, entry selection, textview text selection, label selection {{ background-color: {accent}; color: {on_accent}; }}
treeview.view header button {{ background-color: {bg}; border-radius: 0; }}
notebook > header tab {{ color: {muted}; }}
notebook > header tab:checked, notebook > header.top > tabs > tab:checked {{ color: {fg}; box-shadow: inset 0 -3px {accent}; border-color: {accent}; }}
switch {{ background-image: none; background-color: {raised}; border-color: {border}; }}
switch:checked {{ background-color: {accent}; }}
switch slider {{ background-image: none; background-color: {fg}; border-color: {border}; }}
check:checked, radio:checked, progressbar progress, scale highlight {{ background-image: none; background-color: {accent}; color: {on_accent}; border-color: {accent}; }}
scrollbar, scrollbar trough {{ background-color: {base}; border-color: {base}; }}
scrollbar slider {{ background-color: {border}; }}
scrollbar slider:hover {{ background-color: {muted}; }}
tooltip, tooltip.background {{ background-color: {raised}; color: {fg}; border: 1px solid {border}; }}
"#
    )
}

fn openbox_theme(p: &Palette) -> String {
    let Palette { bg, fg, base, raised, border, muted, accent, on_accent, .. } = p;
    format!(
        "# {MARK}
border.width: 1
padding.width: 6
padding.height: 4
window.handle.width: 0
window.client.padding.width: 0
menu.border.width: 1
menu.border.color: {border}
menu.separator.color: {border}
window.active.border.color: {accent}
window.inactive.border.color: {border}
window.active.title.separator.color: {bg}
window.inactive.title.separator.color: {base}
window.active.title.bg: flat solid
window.active.title.bg.color: {bg}
window.inactive.title.bg: flat solid
window.inactive.title.bg.color: {base}
window.active.label.bg: parentrelative
window.inactive.label.bg: parentrelative
window.active.label.text.color: {fg}
window.inactive.label.text.color: {muted}
window.label.text.justify: center
window.active.button.unpressed.bg: parentrelative
window.active.button.unpressed.image.color: {fg}
window.active.button.hover.bg: flat solid
window.active.button.hover.bg.color: {raised}
window.active.button.hover.image.color: {accent}
window.active.button.pressed.bg: flat solid
window.active.button.pressed.bg.color: {accent}
window.active.button.pressed.image.color: {on_accent}
window.inactive.button.unpressed.bg: parentrelative
window.inactive.button.unpressed.image.color: {muted}
menu.title.bg: flat solid
menu.title.bg.color: {bg}
menu.title.text.color: {muted}
menu.items.bg: flat solid
menu.items.bg.color: {bg}
menu.items.text.color: {fg}
menu.items.active.bg: flat solid
menu.items.active.bg.color: {accent}
menu.items.active.text.color: {on_accent}
osd.bg: flat solid
osd.bg.color: {bg}
osd.label.bg: parentrelative
osd.label.text.color: {fg}
osd.border.width: 1
osd.border.color: {accent}
osd.hilight.bg: flat solid
osd.hilight.bg.color: {accent}
osd.unhilight.bg: flat solid
osd.unhilight.bg.color: {raised}
"
    )
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, text)
}

/// ملفات المستخدم نفسه: لو مش إحنا اللي كاتبينها ناخد نسخة .bak مرة واحدة الأول
fn write_user_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Ok(old) = fs::read_to_string(path) {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".before-vdesk");
        if !old.contains(MARK) && !PathBuf::from(&bak).exists() {
            fs::copy(path, bak)?;
        }
    }
    write(path, text)
}

fn openbox_config(dir: &Path) -> std::io::Result<()> {
    let path = dir.join("openbox.xml");
    if fs::read_to_string(&path).is_ok_and(|s| s.contains("vdesk-keys-2")) {
        return Ok(());
    }
    let Ok(mut xml) = fs::read_to_string("/etc/xdg/openbox/rc.xml") else { return Ok(()) };
    let bind = |key: &str, cmd: &str| format!("\n    <keybind key=\"{key}\"><action name=\"Execute\"><command>{cmd}</command></action></keybind>");
    let keys = [
        bind("Super_L", "vdesk menu"),
        bind("C-A-l", "vdesk lock"),
        bind("C-A-t", "x-terminal-emulator"),
        bind("XF86AudioRaiseVolume", "pactl set-sink-volume @DEFAULT_SINK@ +5%"),
        bind("XF86AudioLowerVolume", "pactl set-sink-volume @DEFAULT_SINK@ -5%"),
        bind("XF86AudioMute", "pactl set-sink-mute @DEFAULT_SINK@ toggle"),
    ]
    .concat();
    xml = xml.replacen("<keyboard>", &format!("<keyboard>\n    <!-- vdesk-keys-2 -->{keys}"), 1);
    // اسم الثيم أول <name> جوه <theme>
    if let Some(start) = xml.find("<theme>") {
        if let (Some(a), Some(b)) = (xml[start..].find("<name>"), xml[start..].find("</name>")) {
            xml.replace_range(start + a + 6..start + b, "vdesk");
        }
    }
    if path.exists() {
        fs::copy(&path, dir.join("openbox.xml.before-vdesk"))?;
    }
    write(&path, &xml)
}

fn run(cmd: &str, args: &[&str]) {
    if let Ok(mut child) = Command::new(cmd).args(args).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// بيولّد كل ملفات الثيم ويبلّغ البرامج المفتوحة
pub fn apply(c: &Config) -> std::io::Result<()> {
    let home = glib::home_dir();
    let conf = glib::user_config_dir();
    let vdesk = conf.join("vdesk");
    fs::create_dir_all(&vdesk)?;
    openbox_config(&vdesk)?;
    if !c.theme.apply_to_apps {
        return Ok(());
    }
    let p = palette(c);
    let themes = home.join(".themes");
    write(&themes.join("vdesk/openbox-3/themerc"), &openbox_theme(&p))?;

    // اسمين بالتبادل: تغيير الاسم هو اللي بيخلي التطبيقات المفتوحة تعيد تحميل الثيم
    let css = gtk3_css(&p, c.theme.radius.min(10));
    let current = if fs::read_to_string(themes.join("vdesk-a/gtk-3.0/gtk.css")).is_ok_and(|s| s == css) {
        "vdesk-a"
    } else if fs::read_to_string(themes.join("vdesk-b/gtk-3.0/gtk.css")).is_ok_and(|s| s == css) {
        "vdesk-b"
    } else {
        let previous = fs::read_to_string(vdesk.join("xsettingsd.conf")).unwrap_or_default();
        if previous.contains("\"vdesk-a\"") { "vdesk-b" } else { "vdesk-a" }
    };
    write(&themes.join(current).join("gtk-3.0/gtk.css"), &css)?;

    let (icons, font, dark) = (&c.theme.icon_theme, &c.theme.font, u8::from(p.dark));
    let clean = |s: &str| s.replace(['"', '\n', '\\'], "");
    let (icons, font) = (clean(icons), clean(font));
    write(&vdesk.join("xsettingsd.conf"), &format!("# {MARK}\nNet/ThemeName \"{current}\"\nNet/IconThemeName \"{icons}\"\nGtk/FontName \"{font}\"\nGtk/ApplicationPreferDarkTheme {dark}\n"))?;

    let ini = format!("# {MARK}\n[Settings]\ngtk-theme-name={current}\ngtk-icon-theme-name={icons}\ngtk-font-name={font}\ngtk-application-prefer-dark-theme={dark}\n");
    write_user_file(&conf.join("gtk-3.0/settings.ini"), &ini)?;
    write_user_file(&conf.join("gtk-4.0/settings.ini"), &ini)?;
    write_user_file(&home.join(".gtkrc-2.0"), &format!("# {MARK}\ngtk-icon-theme-name=\"{icons}\"\ngtk-font-name=\"{font}\"\n"))?;
    let Palette { bg, fg, base, raised, accent, on_accent, .. } = &p;
    let names = [
        ("window_bg_color", bg), ("window_fg_color", fg), ("view_bg_color", base), ("view_fg_color", fg),
        ("headerbar_bg_color", bg), ("headerbar_fg_color", fg), ("card_bg_color", raised), ("popover_bg_color", bg),
        ("popover_fg_color", fg), ("accent_color", accent), ("accent_bg_color", accent), ("accent_fg_color", on_accent),
        ("theme_bg_color", bg), ("theme_fg_color", fg), ("theme_base_color", base), ("theme_selected_bg_color", accent),
    ];
    let gtk4: String = names.iter().map(|(n, v)| format!("@define-color {n} {v};\n")).collect();
    write_user_file(&conf.join("gtk-4.0/gtk.css"), &format!("/* {MARK} */\n{gtk4}"))?;

    // داخل جلسة vdesk بس: نبلّغ البرامج المفتوحة
    if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v == "vdesk") {
        run("pkill", &["-HUP", "-x", "xsettingsd"]);
        run("openbox", &["--reconfigure"]);
    }
    Ok(())
}
