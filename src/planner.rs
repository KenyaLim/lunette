use crate::{
    focus::Focus,
    reminders::{deadline, Data, Task},
    widgets::button,
};
use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
};

fn now() -> i64 {
    glib::real_time() / 1_000_000
}

struct Alerts {
    banner: gtk::Revealer,
    label: gtk::Label,
    expiry: Cell<Option<glib::SourceId>>,
    desktop: Cell<bool>,
}
impl Alerts {
    fn new() -> Rc<Self> {
        let banner = gtk::Revealer::new();
        banner.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        let label = gtk::Label::new(None);
        label.set_max_width_chars(28);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_widget_name("alert");
        banner.add(&label);
        Rc::new(Self {
            banner,
            label,
            expiry: Cell::new(None),
            desktop: Cell::new(true),
        })
    }
    fn show(self: &Rc<Self>, message: &str) {
        self.label.set_text(&format!("●  {message}"));
        self.banner.set_reveal_child(true);
        if let Some(id) = self.expiry.take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        self.expiry.set(Some(glib::timeout_add_local_once(
            Duration::from_secs(10),
            move || {
                if let Some(a) = weak.upgrade() {
                    a.expiry.take();
                    a.banner.set_reveal_child(false);
                }
            },
        )));
        if self.desktop.get() {
            let text = message.to_owned();
            glib::MainContext::default().spawn_local(async move {
                let _ = gtk::gio::spawn_blocking(move || {
                    std::process::Command::new("timeout")
                        .args(["5", "notify-send", "-a", "Lunette", "--", "Lunette", &text])
                        .status()
                })
                .await;
            });
        }
    }
}

// Serial writes prevent an older autosave replacing a newer one.
struct Writer {
    send: Option<mpsc::Sender<Data>>,
    worker: Option<thread::JoinHandle<()>>,
    failed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl Writer {
    fn new(dir: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel::<Data>();
        let failed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = failed.clone();
        let worker = thread::spawn(move || {
            while let Ok(mut data) = rx.recv() {
                while let Ok(new) = rx.try_recv() {
                    data = new;
                }
                flag.store(
                    data.save(&dir).is_err(),
                    std::sync::atomic::Ordering::Release,
                );
            }
        });
        Self {
            send: Some(tx),
            worker: Some(worker),
            failed,
        }
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.send.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub struct Planner {
    data: RefCell<Data>,
    writer: Option<Writer>,
    alerts: Rc<Alerts>,
    tasks: gtk::Box,
    list: gtk::Box,
    notes: gtk::Box,
    focus: Rc<Focus>,
    alarm: Cell<Option<glib::SourceId>>,
    delay: Cell<Option<glib::SourceId>>,
}
fn column() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 8)
}
fn row() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, 5)
}
fn scroll(child: &impl IsA<gtk::Widget>, height: i32) -> gtk::ScrolledWindow {
    let sc = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sc.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    sc.set_min_content_height(height);
    sc.add(child);
    sc
}
fn detach(w: &impl IsA<gtk::Widget>) {
    if let Some(parent) = w.parent().and_then(|p| p.downcast::<gtk::Container>().ok()) {
        parent.remove(w);
    }
}
impl Planner {
    pub fn new(dir: PathBuf) -> Rc<Self> {
        let alerts = Alerts::new();
        let alert = alerts.clone();
        let focus = Focus::new(move |s| alert.show(s));
        let result = Data::load(&dir);
        let p = Rc::new(Self {
            data: RefCell::new(result.as_ref().cloned().unwrap_or_default()),
            writer: result.is_ok().then(|| Writer::new(dir)),
            alerts,
            tasks: column(),
            notes: column(),
            focus,
            list: column(),
            alarm: Cell::new(None),
            delay: Cell::new(None),
        });
        if p.writer.is_some() {
            p.make_tasks();
            p.make_notes();
            p.render();
        } else {
            for tab in [&p.tasks, &p.notes] {
                tab.add(&gtk::Label::new(Some(
                    "Periksa planner.json sebelum mengedit.",
                )));
            }
        }
        p
    }
    pub fn detach(&self) {
        detach(&self.tasks);
        detach(&self.notes);
        detach(&self.focus.page);
        detach(&self.alerts.banner);
        detach(&self.focus.badge);
    }
    pub fn mount(
        self: &Rc<Self>,
        header: &gtk::Box,
        body: &gtk::Box,
        home: &gtk::Box,
        c: &crate::config::Config,
    ) {
        self.alerts.desktop.set(c.0["desktop_alerts"] == true);
        self.alerts.banner.set_transition_duration(c.duration(225));

        header.add(&self.alerts.banner);
        header.add(&self.focus.badge);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
        stack.set_transition_duration(c.duration(225));
        stack.set_vhomogeneous(false);
        stack.set_interpolate_size(true);
        // Reused tool pages may already be visible when rebuilding the stack.
        home.show();
        stack.add_titled(home, "home", "Utama");
        let mut tabs = vec![("home", "Utama")];
        let world = world();
        for (key, name, page) in [
            ("tasks", "Tugas", &self.tasks),
            ("focus", "Fokus", &self.focus.page),
            ("notes", "Catatan", &self.notes),
            ("world", "Waktu", &world),
        ] {
            if c.0[key] != true {
                continue;
            }
            page.set_widget_name("tool");
            page.set_margin_start(10);
            page.set_margin_end(10);
            stack.add_titled(page, key, name);
            tabs.push((key, name));
        }
        stack.set_widget_name("pages");
        if tabs.len() > 1 {
            let switch = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            switch.set_widget_name("tabs");
            switch.set_halign(gtk::Align::Center);
            switch.set_homogeneous(true);
            let mut first = None;
            for (key, name) in tabs {
                let b = if let Some(group) = &first {
                    gtk::RadioButton::from_widget(group)
                } else {
                    let b = gtk::RadioButton::new();
                    first = Some(b.clone());
                    b
                };
                b.set_mode(false);
                b.set_widget_name(&format!("nav-{key}"));
                let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
                content.add(&crate::icons::illustration(key, 28));
                content.add(&gtk::Label::new(Some(name)));
                b.add(&content);
                if let Some(a) = b.accessible() {
                    a.set_name(name);
                }
                let weak = stack.downgrade();
                b.connect_toggled(move |b| {
                    if b.is_active() {
                        if let Some(stack) = weak.upgrade() {
                            stack.set_visible_child_name(key);
                        }
                    }
                });
                switch.add(&b);
            }
            body.add(&switch);
        }
        body.add(&stack);
        self.schedule();
    }
    fn save(self: &Rc<Self>) {
        if let Some(writer) = &self.writer {
            let _ = writer
                .send
                .as_ref()
                .unwrap()
                .send(self.data.borrow().clone());
            let weak = Rc::downgrade(self);
            glib::timeout_add_local_once(Duration::from_secs(1), move || {
                if let Some(p) = weak.upgrade() {
                    if p.writer
                        .as_ref()
                        .unwrap()
                        .failed
                        .load(std::sync::atomic::Ordering::Acquire)
                    {
                        p.alerts.show("Gagal menyimpan planner.json");
                    }
                }
            });
        }
    }
    fn schedule(self: &Rc<Self>) {
        if let Some(id) = self.alarm.take() {
            id.remove();
        }
        let at = self
            .data
            .borrow()
            .tasks
            .iter()
            .filter(|t| !t.done)
            .filter_map(|t| t.due)
            .min();
        let Some(at) = at else { return };
        let weak = Rc::downgrade(self);
        self.alarm.set(Some(glib::timeout_add_local_once(
            Duration::from_secs((at - now()).clamp(0, 30) as u64),
            move || {
                let Some(p) = weak.upgrade() else { return };
                p.alarm.take();
                let now = now();
                let mut due = vec![];
                for t in &mut p.data.borrow_mut().tasks {
                    if t.fire(now) {
                        due.push(t.title.clone());
                    }
                }
                if !due.is_empty() {
                    p.alerts.show(&due.join(" · "));
                    p.save();
                    p.render();
                }
                p.schedule();
            },
        )));
    }
    fn make_tasks(self: &Rc<Self>) {
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Tulis tugas atau pengingat…"));
        entry.set_max_length(160);
        entry.set_widget_name("task-title");
        self.tasks.add(&entry);
        let line = row();
        let time = gtk::Entry::new();
        time.set_width_chars(10);
        time.set_placeholder_text(Some("14:30 / +10"));
        time.set_widget_name("task-time");
        time.set_tooltip_text(Some(
            "Kosongkan untuk tugas biasa. +10 berarti 10 menit lagi.",
        ));
        line.pack_start(&time, true, true, 0);
        let repeat = gtk::ComboBoxText::new();
        for (id, label) in [
            ("0", "Sekali"),
            ("1200", "20 menit"),
            ("1800", "30 menit"),
            ("3600", "1 jam"),
            ("7200", "2 jam"),
            ("86400", "24 jam"),
        ] {
            repeat.append(Some(id), label);
        }
        repeat.set_active(Some(0));
        line.add(&repeat);
        let add = gtk::Button::with_label("Tambah");
        add.set_widget_name("primary");
        line.add(&add);
        self.tasks.add(&line);
        let presets = row();
        presets.set_widget_name("presets");
        presets.set_halign(gtk::Align::Center);
        for (text, mins, interval) in [
            ("Minum", 60, "3600"),
            ("Jeda mata", 20, "1200"),
            ("Peregangan", 30, "1800"),
        ] {
            let b = gtk::Button::with_label(text);
            let e = entry.clone();
            let t = time.clone();
            let r = repeat.clone();
            b.connect_clicked(move |_| {
                e.set_text(text);
                t.set_text(&format!("+{mins}"));
                r.set_active_id(Some(interval));
            });
            presets.add(&b);
        }
        self.tasks.add(&presets);
        let error = gtk::Label::new(None);
        error.set_widget_name("task-error");
        error.set_no_show_all(true);
        self.tasks.add(&error);
        self.tasks.add(&scroll(&self.list, 110));
        for field in [&entry, &time] {
            let weak = add.downgrade();
            field.connect_activate(move |_| {
                if let Some(b) = weak.upgrade() {
                    b.emit_clicked();
                }
            });
        }
        let weak = Rc::downgrade(self);
        add.connect_clicked(move |_| {
            let Some(p) = weak.upgrade() else { return };
            let title = entry.text().trim().to_string();
            let interval = repeat
                .active_id()
                .and_then(|x| x.parse::<i64>().ok())
                .unwrap_or(0);
            let Ok(date) = glib::DateTime::now_local() else {
                return;
            };
            let due = deadline(&time.text(), &date);
            let warning = if title.is_empty() {
                Some("Tulis nama tugas dulu.")
            } else if interval > 0 && due == Ok(None) {
                Some("Isi waktu pengingat pertama.")
            } else {
                due.as_ref().err().copied()
            };
            if let Some(msg) = warning {
                error.set_text(msg);
                error.show();
                return;
            }
            error.hide();
            p.data.borrow_mut().tasks.insert(
                0,
                Task {
                    title,
                    due: due.unwrap(),
                    repeat: interval,
                    done: false,
                },
            );
            entry.set_text("");
            time.set_text("");
            repeat.set_active(Some(0));
            p.changed();
        });
    }
    fn changed(self: &Rc<Self>) {
        self.save();
        self.render();
        self.schedule();
    }
    fn render(self: &Rc<Self>) {
        for child in self.list.children() {
            self.list.remove(&child);
        }
        let data = self.data.borrow();
        if data.tasks.is_empty() {
            self.list.add(&gtk::Label::new(Some("Belum ada tugas")));
        }
        for (index, t) in data.tasks.iter().enumerate() {
            let line = row();
            line.set_widget_name("task-row");
            let done = gtk::CheckButton::new();
            done.set_active(t.done);
            done.set_tooltip_text(Some("Selesai"));
            line.add(&done);
            let weak = Rc::downgrade(self);
            done.connect_toggled(move |b| {
                if let Some(p) = weak.upgrade() {
                    p.data.borrow_mut().tasks[index].done = b.is_active();
                    p.changed();
                }
            });
            let name = gtk::Label::new(Some(&t.title));
            name.set_xalign(0.);
            name.set_tooltip_text(Some(&t.title));
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            name.set_sensitive(!t.done);
            line.pack_start(&name, true, true, 0);
            if let Some(d) = t.due.and_then(|v| glib::DateTime::from_unix_local(v).ok()) {
                let when = d.format("%d/%m %H:%M").unwrap();
                let suffix = if t.repeat > 0 { " ↻" } else { "" };
                let tag = gtk::Label::new(Some(&format!("{when}{suffix}")));
                tag.set_widget_name("when");
                line.add(&tag);
            }
            let weak = Rc::downgrade(self);
            let remove = button("edit-delete-symbolic", "Hapus", move || {
                if let Some(p) = weak.upgrade() {
                    p.data.borrow_mut().tasks.remove(index);
                    p.changed();
                }
            });
            remove.set_widget_name("delete-task");
            line.add(&remove);
            self.list.add(&line);
        }
        self.list.show_all();
    }
    fn make_notes(self: &Rc<Self>) {
        let view = gtk::TextView::new();
        view.set_widget_name("note-editor");
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_top_margin(8);
        view.set_bottom_margin(8);
        view.set_left_margin(8);
        view.set_right_margin(8);
        let buffer = view.buffer().unwrap();
        buffer.set_text(&self.data.borrow().note);
        self.notes.add(&scroll(&view, 165));
        let caption = gtk::Label::new(Some("Catatan lokal · Simpan otomatis"));
        caption.set_widget_name("caption");
        self.notes.add(&caption);
        let weak = Rc::downgrade(self);
        buffer.connect_changed(move |buf| {
            if let Some(p) = weak.upgrade() {
                p.data.borrow_mut().note = buf
                    .text(&buf.start_iter(), &buf.end_iter(), false)
                    .unwrap_or_default()
                    .to_string();
                if let Some(id) = p.delay.take() {
                    id.remove();
                }
                let weak = weak.clone();
                p.delay.set(Some(glib::timeout_add_local_once(
                    Duration::from_millis(450),
                    move || {
                        if let Some(p) = weak.upgrade() {
                            p.delay.take();
                            p.save();
                        }
                    },
                )));
            }
        });
    }
    #[cfg(test)]
    pub fn test_alarm(self: &Rc<Self>) {
        self.data.borrow_mut().tasks.push(Task {
            title: "Tes pengingat".into(),
            due: Some(now() + 1),
            ..Task::default()
        });
        self.schedule();
    }
    pub fn flush(&self) {
        if let Some(id) = self.delay.take() {
            id.remove();
            if let Some(w) = &self.writer {
                let _ = w.send.as_ref().unwrap().send(self.data.borrow().clone());
            }
        }
    }
}

fn world() -> gtk::Box {
    let page = column();
    let progress = gtk::ProgressBar::new();
    progress.set_show_text(true);
    page.add(&progress);
    let mut clocks = vec![];
    for (place, zone) in [
        ("Jakarta", "Asia/Jakarta"),
        ("Tokyo", "Asia/Tokyo"),
        ("London", "Europe/London"),
        ("New York", "America/New_York"),
    ] {
        let line = row();
        line.add(&gtk::Label::new(Some(place)));
        let time = gtk::Label::new(None);
        time.set_widget_name("world-time");
        line.pack_end(&time, false, false, 0);
        page.add(&line);
        clocks.push((glib::TimeZone::new(Some(zone)), time));
    }
    let update = move || {
        if let Ok(now) = glib::DateTime::now_local() {
            let part = (now.hour() * 60 + now.minute()) as f64 / 1440.;
            progress.set_fraction(part);
            progress.set_text(Some(&format!("Hari ini   {:.0}%", part * 100.)));
            for (zone, label) in &clocks {
                if let Ok(time) = now.to_timezone(zone) {
                    label.set_text(&time.format("%a  %H:%M").unwrap());
                }
            }
        }
    };
    let update = Rc::new(update);
    let timer = Rc::new(Cell::new(None::<glib::SourceId>));
    let active = timer.clone();
    page.connect_map(move |_| {
        update();
        let update = update.clone();
        active.set(Some(glib::timeout_add_seconds_local(15, move || {
            update();
            glib::ControlFlow::Continue
        })));
    });
    page.connect_unmap(move |_| {
        if let Some(id) = timer.take() {
            id.remove();
        }
    });
    page
}
