//! Temporary, non-focusing compact notices and optional desktop listeners.
use crate::{config::Config, metrics};
use futures_util::StreamExt;
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    process::Command,
    rc::Rc,
    time::Duration,
};

pub const OPTIONS: [(&str, &str, bool); 10] = [
    ("fullscreen_guard", "Abaikan hover saat layar penuh", false),
    ("dnd", "Jangan ganggu", false),
    ("event_volume", "Volume", false),
    ("event_mute", "Senyap", false),
    ("event_headphones", "Headphone", false),
    ("event_power", "Daya", true),
    ("event_low", "Baterai lemah", true),
    ("event_track", "Lagu baru", true),
    ("event_focus", "Fokus selesai", true),
    ("event_task", "Pengingat", true),
];
fn priority(key: &str) -> u8 {
    match key {
        "error" => 5,
        "event_task" => 4,
        "event_focus" | "event_low" => 3,
        "event_power" | "event_headphones" => 2,
        _ => 1,
    }
}
pub struct Alerts {
    pub banner: gtk::Revealer,
    label: gtk::Label,
    expiry: Cell<Option<glib::SourceId>>,
    rank: Cell<u8>,
    config: RefCell<Config>,
    pulse: RefCell<Option<std::process::Child>>,
    pub pages: RefCell<glib::WeakRef<gtk::Stack>>,
    power: RefCell<Option<(gio::DBusConnection, gio::SignalSubscriptionId)>>,
    generation: Cell<u64>,
    pub compact: Cell<bool>,
    pub mascot: RefCell<std::rc::Weak<crate::mascot::Mascot>>,
}
impl Drop for Alerts {
    fn drop(&mut self) {
        self.stop();
    }
}
impl Alerts {
    pub fn new() -> Rc<Self> {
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
            expiry: Cell::default(),
            rank: Cell::default(),
            config: RefCell::new(Config::parse("{}")),
            pulse: RefCell::default(),
            pages: RefCell::default(),
            power: RefCell::default(),
            generation: Cell::default(),
            compact: Cell::new(true),
            mascot: RefCell::default(),
        })
    }
    pub fn stop(&self) {
        if let Some(id) = self.expiry.take() {
            id.remove();
        }
        if let Some(mut p) = self.pulse.take() {
            let _ = p.kill();
            std::thread::spawn(move || p.wait());
        }
        if let Some((bus, id)) = self.power.take() {
            bus.signal_unsubscribe(id);
        }
        self.generation.set(self.generation.get() + 1);
    }
    pub fn configure(self: &Rc<Self>, c: &Config) {
        self.stop();
        self.rank.set(0);
        self.banner.set_reveal_child(false);
        self.banner.set_transition_duration(c.duration(225));
        self.config.replace(c.clone());
        if c.0["dnd"] == true {
            return;
        }
        if ["event_volume", "event_mute", "event_headphones"]
            .iter()
            .any(|k| c.0[*k] == true)
        {
            self.listen_audio();
        }
        if c.0["event_power"] == true || c.0["event_low"] == true {
            self.listen_power();
        }
    }
    pub fn show(self: &Rc<Self>, key: &str, message: &str) {
        let rank = priority(key);
        let c = self.config.borrow();
        if key != "error" && (c.0["dnd"] == true || c.0[key] != true) {
            return;
        }
        if rank < 3 && !self.compact.get() {
            return;
        }
        if rank >= 3 && key != "error" && c.0["desktop_alerts"] == true {
            let text = message.to_owned();
            glib::MainContext::default().spawn_local(async move {
                let _ = gio::spawn_blocking(move || {
                    Command::new("timeout")
                        .args(["5", "notify-send", "-a", "Lunette", "--", "Lunette", &text])
                        .status()
                })
                .await;
            });
        }
        if self.rank.get() > rank {
            return;
        }
        self.rank.set(rank);
        self.label.set_text(&format!("●  {message}"));
        if let Some(page) = self.pages.borrow().upgrade() {
            page.hide();
        }
        self.banner.set_reveal_child(true);
        if let Some(id) = self.expiry.take() {
            id.remove();
        }
        let w = Rc::downgrade(self);
        self.expiry.set(Some(glib::timeout_add_local_once(
            Duration::from_secs(c.n("event_seconds") as u64),
            move || {
                if let Some(a) = w.upgrade() {
                    a.expiry.take();
                    a.rank.set(0);
                    a.banner.set_reveal_child(false);
                    if let Some(page) = a.pages.borrow().upgrade() {
                        page.show();
                    }
                }
            },
        )));
    }
    fn listen_power(self: &Rc<Self>) {
        let gen = self.generation.get();
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let Ok(bus) = gio::bus_get_future(gio::BusType::System).await else {
                return;
            };
            bus.set_exit_on_close(false);
            let Ok(first) = gio::spawn_blocking(metrics::power).await else {
                return;
            };
            let Some(a) = w.upgrade().filter(|a| a.generation.get() == gen) else {
                return;
            };
            let previous = Rc::new(Cell::new(first));
            let seq = Rc::new(Cell::new(0u64));
            let id = bus.signal_subscribe(
                Some("org.freedesktop.UPower"),
                Some("org.freedesktop.DBus.Properties"),
                Some("PropertiesChanged"),
                Some("/org/freedesktop/UPower/devices/DisplayDevice"),
                None,
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, _| {
                    let (w, previous, seq) = (w.clone(), previous.clone(), seq.clone());
                    let current = seq.get() + 1;
                    seq.set(current);
                    glib::MainContext::default().spawn_local(async move {
                        let Ok((Some(level), charging)) = gio::spawn_blocking(metrics::power).await
                        else {
                            return;
                        };
                        let Some(a) = w
                            .upgrade()
                            .filter(|a| a.generation.get() == gen && current == seq.get())
                        else {
                            return;
                        };
                        let (old, was) = previous.replace((Some(level), charging));
                        if was != charging {
                            a.show(
                                "event_power",
                                if charging {
                                    crate::i18n::tr("Mengisi daya")
                                } else {
                                    crate::i18n::tr("Pengisian berhenti")
                                },
                            );
                        }
                        if !charging && level <= 20 && old.is_some_and(|n| n > 20) {
                            a.show("event_low", &format!("Baterai {level}%"));
                        }
                    });
                },
            );
            a.power.replace(Some((bus, id)));
        });
    }
    fn listen_audio(self: &Rc<Self>) {
        let gen = self.generation.get();
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            use std::io::BufRead;
            use std::process::Stdio;
            let Ok(Ok(mut child)) = gio::spawn_blocking(|| {
                Command::new("pactl")
                    .arg("subscribe")
                    .env("LC_ALL", "C")
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
            })
            .await
            else {
                return;
            };
            let Some(pipe) = child.stdout.take() else {
                let _ = child.kill();
                return;
            };
            if let Some(a) = w.upgrade().filter(|a| a.generation.get() == gen) {
                a.pulse.replace(Some(child));
            } else {
                let _ = child.kill();
                std::thread::spawn(move || child.wait());
                return;
            }
            let (mut tx, mut rx) = futures_channel::mpsc::channel(1);
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                    if (line.contains("on sink #") || line.contains("on server #"))
                        && tx.try_send(()).is_err_and(|e| e.is_disconnected())
                    {
                        break;
                    }
                }
            });
            let mut last = gio::spawn_blocking(output).await.ok().flatten();
            while rx.next().await.is_some() {
                glib::timeout_future(Duration::from_millis(120)).await;
                while rx.try_recv().is_ok() {}
                if !w.upgrade().is_some_and(|a| a.generation.get() == gen) {
                    break;
                }
                let Some(new) = gio::spawn_blocking(output).await.ok().flatten() else {
                    continue;
                };
                let Some(a) = w.upgrade().filter(|a| a.generation.get() == gen) else {
                    break;
                };
                if let Some(old) = last.replace(new) {
                    if new.2 != old.2 {
                        a.show(
                            "event_headphones",
                            if new.2 {
                                crate::i18n::tr("Headphone tersambung")
                            } else {
                                crate::i18n::tr("Headphone dilepas")
                            },
                        );
                    }
                    if new.1 != old.1 {
                        a.show(
                            "event_mute",
                            if new.1 {
                                crate::i18n::tr("Suara dimatikan")
                            } else {
                                crate::i18n::tr("Suara aktif")
                            },
                        );
                    } else if new.0 != old.0 {
                        a.show("event_volume", &format!("Volume {}%", new.0));
                    }
                }
            }
            if let Some(a) = w.upgrade().filter(|a| a.generation.get() == gen) {
                if let Some(mut child) = a.pulse.take() {
                    std::thread::spawn(move || child.wait());
                }
            }
        });
    }
}
fn output() -> Option<(u32, bool, bool)> {
    let run = |args: &[&str]| {
        Command::new("timeout")
            .args(["2", "pactl"])
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| o.stdout)
    };
    let name = String::from_utf8(run(&["get-default-sink"])?).ok()?;
    let data: serde_json::Value =
        serde_json::from_slice(&run(&["-f", "json", "list", "sinks"])?).ok()?;
    let sink = data.as_array()?.iter().find(|s| s["name"] == name.trim())?;
    let percent = sink["volume"].as_object()?.values().next()?["value_percent"]
        .as_str()?
        .trim_end_matches('%')
        .parse()
        .ok()?;
    Some((
        percent,
        sink["mute"].as_bool()?,
        sink["active_port"]
            .as_str()
            .unwrap_or_default()
            .contains("headphone"),
    ))
}
#[test]
fn priority_order() {
    assert!(priority("event_task") > priority("event_volume"));
    assert!(priority("event_low") > priority("event_track"));
}
