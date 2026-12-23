use super::*;
impl Planner {
    pub(super) fn filters(self: &Rc<Self>) {
        let bar = row();
        let query = gtk::SearchEntry::new();
        query.set_width_chars(10);
        query.set_placeholder_text(Some(crate::i18n::tr("Cari tugas")));
        bar.pack_start(&query, true, true, 0);
        let weak = Rc::downgrade(self);
        query.connect_search_changed(move |q| {
            if let Some(p) = weak.upgrade() {
                p.query.replace(q.text().to_lowercase());
                p.render();
            }
        });
        let filter = gtk::ComboBoxText::new();
        for name in [
            crate::i18n::tr("Semua"),
            crate::i18n::tr("Aktif"),
            crate::i18n::tr("Selesai"),
            crate::i18n::tr("Penting"),
        ] {
            filter.append_text(name);
        }
        filter.set_active(Some(0));
        let weak = Rc::downgrade(self);
        filter.connect_changed(move |b| {
            if let Some(p) = weak.upgrade() {
                p.filter.set(b.active().unwrap_or(0));
                p.render();
            }
        });
        bar.add(&filter);
        let weak = Rc::downgrade(self);
        let undo = button(
            "edit-undo-symbolic",
            crate::i18n::tr("Urungkan penghapusan"),
            move || {
                if let Some(p) = weak.upgrade() {
                    if let Some((index, task)) = p.deleted.take() {
                        p.data.borrow_mut().restore_task(index, task);
                        p.changed();
                    }
                }
            },
        );
        undo.set_widget_name("undo-delete");
        bar.add(&undo);
        self.tasks.add(&bar);
    }
    pub(super) fn edit(self: &Rc<Self>, index: usize, task: &Task) -> gtk::Widget {
        let menu = gtk::MenuButton::new();
        menu.set_tooltip_text(Some(crate::i18n::tr("Edit atau tunda")));
        menu.add(&gtk::Image::from_icon_name(
            Some("document-edit-symbolic"),
            gtk::IconSize::Menu,
        ));
        let pop = gtk::Popover::new(Some(&menu));
        let form = column();
        form.set_border_width(10);
        let title = gtk::Entry::new();
        title.set_text(&task.title);
        form.add(&title);
        let time = gtk::Entry::new();
        time.set_placeholder_text(Some("YYYY-MM-DD HH:MM"));
        let original = task
            .due
            .and_then(|n| glib::DateTime::from_unix_local(n).ok())
            .and_then(|d| d.format("%F %R").ok())
            .unwrap_or_default();
        time.set_text(&original);
        form.add(&time);
        let options = row();
        let priority = gtk::CheckButton::with_label(crate::i18n::tr("Penting"));
        priority.set_active(task.important);
        options.add(&priority);
        let interval = gtk::SpinButton::with_range(0., 525600., 1.);
        interval.set_value(task.repeat as f64 / 60.);
        options.add(&gtk::Label::new(Some(crate::i18n::tr("Ulang (menit)"))));
        options.add(&interval);
        form.add(&options);
        let snooze = row();
        snooze.add(&gtk::Label::new(Some(crate::i18n::tr("Tunda"))));
        for minutes in [5, 10, 15, 30] {
            let weak = Rc::downgrade(self);
            let b = gtk::Button::with_label(&format!("{minutes} m"));
            b.connect_clicked(move |_| {
                if let Some(p) = weak.upgrade() {
                    {
                        let mut data = p.data.borrow_mut();
                        let Some(t) = data.tasks.get_mut(index) else {
                            return;
                        };
                        t.due = Some(now() + minutes * 60);
                        t.done = false;
                    }
                    p.changed();
                }
            });
            snooze.add(&b);
        }
        form.add(&snooze);
        let apply = gtk::Button::with_label(crate::i18n::tr("Simpan"));
        let weak = Rc::downgrade(self);
        apply.connect_clicked(move |b| {
            let Some(p) = weak.upgrade() else { return };
            let name = title.text().trim().to_owned();
            let Ok(date) = glib::DateTime::now_local() else {
                return;
            };
            let mut data = p.data.borrow_mut();
            let Some(t) = data.tasks.get_mut(index) else {
                return;
            };
            let due = if time.text() == original {
                t.due
            } else {
                let Ok(d) = deadline(&time.text(), &date) else {
                    b.set_label("Periksa waktu");
                    return;
                };
                d
            };
            let repeat = interval.value_as_int() as i64 * 60;
            if name.is_empty() || repeat > 0 && due.is_none() {
                b.set_label("Periksa nama dan jadwal");
                return;
            }
            t.title = name;
            t.due = due;
            t.repeat = repeat;
            t.important = priority.is_active();
            drop(data);
            p.changed();
        });
        form.add(&apply);
        pop.add(&form);
        form.show_all();
        menu.set_popover(Some(&pop));
        menu.upcast()
    }
}
