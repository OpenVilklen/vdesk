use gtk::{gdk, gdk_pixbuf::{Pixbuf, PixbufRotation}, glib, prelude::*};
use std::{cell::RefCell, path::PathBuf, rc::Rc};
use vkit::{button, tr};

#[derive(Default)]
struct State {
    files: Vec<PathBuf>,
    index: usize,
    original: Option<Pixbuf>,
    zoom: Option<f64>, // None = fit to window
}

fn is_image(p: &std::path::Path) -> bool {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    ["png", "jpg", "jpeg", "gif", "bmp", "svg", "webp", "tif", "tiff", "ico"].contains(&ext.as_str())
}

struct App {
    window: gtk::Window,
    scroll: gtk::ScrolledWindow,
    image: gtk::Image,
    state: RefCell<State>,
}

impl App {
    fn open(&self, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        let mut files: Vec<PathBuf> = path.parent()
            .and_then(|d| std::fs::read_dir(d).ok())
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| is_image(p)).collect())
            .unwrap_or_default();
        files.sort();
        if !files.contains(&path) {
            files = vec![path.clone()];
        }
        let index = files.iter().position(|p| *p == path).unwrap_or(0);
        {
            let mut s = self.state.borrow_mut();
            s.files = files;
            s.index = index;
        }
        self.load();
    }

    fn load(&self) {
        let path = {
            let s = self.state.borrow();
            s.files.get(s.index).cloned()
        };
        let Some(path) = path else { return };
        let pix = Pixbuf::from_file(&path);
        self.window.set_title(&match &pix {
            Ok(_) => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Err(_) => tr("Cannot open image", "تعذر فتح الصورة").into(),
        });
        {
            let mut s = self.state.borrow_mut();
            s.original = pix.ok();
            s.zoom = None;
        }
        self.draw();
    }

    fn draw(&self) {
        let s = self.state.borrow();
        let Some(p) = &s.original else { return self.image.clear() };
        let a = self.scroll.allocation();
        let fit = (a.width() as f64 / p.width() as f64)
            .min(a.height() as f64 / p.height() as f64).min(1.0);
        let z = s.zoom.unwrap_or(fit);
        let w = ((p.width() as f64 * z) as i32).clamp(1, 8000);
        let h = ((p.height() as f64 * z) as i32).clamp(1, 8000);
        self.image.set_from_pixbuf(
            p.scale_simple(w, h, gtk::gdk_pixbuf::InterpType::Bilinear).as_ref());
    }

    fn step(&self, d: isize) {
        {
            let mut s = self.state.borrow_mut();
            let n = s.files.len() as isize;
            if n == 0 { return; }
            s.index = (s.index as isize + d).rem_euclid(n) as usize;
        }
        self.load();
    }

    fn zoom(&self, factor: Option<f64>) {
        {
            let mut s = self.state.borrow_mut();
            let Some(w) = s.original.as_ref().map(|p| p.width()) else { return };
            let shown = self.image.pixbuf().map(|p| p.width() as f64 / w as f64).unwrap_or(1.0);
            s.zoom = factor.map(|f| (shown * f).clamp(0.05, 8.0));
        }
        self.draw();
    }

    fn rotate(&self) {
        {
            let mut s = self.state.borrow_mut();
            s.original = s.original.as_ref()
                .and_then(|p| p.rotate_simple(PixbufRotation::Clockwise));
        }
        self.draw();
    }
}

fn main() {
    if let Err(e) = vkit::init("vview") {
        eprintln!("vview: {e}");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("Images", "الصور"));
    window.set_default_size(800, 560);
    window.set_icon_name(Some("image-x-generic"));
    let image = gtk::Image::new();
    let scroll = gtk::ScrolledWindow::builder().child(&image).build();
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let prev = button(&bar, "go-previous", tr("Previous", "السابق"));
    let next = button(&bar, "go-next", tr("Next", "التالي"));
    let out = button(&bar, "zoom-out", tr("Zoom out", "تصغير"));
    let inn = button(&bar, "zoom-in", tr("Zoom in", "تكبير"));
    let fit = button(&bar, "zoom-fit-best", tr("Fit", "ملاءمة"));
    let rot = button(&bar, "object-rotate-right", tr("Rotate", "تدوير"));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.pack_start(&scroll, true, true, 0);
    root.pack_start(&bar, false, false, 2);
    window.add(&root);
    let app = Rc::new(App { window, scroll, image, state: Default::default() });

    let a = app.clone(); prev.connect_clicked(move |_| a.step(-1));
    let a = app.clone(); next.connect_clicked(move |_| a.step(1));
    let a = app.clone(); out.connect_clicked(move |_| a.zoom(Some(0.8)));
    let a = app.clone(); inn.connect_clicked(move |_| a.zoom(Some(1.25)));
    let a = app.clone(); fit.connect_clicked(move |_| a.zoom(None));
    let a = app.clone(); rot.connect_clicked(move |_| a.rotate());
    let a = app.clone();
    app.window.connect_key_press_event(move |_, k| {
        use gdk::keys::constants as key;
        match k.keyval() {
            key::Left => a.step(-1),
            key::Right => a.step(1),
            key::plus | key::equal => a.zoom(Some(1.25)),
            key::minus => a.zoom(Some(0.8)),
            key::_0 => a.zoom(None),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    // Refit when the window size changes.
    let a = app.clone();
    let last = std::cell::Cell::new((0, 0));
    app.scroll.connect_size_allocate(move |_, r| {
        if last.replace((r.width(), r.height())) != (r.width(), r.height()) {
            let a = a.clone();
            glib::idle_add_local_once(move || a.draw());
        }
    });
    app.window.connect_destroy(|_| gtk::main_quit());
    app.window.show_all();
    if let Some(p) = std::env::args_os().nth(1) {
        app.open(p.into());
    }
    gtk::main();
}
