use gtk::{gio, glib, prelude::*};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    process::Command,
    rc::Rc,
};

fn read() -> Value {
    Command::new("timeout")
        .args([
            "-k",
            "1",
            "12",
            "/usr/bin/python3",
            "-I",
            "-c",
            include_str!("agenda.py"),
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or_default()
}
fn rows(data: &Value, day: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for item in data["events"].as_array().into_iter().flatten() {
        if item[0].as_str() == Some(day) {
            if let (Some(hour), Some(title)) = (item[1].as_str(), item[2].as_str()) {
                rows.push(format!("{hour}    {}", title.replace(['\r', '\n'], " ")));
            }
        }
    }
    if data["state"] == "error" || data.is_null() {
        rows.push(crate::i18n::tr("Kalender tidak tersedia · Coba lagi").into());
    }
    if data["state"] == "offline" {
        rows.push("Luring · Data tersimpan".into());
    }
    if rows.is_empty() {
        rows.push(
            match data["state"].as_str() {
                Some("unlinked") => crate::i18n::tr("Hubungkan Google lewat Akun Daring"),
                Some("ready") => crate::i18n::tr("Tidak ada acara"),
                _ => crate::i18n::tr("Membaca kalender…"),
            }
            .into(),
        );
    }
    rows
}
pub struct Agenda {
    pub card: gtk::Box,
    days: Vec<gtk::Button>,
    list: gtk::Box,
    selected: Cell<usize>,
    data: RefCell<Value>,
    busy: Cell<bool>,
    last: Cell<Option<i64>>,
    stamp: RefCell<String>,
    retry: Cell<bool>,
}
impl Agenda {
    pub fn new() -> Rc<Self> {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let accounts = gtk::Button::with_label("Google Calendar  ↗");
        accounts.set_tooltip_text(Some("Buka Akun Daring untuk menghubungkan Google"));
        accounts.connect_clicked(|b| {
            if gio::Subprocess::newv(
                &[std::ffi::OsStr::new("gnome-online-accounts-gtk")],
                gio::SubprocessFlags::NONE,
            )
            .is_err()
            {
                b.set_label("Buka Akun Daring di pengaturan");
            }
        });
        head.add(&crate::icons::illustration("calendar", 23));
        head.pack_start(&accounts, false, false, 0);
        card.add(&head);
        let strip = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        strip.set_homogeneous(true);
        let days = (0..7)
            .map(|_| {
                let b = gtk::Button::new();
                strip.add(&b);
                b
            })
            .collect();
        card.add(&strip);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_min_content_height(48);
        scroll.add(&list);
        card.add(&scroll);
        let a = Rc::new(Self {
            card,
            days,
            list,
            selected: Cell::new(0),
            data: RefCell::new(serde_json::json!({})),
            busy: Cell::new(false),
            last: Cell::new(None),
            stamp: RefCell::default(),
            retry: Cell::default(),
        });
        for (i, b) in a.days.iter().enumerate() {
            let w = Rc::downgrade(&a);
            b.connect_clicked(move |_| {
                if let Some(a) = w.upgrade() {
                    a.selected.set(i);
                    a.render();
                }
            });
        }
        let w = Rc::downgrade(&a);
        head.pack_end(
            &crate::widgets::button(
                "view-refresh-symbolic",
                crate::i18n::tr("Muat ulang"),
                move || {
                    if let Some(a) = w.upgrade() {
                        a.refresh()
                    }
                },
            ),
            false,
            false,
            0,
        );
        a.render();
        a
    }
    fn render(&self) {
        let Ok(now) = glib::DateTime::now_local() else {
            return;
        };
        for (i, b) in self.days.iter().enumerate() {
            let date = now.add_days(i as i32).unwrap();
            let day = ["Sn", "Sl", "Rb", "Km", "Jm", "Sb", "Mg"][(date.day_of_week() - 1) as usize];
            b.set_label(&format!("{day}\n{}", date.day_of_month()));
            b.set_widget_name(if i == self.selected.get() {
                "selected-day"
            } else {
                "day"
            });
            b.set_tooltip_text(date.format("%A, %d %B").ok().as_deref());
        }
        for item in self.list.children() {
            self.list.remove(&item);
        }
        let Ok(date) = now
            .add_days(self.selected.get() as i32)
            .and_then(|d| d.format("%F"))
        else {
            return;
        };
        for row in rows(&self.data.borrow(), &date) {
            let l = gtk::Label::new(Some(&row));
            l.set_xalign(0.);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_tooltip_text(Some(&row));
            self.list.add(&l);
        }
        self.list.show_all();
    }
    fn stamp() -> String {
        glib::DateTime::now_local()
            .and_then(|d| d.format("%F %z"))
            .map(|s| s.to_string())
            .unwrap_or_default()
    }
    pub fn check(self: &Rc<Self>, seconds: i64) {
        let age = glib::real_time() - self.last.get().unwrap_or(0);
        if !self.busy.get()
            && (*self.stamp.borrow() != Self::stamp() || age < 0 || age >= seconds * 1_000_000)
        {
            self.refresh();
        }
    }
    pub fn refresh(self: &Rc<Self>) {
        if self.busy.replace(true) {
            self.retry.set(true);
            return;
        }
        let stamp = Self::stamp();
        self.data.replace(serde_json::json!({}));
        self.render();
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let data = gio::spawn_blocking(read).await.unwrap_or_default();
            if let Some(a) = w.upgrade() {
                a.busy.set(false);
                if a.retry.take() || stamp != Self::stamp() {
                    a.refresh();
                    return;
                }
                a.last.set(Some(glib::real_time()));
                a.stamp.replace(stamp);
                a.data.replace(data);
                a.render();
            }
        });
    }
}
#[test]
fn midnight_rollover() {
    let data = serde_json::json!({"state":"ready","events":[["2026-01-02","12:00","Rapat"],["2026-01-01","Seharian","Libur"]]});
    assert_eq!(rows(&data, "2026-01-02"), ["12:00    Rapat"]);
    assert_eq!(
        rows(&data, "2026-01-03"),
        [crate::i18n::tr("Tidak ada acara")]
    );
    assert_ne!(rows(&Value::Null, "2026-01-02"), rows(&data, "2026-01-02"));
}
