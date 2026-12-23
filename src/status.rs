//! أيقونات الصوت والشبكة والبطارية
use crate::i18n::tr;
use crate::panel::Updater;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).env("LC_ALL", "C.UTF-8").stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn spawn(cmd: &str, args: &[&str]) {
    match Command::new(cmd).args(args).spawn() {
        Ok(mut c) => {
            std::thread::spawn(move || c.wait());
        }
        Err(e) => eprintln!("vdesk: {cmd}: {e}"),
    }
}

fn button(size: i32) -> (gtk::Button, gtk::Image) {
    let b = gtk::Button::new();
    b.set_relief(gtk::ReliefStyle::None);
    b.set_focus_on_click(false);
    let i = gtk::Image::new();
    i.set_pixel_size(size);
    b.add(&i);
    (b, i)
}

fn set_icon(i: &gtk::Image, name: &str, size: i32) {
    i.set_from_icon_name(Some(name), gtk::IconSize::LargeToolbar);
    i.set_pixel_size(size);
}

fn item(menu: &gtk::Menu, label: &str, f: impl Fn() + 'static) {
    let m = gtk::MenuItem::with_label(label);
    m.connect_activate(move |_| f());
    menu.append(&m);
}

fn popup(menu: &gtk::Menu, b: &gtk::Button) {
    menu.show_all();
    menu.popup_at_widget(b, gtk::gdk::Gravity::NorthWest, gtk::gdk::Gravity::SouthWest, None);
}

// ---------- الصوت ----------

/// عداد بيزيد مع كل حدث من pactl، بدل ما نسأل كل شوية
static AUDIO_EVENTS: AtomicU64 = AtomicU64::new(1);

fn watch_audio() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            let Ok(mut child) = Command::new("pactl").arg("subscribe").env("LC_ALL", "C").stdout(Stdio::piped()).spawn() else { return };
            if let Some(out) = child.stdout.take() {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if line.contains("sink") || line.contains("server") {
                        AUDIO_EVENTS.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            let _ = child.wait();
        });
    });
}

fn volume_state() -> Option<(u32, bool)> {
    let v = output("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])?;
    let percent = v.split('/').nth(1)?.trim().trim_end_matches('%').parse().ok()?;
    let muted = output("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])?.contains("yes");
    Some((percent, muted))
}

fn change_volume(step: &str) {
    spawn("pactl", &["set-sink-volume", "@DEFAULT_SINK@", step]);
}

pub fn volume(bar: &gtk::Box, size: i32) -> Updater {
    watch_audio();
    let (b, image) = button(size);
    b.add_events(gtk::gdk::EventMask::SCROLL_MASK);
    b.connect_scroll_event(|_, e| {
        match e.direction() {
            gtk::gdk::ScrollDirection::Up => change_volume("+5%"),
            gtk::gdk::ScrollDirection::Down => change_volume("-5%"),
            _ => {}
        }
        glib::Propagation::Stop
    });
    b.connect_clicked(|b| {
        let m = gtk::Menu::new();
        for p in ["100%", "75%", "50%", "25%"] {
            item(&m, p, move || change_volume(p));
        }
        item(&m, tr("Mute / unmute", "كتم / تشغيل"), || spawn("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]));
        item(&m, tr("Sound settings", "إعدادات الصوت"), || spawn("pavucontrol", &[]));
        popup(&m, b);
    });
    bar.pack_start(&b, false, false, 0);
    let seen = Cell::new(0);
    let update = move || {
        let now = AUDIO_EVENTS.load(Ordering::Relaxed);
        if seen.replace(now) == now {
            return;
        }
        let (name, tip) = match volume_state() {
            None => ("audio-volume-muted", tr("No audio server", "مفيش خدمة صوت").to_string()),
            Some((v, muted)) => {
                let name = if muted || v == 0 {
                    "audio-volume-muted"
                } else if v < 34 {
                    "audio-volume-low"
                } else if v < 67 {
                    "audio-volume-medium"
                } else {
                    "audio-volume-high"
                };
                (name, format!("{} {v}%", tr("Volume", "الصوت")))
            }
        };
        set_icon(&image, name, size);
        b.set_tooltip_text(Some(&tip));
    };
    update();
    Box::new(update)
}

// ---------- الشبكة ----------

/// (متصل؟ ، لاسلكي؟)
fn link() -> (bool, bool) {
    let mut found = (false, false);
    for e in std::fs::read_dir("/sys/class/net").into_iter().flatten().flatten() {
        let p = e.path();
        // الكروت الحقيقية بس (من غير lo والكباري الوهمية)
        if !p.join("device").exists() {
            continue;
        }
        if std::fs::read_to_string(p.join("operstate")).is_ok_and(|s| s.trim() == "up") {
            let wireless = p.join("wireless").exists();
            if !wireless {
                return (true, false);
            }
            found = (true, true);
        }
    }
    found
}

fn network_settings() {
    if glib::find_program_in_path("nm-connection-editor").is_some() {
        spawn("nm-connection-editor", &[]);
    } else {
        spawn("x-terminal-emulator", &["-e", "nmtui"]);
    }
}

/// سطور nmcli بالشكل IN-USE:SIGNAL:SSID
fn wifi_list() -> Vec<(bool, u32, String)> {
    let text = output("nmcli", &["-t", "-f", "IN-USE,SIGNAL,SSID", "device", "wifi", "list", "--rescan", "no"]).unwrap_or_default();
    let mut list: Vec<(bool, u32, String)> = Vec::new();
    for line in text.lines() {
        let mut f = line.splitn(3, ':');
        let (Some(used), Some(signal), Some(ssid)) = (f.next(), f.next(), f.next()) else { continue };
        let ssid = ssid.replace("\\:", ":").replace("\\\\", "\\");
        if !ssid.is_empty() && !list.iter().any(|x| x.2 == ssid) {
            list.push((used == "*", signal.parse().unwrap_or(0), ssid));
        }
    }
    list.truncate(12);
    list
}

pub fn network(bar: &gtk::Box, size: i32) -> Updater {
    let (b, image) = button(size);
    b.connect_clicked(|b| {
        let m = gtk::Menu::new();
        for (used, signal, ssid) in wifi_list() {
            let label = format!("{}{ssid}  ({signal}%)", if used { "✓ " } else { "" });
            item(&m, &label, move || {
                let ssid = ssid.clone();
                std::thread::spawn(move || {
                    // لو محتاج باسورد الاتصال المباشر هيفشل، فنفتح nmtui
                    if output("nmcli", &["device", "wifi", "connect", &ssid]).is_none() {
                        spawn("x-terminal-emulator", &["-e", "nmtui-connect"]);
                    }
                });
            });
        }
        item(&m, tr("Network settings", "إعدادات الشبكة"), network_settings);
        popup(&m, b);
    });
    bar.pack_start(&b, false, false, 0);
    let last = Cell::new(None);
    let ticks = Cell::new(0u32);
    let update = move || {
        // مرة كل ثانيتين كفاية
        let t = ticks.replace(ticks.get().wrapping_add(1));
        if t % 8 != 0 {
            return;
        }
        let now = link();
        if last.replace(Some(now)) == Some(now) {
            return;
        }
        let (name, tip) = match now {
            (false, _) => ("network-offline", tr("Disconnected", "مش متصل")),
            (true, true) => ("network-wireless", tr("Wi-Fi connected", "متصل واي فاي")),
            (true, false) => ("network-wired", tr("Wired connection", "متصل بالكابل")),
        };
        set_icon(&image, name, size);
        b.set_tooltip_text(Some(tip));
    };
    update();
    Box::new(update)
}

// ---------- البطارية ----------

fn battery_state() -> Option<(u32, String)> {
    let dir = std::fs::read_dir("/sys/class/power_supply")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| std::fs::read_to_string(p.join("type")).is_ok_and(|t| t.trim() == "Battery") && p.join("capacity").exists())?;
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok().map(|s| s.trim().to_string());
    Some((read("capacity")?.parse().ok()?, read("status").unwrap_or_default()))
}

pub fn battery(bar: &gtk::Box, size: i32) -> Option<Updater> {
    battery_state()?; // جهاز من غير بطارية: مانعرضش حاجة
    let (b, image) = button(size);
    bar.pack_start(&b, false, false, 0);
    let last = RefCell::new(None);
    let ticks = Cell::new(0u32);
    let warned = Cell::new(false);
    let update = move || {
        let t = ticks.replace(ticks.get().wrapping_add(1));
        if t % 20 != 0 {
            return;
        }
        let now = battery_state();
        if *last.borrow() == now {
            return;
        }
        if let Some((level, status)) = &now {
            let charging = status == "Charging";
            let name = match level {
                0..=10 => "battery-caution",
                11..=35 => "battery-low",
                36..=80 => "battery-good",
                _ => "battery-full",
            };
            let name = if charging { format!("{name}-charging") } else { name.to_string() };
            set_icon(&image, &name, size);
            b.set_tooltip_text(Some(&format!("{} {level}%", tr("Battery", "البطارية"))));
            let low = *level <= 10 && !charging;
            if low && !warned.get() {
                spawn("notify-send", &["-u", "critical", tr("Battery low", "البطارية قربت تخلص"), &format!("{level}%")]);
            }
            warned.set(low);
        }
        *last.borrow_mut() = now;
    };
    update();
    Some(Box::new(update))
}
