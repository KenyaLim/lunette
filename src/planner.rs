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
    time::Duration,
};

fn now() -> i64 {
    glib::real_time() / 1_000_000
}

mod notes;
mod tasks;
use crate::events::Alerts;
pub struct Planner {
    data: RefCell<Data>,
    writer: Option<crate::storage::Queue<Data>>,
    revision: Cell<u64>,
    status: gtk::Label,
    retry: gtk::Button,
    pub alerts: Rc<Alerts>,
    query: RefCell<String>,
    filter: Cell<u32>,
    deleted: RefCell<Option<(usize, Task)>>,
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
        let focus = Focus::new(move |s| {
            if s.starts_with("Pomodoro") {
                if let Some(m) = alert.mascot.borrow().upgrade() {
                    m.celebrate("happy_focus");
                }
            }
            alert.show("event_focus", s)
        });
        let result = Data::load(&dir);
        let p = Rc::new(Self {
            data: RefCell::new(result.as_ref().cloned().unwrap_or_default()),
            writer: result
                .is_ok()
                .then(|| crate::storage::Queue::new(move |data: &Data| data.save(&dir))),
            revision: Cell::new(0),
            status: gtk::Label::new(Some(crate::i18n::tr("Catatan lokal"))),
            retry: gtk::Button::with_label(crate::i18n::tr("Coba lagi")),
            alerts,
            query: Default::default(),
            filter: Default::default(),
            deleted: Default::default(),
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
                    "Data rusak atau tak terbaca. Tutup Lunette.\nPulihkan cadangan dengan --restore-planner.",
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
        self.alerts.configure(c);
        self.focus.configure(self, c);
        header.add(&self.alerts.banner);
        header.add(&self.focus.badge);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
        stack.set_transition_duration(c.duration(225));
        stack.set_vhomogeneous(false);
        stack.set_interpolate_size(true);
        // Reused tool pages may already be visible when rebuilding the stack.
        home.show();
        stack.add_titled(home, "home", crate::i18n::tr("Utama"));
        let mut tabs = vec![("home", crate::i18n::tr("Utama"))];
        let world = world();
        for (key, name, page) in [
            ("tasks", crate::i18n::tr("Tugas"), &self.tasks),
            ("focus", crate::i18n::tr("Fokus"), &self.focus.page),
            ("notes", crate::i18n::tr("Catatan"), &self.notes),
            ("world", crate::i18n::tr("Waktu"), &world),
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
    pub fn error(&self, message: &str) {
        self.alerts.show("error", message);
    }
    fn save(self: &Rc<Self>) {
        let Some(writer) = &self.writer else { return };
        if let Some(id) = self.delay.take() {
            id.remove();
        }
        let revision = self.revision.get() + 1;
        self.revision.set(revision);
        self.status.set_text(crate::i18n::tr("Menyimpan…"));
        self.retry.hide();
        let receipt = writer.submit(self.data.borrow().clone());
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let ok = matches!(receipt.await, Ok(Ok(())));
            if let Some(p) = weak.upgrade().filter(|p| p.revision.get() == revision) {
                p.retry.set_visible(!ok);
                p.status.set_text(if ok {
                    crate::i18n::tr("Tersimpan")
                } else {
                    crate::i18n::tr("Gagal menyimpan")
                });
                if !ok {
                    p.error("Gagal menyimpan planner.json");
                }
            }
        });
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
                    p.alerts.show("event_task", &due.join(" · "));
                    p.save();
                    p.render();
                }
                p.schedule();
            },
        )));
    }
    fn make_tasks(self: &Rc<Self>) {
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some(crate::i18n::tr("Tulis tugas atau pengingat…")));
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
        let add = gtk::Button::with_label(crate::i18n::tr("Tambah"));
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
        self.filters();
        self.tasks.add(&scroll(&self.list, 122));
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
                    important: false,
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

        for (index, t) in data.tasks.iter().enumerate() {
            if !t
                .title
                .to_lowercase()
                .contains(self.query.borrow().as_str())
                || match self.filter.get() {
                    1 => t.done,
                    2 => !t.done,
                    3 => !t.important,
                    _ => false,
                }
            {
                continue;
            }
            let line = row();
            line.set_widget_name("task-row");
            let done = gtk::CheckButton::new();
            done.set_active(t.done);
            done.set_tooltip_text(Some(crate::i18n::tr("Selesai")));
            line.add(&done);
            let weak = Rc::downgrade(self);
            done.connect_toggled(move |b| {
                if let Some(p) = weak.upgrade() {
                    p.data.borrow_mut().tasks[index].done = b.is_active();
                    if b.is_active() {
                        if let Some(m) = p.alerts.mascot.borrow().upgrade() {
                            m.celebrate("happy_task");
                        }
                    }
                    p.changed();
                }
            });
            let name = gtk::Label::new(Some(&format!(
                "{}{}",
                if t.important { "★ " } else { "" },
                t.title
            )));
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
            line.add(&self.edit(index, t));
            let remove = button(
                "edit-delete-symbolic",
                crate::i18n::tr("Hapus"),
                move || {
                    if let Some(p) = weak.upgrade() {
                        let removed = p.data.borrow_mut().tasks.remove(index);
                        p.deleted.replace(Some((index, removed)));
                        p.changed();
                    }
                },
            );
            remove.set_widget_name("delete-task");
            line.add(&remove);
            self.list.add(&line);
        }
        if self.list.children().is_empty() {
            self.list
                .add(&gtk::Label::new(Some(crate::i18n::tr("Tidak ada tugas"))));
        }
        self.list.show_all();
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
    pub fn session(&self) -> Option<(u32, i32, i64)> {
        self.data.borrow().session
    }
    pub fn history(&self) -> Vec<(i64, u32)> {
        self.data.borrow().history.clone()
    }
    pub fn completed(self: &Rc<Self>, min: u32) {
        self.data.borrow_mut().history.push((now(), min));
        self.data.borrow_mut().session = None;
        self.save();
    }
    pub fn checkpoint(self: &Rc<Self>, session: Option<(u32, i32, i64)>) {
        if self.session() != session {
            self.data.borrow_mut().session = session;
            self.save();
        }
    }
    pub fn retry_failed(&self) -> bool {
        self.writer.as_ref().is_none_or(|w| w.retry_failed())
    }
    pub fn flush(&self) -> bool {
        if let Some(id) = self.alarm.take() {
            id.remove();
        }
        self.focus.stop();
        let session = self.focus.snapshot();
        let pending = self.delay.take();
        let dirty = pending.is_some() || self.session() != session;
        if let Some(id) = pending {
            id.remove();
        }
        let Some(w) = &self.writer else { return true };
        if dirty {
            self.data.borrow_mut().session = session;
            drop(w.submit(self.data.borrow().clone()));
        }
        w.drain()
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
