//! قراءة التطبيقات من ملفات .desktop
use gtk::gio;
use gtk::gio::prelude::*;
use gtk::prelude::*;

pub const CATEGORIES: &[(&str, &str, &str, &str)] = &[
    ("Utility", "Accessories", "أدوات", "applications-utilities"),
    ("Development", "Programming", "برمجة", "applications-development"),
    ("Network", "Internet", "إنترنت", "applications-internet"),
    ("Office", "Office", "مكتب", "applications-office"),
    ("Graphics", "Graphics", "رسوم", "applications-graphics"),
    ("AudioVideo", "Multimedia", "وسائط", "applications-multimedia"),
    ("Game", "Games", "ألعاب", "applications-games"),
    ("Settings", "Preferences", "إعدادات", "preferences-desktop"),
    ("System", "System", "النظام", "applications-system"),
];

#[derive(Clone)]
pub struct App {
    pub info: gio::AppInfo,
    pub id: String,
    pub name: String,
    pub description: String,
    pub categories: String,
}

impl App {
    pub fn matches(&self, query: &str) -> bool {
        let q = query.to_lowercase();
        [&self.name, &self.description, &self.id].iter().any(|s| s.to_lowercase().contains(&q))
    }

    pub fn image(&self, size: i32) -> gtk::Image {
        let img = match self.info.icon() {
            Some(icon) => gtk::Image::from_gicon(&icon, gtk::IconSize::Dnd),
            None => gtk::Image::from_icon_name(Some("application-x-executable"), gtk::IconSize::Dnd),
        };
        img.set_pixel_size(size);
        img
    }

    pub fn launch(&self) {
        if let Err(e) = self.info.launch(&[], None::<&gio::AppLaunchContext>) {
            eprintln!("vdesk: cannot launch {}: {e}", self.name);
        }
    }
}

pub fn all() -> Vec<App> {
    let mut apps: Vec<App> = gio::AppInfo::all()
        .into_iter()
        .filter(|a| a.should_show())
        .map(|info| App {
            id: info.id().map(|s| s.to_string()).unwrap_or_default(),
            name: info.display_name().to_string(),
            description: info.description().map(|s| s.to_string()).unwrap_or_default(),
            categories: info.downcast_ref::<gio::DesktopAppInfo>().and_then(|d| d.categories()).map(|s| s.to_string()).unwrap_or_default(),
            info,
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}
