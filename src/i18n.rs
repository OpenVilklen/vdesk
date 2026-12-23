//! لغة الواجهة: إنجليزي افتراضي، وعربي بس لو لغة النظام (أو الإعدادات) عربي
use std::sync::atomic::{AtomicBool, Ordering};

static ARABIC: AtomicBool = AtomicBool::new(false);

/// setting = "auto" | "en" | "ar"
pub fn set(setting: &str) {
    let arabic = match setting {
        "ar" => true,
        "en" => false,
        // نفس ترتيب أولوية gettext
        _ => ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
            .is_some_and(|l| l.starts_with("ar")),
    };
    ARABIC.store(arabic, Ordering::Relaxed);
}

pub fn rtl() -> bool {
    ARABIC.load(Ordering::Relaxed)
}

pub fn tr(en: &'static str, ar: &'static str) -> &'static str {
    if rtl() {
        ar
    } else {
        en
    }
}

pub fn direction() -> gtk::TextDirection {
    if rtl() {
        gtk::TextDirection::Rtl
    } else {
        gtk::TextDirection::Ltr
    }
}
