//! كل الإعدادات في ملف واحد: ~/.config/vdesk/config.toml
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APPLETS: &[(&str, &str, &str)] = &[
    ("menu", "Application menu", "قائمة التطبيقات"),
    ("launchers", "Launchers", "الاختصارات"),
    ("tasks", "Window list", "النوافذ المفتوحة"),
    ("spacer", "Flexible space", "مساحة فاضية"),
    ("separator", "Separator", "فاصل"),
    ("workspaces", "Workspaces", "أسطح المكتب"),
    ("tray", "System tray", "أيقونات البرامج"),
    ("network", "Network", "الشبكة"),
    ("volume", "Volume", "الصوت"),
    ("battery", "Battery", "البطارية"),
    ("clock", "Clock", "الساعة"),
    ("show-desktop", "Show desktop", "إظهار سطح المكتب"),
];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    Top,
    Bottom,
    Left,
    Right,
}

impl Position {
    pub fn vertical(self) -> bool {
        matches!(self, Position::Left | Position::Right)
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Panel {
    pub position: Position,
    pub size: i32,
    /// طول الشريط كنسبة من الشاشة (100 = بعرض الشاشة كلها)
    pub length: i32,
    /// مسافة بين الشريط وحافة الشاشة (شريط عائم)
    pub margin: i32,
    pub applets: Vec<String>,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            position: Position::Bottom,
            size: 40,
            length: 100,
            margin: 0,
            applets: list(&["menu", "launchers", "separator", "tasks", "spacer", "workspaces", "tray", "network", "volume", "battery", "clock", "show-desktop"]),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Theme {
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub opacity: f64,
    pub radius: i32,
    pub font: String,
    pub icon_theme: String,
    /// نطبّق نفس الثيم على النوافذ والتطبيقات
    pub apply_to_apps: bool,
    /// CSS إضافي بيتطبق فوق كل حاجة
    pub custom_css: String,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            background: "#2b2b2f".into(),
            foreground: "#eeeeee".into(),
            accent: "#35a854".into(),
            opacity: 0.96,
            radius: 6,
            font: "Sans 10".into(),
            icon_theme: "Papirus-Dark".into(),
            apply_to_apps: true,
            custom_css: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Menu {
    pub label: String,
    pub icon: String,
    pub width: i32,
    pub height: i32,
    pub icon_size: i32,
    pub show_categories: bool,
    pub show_descriptions: bool,
    pub favorites: Vec<String>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu {
            label: String::new(),
            icon: "start-here".into(),
            width: 600,
            height: 480,
            icon_size: 28,
            show_categories: true,
            show_descriptions: true,
            favorites: list(&["vfiles.desktop", "vedit.desktop", "vterm.desktop"]),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Desktop {
    pub color_top: String,
    pub color_bottom: String,
    /// مسار صورة (لو فاضي يتستخدم التدرج)
    pub wallpaper: String,
}

impl Default for Desktop {
    fn default() -> Self {
        Desktop { color_top: "#1d2b3a".into(), color_bottom: "#3b6e5a".into(), wallpaper: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Session {
    pub lock_after_minutes: u32,
    pub lock_command: String,
    pub logout_command: String,
    pub reboot_command: String,
    pub poweroff_command: String,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            lock_after_minutes: 10,
            lock_command: String::new(),
            logout_command: "openbox --exit".into(),
            reboot_command: "loginctl reboot || systemctl reboot || reboot".into(),
            poweroff_command: "loginctl poweroff || systemctl poweroff || poweroff".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Windows {
    /// openbox title layout: N icon, L title, I minimize, M maximize, C close
    pub buttons: String,
    pub focus_follows_mouse: bool,
    pub workspaces: u32,
}

impl Default for Windows {
    fn default() -> Self {
        Windows { buttons: "NLIMC".into(), focus_follows_mouse: false, workspaces: 4 }
    }
}

/// openbox key names: C = Ctrl, A = Alt, S = Shift, W = Super
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Shortcuts {
    pub menu: String,
    pub terminal: String,
    pub files: String,
    pub screenshot: String,
    pub lock: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            menu: "Super_L".into(),
            terminal: "C-A-t".into(),
            files: "C-A-f".into(),
            screenshot: "Print".into(),
            lock: "C-A-l".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub clock_format: String,
    pub task_labels: bool,
    /// "auto" (حسب لغة النظام) أو "en" أو "ar"
    pub language: String,
    pub version: u32,
    pub session: Session,
    pub windows: Windows,
    pub shortcuts: Shortcuts,
    pub theme: Theme,
    pub menu: Menu,
    pub desktop: Desktop,
    pub panels: Vec<Panel>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            clock_format: "%H:%M".into(),
            task_labels: true,
            language: "auto".into(),
            version: 2,
            session: Session::default(),
            windows: Windows::default(),
            shortcuts: Shortcuts::default(),
            theme: Theme::default(),
            menu: Menu::default(),
            desktop: Desktop::default(),
            panels: vec![Panel::default()],
        }
    }
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

pub fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("vdesk/config.toml")
}

impl Config {
    /// ملف مش موجود = الافتراضي. ملف غلط = رسالة خطأ (والقديم يفضل شغال).
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(path()) {
            Ok(text) => {
                let mut c: Config = toml::from_str(&text).map_err(|e| e.to_string())?;
                if !text.lines().any(|l| l.starts_with("version")) {
                    c.upgrade_from_1();
                }
                c.sanitize();
                Ok(c)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// ملف من 0.1: نضيف أيقونات الحالة ونشيل الاسم العربي الافتراضي
    fn upgrade_from_1(&mut self) {
        self.version = 2;
        if self.menu.label == "القائمة" {
            self.menu.label.clear();
        }
        if let Some(p) = self.panels.iter_mut().find(|p| p.applets.iter().any(|a| a == "clock")) {
            let at = p.applets.iter().position(|a| a == "clock").unwrap_or(0);
            p.applets.splice(at..at, list(&["tray", "network", "volume", "battery"]));
        }
    }

    fn sanitize(&mut self) {
        for p in &mut self.panels {
            p.size = p.size.clamp(24, 128);
            p.length = p.length.clamp(20, 100);
            p.margin = p.margin.clamp(0, 64);
        }
        self.windows.workspaces = self.windows.workspaces.clamp(1, 12);
        self.theme.opacity = self.theme.opacity.clamp(0.1, 1.0);
        self.theme.radius = self.theme.radius.clamp(0, 32);
        self.menu.width = self.menu.width.clamp(300, 1200);
        self.menu.height = self.menu.height.clamp(250, 900);
        self.menu.icon_size = self.menu.icon_size.clamp(16, 64);
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, toml::to_string_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, p)
    }

    /// قوالب جاهزة تغيّر شكل سطح المكتب بضغطة
    pub fn apply_preset(&mut self, name: &str) {
        match name {
            "cinnamon" => {
                self.panels = vec![Panel::default()];
                self.task_labels = true;
                self.theme.radius = 6;
            }
            "modern" => {
                self.panels = vec![Panel {
                    size: 48,
                    margin: 8,
                    applets: list(&["spacer", "menu", "launchers", "tasks", "spacer", "tray", "network", "volume", "battery", "clock"]),
                    ..Panel::default()
                }];
                self.task_labels = false;
                self.theme.radius = 14;
            }
            "dock" => {
                self.panels = vec![
                    Panel { position: Position::Top, size: 30, applets: list(&["menu", "spacer", "clock", "spacer", "tray", "network", "volume", "battery", "workspaces"]), ..Panel::default() },
                    Panel { size: 56, length: 60, margin: 6, applets: list(&["spacer", "launchers", "separator", "tasks", "spacer"]), ..Panel::default() },
                ];
                self.task_labels = false;
                self.theme.radius = 16;
            }
            "side" => {
                self.panels = vec![Panel {
                    position: Position::Left,
                    size: 52,
                    applets: list(&["menu", "separator", "launchers", "tasks", "spacer", "tray", "network", "volume", "battery", "clock", "show-desktop"]),
                    ..Panel::default()
                }];
                self.task_labels = false;
                self.theme.radius = 8;
            }
            _ => {}
        }
    }
}
