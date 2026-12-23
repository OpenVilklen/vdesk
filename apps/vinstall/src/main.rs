use gtk::{glib, prelude::*};
use std::{cell::Cell, process::Command, rc::Rc};
use vkit::{error, tr};

const BACKEND: &str = "/usr/local/libexec/vinstall-backend";

/// (path, description) of every writable whole disk.
fn disks() -> Vec<(String, String)> {
    let text = Command::new("lsblk").args(["-dnpo", "NAME,TYPE,RO,SIZE,MODEL"]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    text.lines().filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() >= 4 && f[1] == "disk" && f[2] == "0" && !f[0].contains("zram"))
            .then(|| (f[0].to_string(), format!("{}  {}  {}", f[0], f[3], f[4..].join(" "))))
    }).collect()
}

fn main() {
    if let Err(e) = vkit::init("vinstall") {
        eprintln!("vinstall: {e}");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("Install system", "تثبيت النظام"));
    window.set_default_size(640, 520);
    window.set_icon_name(Some("system-software-install"));
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(12).margin(12).build();
    let disk = gtk::ComboBoxText::new();
    for (path, label) in disks() {
        disk.append(Some(&path), &label);
    }
    let entry = |secret: bool| gtk::Entry::builder().visibility(!secret).hexpand(true).build();
    let (user, host, pass, again, typed) = (entry(false), entry(false), entry(true), entry(true), entry(false));
    host.set_text("vdesk");
    let fields: [(&str, &gtk::Widget); 6] = [
        (tr("Disk (will be erased)", "القرص (سيتم مسحه)"), disk.upcast_ref()),
        (tr("User name", "اسم المستخدم"), user.upcast_ref()),
        (tr("Computer name", "اسم الجهاز"), host.upcast_ref()),
        (tr("Password", "كلمة المرور"), pass.upcast_ref()),
        (tr("Password again", "كلمة المرور مرة أخرى"), again.upcast_ref()),
        (tr("Type the disk name to confirm", "اكتب اسم القرص للتأكيد"), typed.upcast_ref()),
    ];
    for (row, (label, widget)) in fields.iter().enumerate() {
        grid.attach(&gtk::Label::builder().label(*label).xalign(0.0).build(), 0, row as i32, 1, 1);
        grid.attach(*widget, 1, row as i32, 1, 1);
    }
    let start = gtk::Button::with_label(tr("Erase disk and install", "امسح القرص وثبت"));
    let (log, append) = vkit::log_view();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.pack_start(&grid, false, false, 0);
    root.pack_start(&start, false, false, 0);
    root.pack_start(&log, true, true, 0);
    window.add(&root);

    let busy = Rc::new(Cell::new(false));
    let (w, b) = (window.clone(), busy.clone());
    start.connect_clicked(move |button| {
        let Some(target) = disk.active_id() else {
            return error(&w, tr("Choose a disk", "اختر قرصا"));
        };
        let password = pass.text();
        if password.is_empty() || password != again.text() {
            return error(&w, tr("Passwords are empty or different", "كلمتا المرور فارغتان أو مختلفتان"));
        }
        if typed.text() != target {
            return error(&w, &format!("{} {target}", tr("To confirm, type", "للتأكيد اكتب")));
        }
        b.set(true);
        button.set_sensitive(false);
        let line = append.clone();
        let (w, b) = (w.clone(), b.clone());
        let (name, machine) = (user.text(), host.text());
        vkit::stream(
            &["pkexec", BACKEND, &target, &name, &machine],
            Some(&format!("{password}\n")),
            move |s| line(s),
            move |ok| {
                b.set(false);
                // The button stays disabled: restart the program to try again.
                if !ok {
                    error(&w, tr("Installation failed. See the log.", "فشل التثبيت، راجع السجل."));
                }
            },
        );
    });
    window.connect_delete_event(move |w, _| {
        if busy.get() {
            error(w, tr("Installation is running.", "التثبيت شغال."));
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.connect_destroy(|_| gtk::main_quit());
    window.show_all();
    gtk::main();
}
