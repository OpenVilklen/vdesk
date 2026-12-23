use gtk::{glib, prelude::*};
use std::{cell::Cell, fs};
use vkit::{button, confirm, error, tr};

/// (busy, total) CPU time since boot.
fn cpu() -> (u64, u64) {
    let s = fs::read_to_string("/proc/stat").unwrap_or_default();
    let v: Vec<u64> = s.lines().next().unwrap_or("").split_whitespace()
        .skip(1).take(8).filter_map(|x| x.parse().ok()).collect();
    let total: u64 = v.iter().sum();
    let idle = v.get(3).unwrap_or(&0) + v.get(4).unwrap_or(&0);
    (total - idle, total)
}

fn field(text: &str, key: &str) -> u64 {
    text.lines().find_map(|l| l.strip_prefix(key))
        .and_then(|r| r.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

/// (pid, name, resident memory in MiB)
fn processes() -> Vec<(u32, String, f64)> {
    let Ok(dir) = fs::read_dir("/proc") else { return Vec::new() };
    dir.flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        let s = fs::read_to_string(e.path().join("status")).ok()?;
        let name = s.lines().find_map(|l| l.strip_prefix("Name:"))?.trim().to_string();
        Some((pid, name, field(&s, "VmRSS:") as f64 / 1024.0))
    }).collect()
}

fn main() {
    if let Err(e) = vkit::init("vmon") {
        eprintln!("vmon: {e}");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(tr("System Monitor", "مراقب النظام"));
    window.set_default_size(560, 500);
    window.set_icon_name(Some("utilities-system-monitor"));
    let cpu_bar = gtk::ProgressBar::builder().show_text(true).build();
    let mem_bar = gtk::ProgressBar::builder().show_text(true).build();
    let store = gtk::ListStore::new(&[u32::static_type(), String::static_type(), f64::static_type()]);
    let view = gtk::TreeView::with_model(&store);
    for (i, title) in ["PID", tr("Name", "الاسم"), tr("Memory (MiB)", "الذاكرة (م.ب)")].iter().enumerate() {
        let cell = gtk::CellRendererText::new();
        let col = gtk::TreeViewColumn::new();
        col.set_title(title);
        gtk::prelude::TreeViewColumnExt::pack_start(&col, &cell, true);
        gtk::prelude::TreeViewColumnExt::add_attribute(&col, &cell, "text", i as i32);
        if i == 2 {
            gtk::prelude::TreeViewColumnExt::set_cell_data_func(&col, &cell, Some(Box::new(|_, c, m, it| {
                let v: f64 = m.value(it, 2).get().unwrap_or(0.0);
                c.set_property("text", format!("{v:.1}"));
            })));
        }
        col.set_sort_column_id(i as i32);
        col.set_resizable(true);
        view.append_column(&col);
    }
    store.set_sort_column_id(gtk::SortColumn::Index(2), gtk::SortType::Descending);

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let end = button(&bar, "process-stop", tr("End process", "إنهاء العملية"));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 4);
    root.pack_start(&cpu_bar, false, false, 4);
    root.pack_start(&mem_bar, false, false, 0);
    root.pack_start(&gtk::ScrolledWindow::builder().child(&view).build(), true, true, 0);
    root.pack_start(&bar, false, false, 2);
    window.add(&root);

    let (w, v) = (window.clone(), view.clone());
    end.connect_clicked(move |_| {
        let Some((model, it)) = v.selection().selected() else { return };
        let pid: u32 = model.value(&it, 0).get().unwrap_or(0);
        let name: String = model.value(&it, 1).get().unwrap_or_default();
        // Never signal pid 0 or init.
        if pid <= 1 {
            return;
        }
        if confirm(&w, &format!("{} {name} ({pid})?", tr("End", "إنهاء"))) {
            let ok = std::process::Command::new("kill").arg(pid.to_string())
                .status().map(|s| s.success()).unwrap_or(false);
            if !ok {
                error(&w, tr("Could not end the process", "تعذر إنهاء العملية"));
            }
        }
    });

    let last = Cell::new(cpu());
    let refresh = move || {
        let now = cpu();
        let (b0, t0) = last.replace(now);
        let load = now.0.saturating_sub(b0) as f64 / now.1.saturating_sub(t0).max(1) as f64;
        cpu_bar.set_fraction(load.clamp(0.0, 1.0));
        cpu_bar.set_text(Some(&format!("{} {:.0}%", tr("CPU", "المعالج"), load * 100.0)));
        let m = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let total = field(&m, "MemTotal:").max(1);
        let used = total.saturating_sub(field(&m, "MemAvailable:"));
        mem_bar.set_fraction(used as f64 / total as f64);
        mem_bar.set_text(Some(&format!("{} {} / {} MiB", tr("Memory", "الذاكرة"), used / 1024, total / 1024)));
        // Update rows in place so selection and scroll position survive.
        let mut new: std::collections::HashMap<u32, (String, f64)> =
            processes().into_iter().map(|(p, n, m)| (p, (n, m))).collect();
        if let Some(it) = store.iter_first() {
            loop {
                let pid: u32 = store.value(&it, 0).get().unwrap_or(0);
                let more = match new.remove(&pid) {
                    Some((n, m)) => {
                        store.set(&it, &[(1, &n), (2, &m)]);
                        store.iter_next(&it)
                    }
                    None => store.remove(&it),
                };
                if !more { break; }
            }
        }
        for (pid, (n, m)) in new {
            store.insert_with_values(None, &[(0, &pid), (1, &n), (2, &m)]);
        }
    };
    refresh();
    glib::timeout_add_seconds_local(2, move || {
        refresh();
        glib::ControlFlow::Continue
    });
    window.connect_destroy(|_| gtk::main_quit());
    window.show_all();
    gtk::main();
}
