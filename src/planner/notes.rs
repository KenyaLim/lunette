use super::*;
#[derive(Default)]
struct Editor {
    index: Cell<usize>,
    replaying: Cell<bool>,
    undo: RefCell<Vec<String>>,
    redo: RefCell<Vec<String>>,
}
impl Editor {
    fn current<'a>(&self, d: &'a mut Data) -> &'a mut String {
        match self.index.get() {
            0 => &mut d.note,
            i => &mut d.notes[i - 1],
        }
    }
    fn replace(&self, buf: &gtk::TextBuffer, text: &str) {
        self.replaying.set(true);
        buf.set_text(text);
        self.replaying.set(false);
    }
}
impl Planner {
    pub(super) fn make_notes(self: &Rc<Self>) {
        let view = gtk::TextView::new();
        view.set_widget_name("note-editor");
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_top_margin(8);
        view.set_bottom_margin(8);
        view.set_left_margin(8);
        view.set_right_margin(8);
        let buffer = view.buffer().unwrap();
        buffer.set_text(&self.data.borrow().note);
        let tools = row();
        let choose = gtk::ComboBoxText::new();
        choose.append_text("Catatan 1");
        for n in 0..self.data.borrow().notes.len() {
            choose.append_text(&format!("Catatan {}", n + 2));
        }
        choose.set_active(Some(0));
        tools.add(&choose);
        let state = Rc::new(Editor::default());
        let editor = state.clone();
        let weak = Rc::downgrade(self);
        let buf = buffer.clone();
        choose.connect_changed(move |combo| {
            let (Some(p), Some(index)) = (weak.upgrade(), combo.active()) else {
                return;
            };
            let data = p.data.borrow();
            let text = if index == 0 {
                &data.note
            } else {
                &data.notes[index as usize - 1]
            };
            editor.index.set(index as usize);
            editor.undo.borrow_mut().clear();
            editor.redo.borrow_mut().clear();
            editor.replace(&buf, text);
        });
        let weak = Rc::downgrade(self);
        tools.add(&button(
            "list-add-symbolic",
            crate::i18n::tr("Catatan baru"),
            move || {
                if let Some(p) = weak.upgrade() {
                    let n = {
                        let mut d = p.data.borrow_mut();
                        d.notes.push(String::new());
                        d.notes.len()
                    };
                    choose.append_text(&format!("Catatan {}", n + 1));
                    choose.set_active(Some(n as u32));
                    p.save();
                }
            },
        ));
        for (reverse, icon, hint) in [
            (false, "edit-undo-symbolic", crate::i18n::tr("Urungkan")),
            (true, "edit-redo-symbolic", crate::i18n::tr("Ulangi")),
        ] {
            let editor = state.clone();
            let weak = Rc::downgrade(self);
            let buf = buffer.clone();
            tools.add(&button(icon, hint, move || {
                let Some(p) = weak.upgrade() else { return };
                let (from, to) = if reverse {
                    (&editor.redo, &editor.undo)
                } else {
                    (&editor.undo, &editor.redo)
                };
                let Some(text) = from.borrow_mut().pop() else {
                    return;
                };
                let old = std::mem::replace(editor.current(&mut p.data.borrow_mut()), text.clone());
                to.borrow_mut().push(old);
                editor.replace(&buf, &text);
                p.save();
            }));
        }
        self.notes.add(&tools);
        let query = gtk::SearchEntry::new();
        query.set_placeholder_text(Some(crate::i18n::tr("Cari di catatan ini")));
        let target = view.downgrade();
        query.connect_search_changed(move |q| {
            let Some(view) = target.upgrade() else { return };
            let Some(buf) = view.buffer() else { return };
            let text = q.text();
            if !text.is_empty() {
                if let Some((mut start, end)) = buf.start_iter().forward_search(
                    &text,
                    gtk::TextSearchFlags::CASE_INSENSITIVE,
                    None,
                ) {
                    buf.select_range(&start, &end);
                    view.scroll_to_iter(&mut start, 0., false, 0., 0.);
                    return;
                }
            }
            buf.place_cursor(&buf.start_iter());
        });
        self.notes.add(&query);
        self.notes.add(&scroll(&view, 165));
        let line = row();
        self.status.set_widget_name("caption");
        line.add(&self.status);
        self.retry.set_no_show_all(true);
        let weak = Rc::downgrade(self);
        self.retry.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                p.save()
            }
        });
        line.add(&self.retry);
        self.notes.add(&line);
        let weak = Rc::downgrade(self);
        buffer.connect_changed(move |buf| {
            if state.replaying.get() {
                return;
            }
            if let Some(p) = weak.upgrade() {
                p.revision.set(p.revision.get() + 1);
                p.status.set_text(crate::i18n::tr("Menyimpan…"));
                let text = buf
                    .text(&buf.start_iter(), &buf.end_iter(), false)
                    .unwrap_or_default()
                    .to_string();
                let old = std::mem::replace(state.current(&mut p.data.borrow_mut()), text);
                state.redo.borrow_mut().clear();
                let mut undo = state.undo.borrow_mut();
                undo.push(old);
                while undo.len() > 40 || undo.iter().map(String::len).sum::<usize>() > 2_000_000 {
                    undo.remove(0);
                }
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
}
