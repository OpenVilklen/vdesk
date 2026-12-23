use gtk::{glib, prelude::*};
use std::{cell::Cell, process::Command, rc::Rc};
use vkit::{confirm, error, tr};

fn output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).env("LC_ALL", "C.UTF-8").output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Debian package names only, so a name can never be read as an option.
fn valid(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "+-.:".contains(c))
}

fn installed(name: &str) -> bool {
    output("dpkg-query", &["-W", "-f=${db:Status-Status}", "--", name]) == "installed"
}

fn main() {
    if let Err(e) = vkit::init("vstore") {
        eprintln!("vstore: {e}");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("Software", "المتجر"));
    window.set_default_size(820, 600);
    window.set_icon_name(Some("system-software-install"));
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(tr("Search, then press Enter", "اكتب ثم اضغط Enter")));
    let update = gtk::Button::with_label(tr("Refresh list", "تحديث القائمة"));
    let action = gtk::Button::with_label(tr("Install", "تثبيت"));
    action.set_sensitive(false);
    let store = gtk::ListStore::new(&[String::static_type(), String::static_type()]);
    let view = gtk::TreeView::with_model(&store);
    for (i, title) in [tr("Package", "الحزمة"), tr("Description", "الوصف")].iter().enumerate() {
        let col = gtk::TreeViewColumn::new();
        col.set_title(title);
        let cell = gtk::CellRendererText::new();
        gtk::prelude::TreeViewColumnExt::pack_start(&col, &cell, true);
        gtk::prelude::TreeViewColumnExt::add_attribute(&col, &cell, "text", i as i32);
        col.set_resizable(true);
        view.append_column(&col);
    }
    let info = gtk::Label::builder().wrap(true).xalign(0.0).selectable(true).margin(6).build();
    let (log, append) = vkit::log_view();
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    top.pack_start(&search, true, true, 0);
    top.pack_start(&update, false, false, 0);
    let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    bottom.pack_start(&info, true, true, 0);
    bottom.pack_end(&action, false, false, 0);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_border_width(8);
    root.pack_start(&top, false, false, 0);
    root.pack_start(&gtk::ScrolledWindow::builder().child(&view).build(), true, true, 0);
    root.pack_start(&bottom, false, false, 0);
    root.pack_start(&log, false, false, 0);
    window.add(&root);

    let busy = Rc::new(Cell::new(false));
    let selected = {
        let view = view.clone();
        move || -> Option<String> {
            let (model, it) = view.selection().selected()?;
            model.value(&it, 0).get::<String>().ok().filter(|n| valid(n))
        }
    };
    let refresh = {
        let (selected, action, info, busy) = (selected.clone(), action.clone(), info.clone(), busy.clone());
        Rc::new(move || {
            let Some(name) = selected() else {
                action.set_sensitive(false);
                return info.set_text("");
            };
            let show = output("apt-cache", &["show", "--no-all-versions", "--", &name]);
            let field = |k: &str| show.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
            info.set_text(&format!("{name}  {}\n{} KiB", field("Version: "), field("Installed-Size: ")));
            action.set_label(if installed(&name) { tr("Remove", "إزالة") } else { tr("Install", "تثبيت") });
            action.set_sensitive(!busy.get());
        })
    };
    let r = refresh.clone();
    view.selection().connect_changed(move |_| r());

    let s = store.clone();
    search.connect_activate(move |e| {
        let text = e.text();
        let words: Vec<&str> = text.split_whitespace().filter(|w| valid(w)).collect();
        s.clear();
        if words.is_empty() {
            return;
        }
        let mut args = vec!["search", "--names-only", "--"];
        args.extend(&words);
        for l in output("apt-cache", &args).lines().take(300) {
            if let Some((name, text)) = l.split_once(" - ") {
                s.insert_with_values(None, &[(0, &name), (1, &text)]);
            }
        }
    });

    let run = {
        let (busy, update, action, window, append, refresh) =
            (busy.clone(), update.clone(), action.clone(), window.clone(), append.clone(), refresh.clone());
        Rc::new(move |apt: Vec<String>| {
            busy.set(true);
            update.set_sensitive(false);
            action.set_sensitive(false);
            let mut argv = vec!["pkexec", "env", "DEBIAN_FRONTEND=noninteractive", "apt-get",
                "-y", "-o", "Dpkg::Options::=--force-confold"];
            argv.extend(apt.iter().map(String::as_str));
            let line = append.clone();
            let (busy, update, window, refresh) = (busy.clone(), update.clone(), window.clone(), refresh.clone());
            vkit::stream(&argv, None, move |s| line(s), move |ok| {
                busy.set(false);
                update.set_sensitive(true);
                refresh();
                if !ok {
                    error(&window, tr("The operation failed. See the log.", "فشلت العملية، راجع السجل."));
                }
            });
        })
    };
    let r = run.clone();
    update.connect_clicked(move |_| r(vec!["update".into()]));
    let w = window.clone();
    action.connect_clicked(move |_| {
        let Some(name) = selected() else { return };
        let verb = if installed(&name) { "remove" } else { "install" };
        // Show everything apt would change before doing it.
        let changes: Vec<String> = output("apt-get", &["-s", verb, "--", &name]).lines()
            .filter(|l| l.starts_with("Inst ") || l.starts_with("Remv "))
            .map(|l| l.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
            .collect();
        if changes.is_empty() {
            return error(&w, tr("Nothing can be changed. Try refreshing the list.", "لا يوجد ما يمكن تغييره، جرب تحديث القائمة."));
        }
        let mut list = changes.iter().take(20).cloned().collect::<Vec<_>>().join("\n");
        if changes.len() > 20 {
            list.push_str(&format!("\n… +{}", changes.len() - 20));
        }
        if confirm(&w, &format!("{}\n\n{list}", tr("Apply these changes?", "تنفيذ هذه التغييرات؟"))) {
            run(vec![verb.into(), "--".into(), name]);
        }
    });
    window.connect_delete_event(move |w, _| {
        // Closing in the middle of an apt run would leave it half done.
        if busy.get() {
            error(w, tr("Please wait for the operation to finish.", "انتظر حتى تنتهي العملية."));
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.connect_destroy(|_| gtk::main_quit());
    window.show_all();
    gtk::main();
}

