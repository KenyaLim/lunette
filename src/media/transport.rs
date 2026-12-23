use super::*;
use std::time::{Duration, Instant};

struct Position {
    at: Instant,
    start: i64,
    length: i64,
    rate: f64,
    id: Option<glib::variant::ObjectPath>,
}
impl Position {
    fn read(t: &Track) -> Option<Self> {
        let length = t
            .meta
            .get("mpris:length")?
            .get::<i64>()
            .filter(|n| *n > 0)?;
        let start = t.props.get("Position")?.get::<i64>()?.clamp(0, length);
        let rate = t
            .props
            .get("Rate")
            .and_then(Variant::get::<f64>)
            .filter(|n| n.is_finite())
            .unwrap_or(1.);
        let id = t
            .meta
            .get("mpris:trackid")
            .and_then(Variant::get::<glib::variant::ObjectPath>)
            .filter(|v| v.as_str() != "/org/mpris/MediaPlayer2/TrackList/NoTrack");
        Some(Self {
            at: Instant::now(),
            start,
            length,
            rate: if t.playing { rate } else { 0. },
            id,
        })
    }
    fn value(&self) -> i64 {
        self.start
            .saturating_add((self.at.elapsed().as_secs_f64() * self.rate * 1e6) as i64)
            .clamp(0, self.length)
    }
}
pub(super) struct Transport {
    pub selector: gtk::ComboBoxText,
    pub preferred: RefCell<String>,
    pub updating: Cell<bool>,
    seek: gtk::Scale,
    times: gtk::Label,
    timeline: gtk::Box,
    position: RefCell<Option<Position>>,
    timer: Cell<Option<glib::SourceId>>,
    shuffle: gtk::ToggleButton,
    repeat: gtk::Button,
    mode: RefCell<String>,
    volume: gtk::Scale,
    pending: Cell<Option<glib::SourceId>>,
}
fn stop(slot: &Cell<Option<glib::SourceId>>) {
    if let Some(id) = slot.take() {
        id.remove();
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        stop(&self.timer);
        stop(&self.pending);
    }
}
fn scale(hint: &str) -> gtk::Scale {
    let s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., 1., 0.01);
    s.set_draw_value(false);
    s.set_tooltip_text(Some(hint));
    s
}
impl Transport {
    pub fn new(card: &gtk::Box, preferred: &str) -> Self {
        let timeline = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let seek = scale(crate::i18n::tr("Posisi lagu"));
        let times = gtk::Label::new(None);
        timeline.pack_start(&seek, true, true, 0);
        timeline.add(&times);
        timeline.set_no_show_all(true);
        seek.show();
        times.show();
        card.add(&timeline);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let selector = gtk::ComboBoxText::new();
        selector.set_tooltip_text(Some(crate::i18n::tr("Pemutar pilihan")));
        row.pack_start(&selector, true, true, 0);
        let shuffle = gtk::ToggleButton::new();
        shuffle.set_image(Some(&gtk::Image::from_icon_name(
            Some("media-playlist-shuffle-symbolic"),
            gtk::IconSize::Menu,
        )));
        shuffle.set_always_show_image(true);
        shuffle.set_tooltip_text(Some(crate::i18n::tr("Acak")));
        let repeat = gtk::Button::from_icon_name(
            Some("media-playlist-repeat-symbolic"),
            gtk::IconSize::Menu,
        );
        let volume = scale(crate::i18n::tr("Volume pemutar"));
        volume.set_width_request(74);
        row.add(&shuffle);
        row.add(&repeat);
        row.add(&volume);
        for w in [
            shuffle.upcast_ref::<gtk::Widget>(),
            repeat.upcast_ref(),
            volume.upcast_ref(),
        ] {
            w.set_no_show_all(true);
        }
        card.add(&row);
        Self {
            selector,
            preferred: RefCell::new(preferred.into()),
            updating: Cell::default(),
            seek,
            times,
            timeline,
            position: RefCell::default(),
            timer: Cell::default(),
            shuffle,
            repeat,
            volume,
            mode: RefCell::default(),
            pending: Cell::default(),
        }
    }
    pub fn choices(&self, tracks: &[Track]) {
        self.updating.set(true);
        self.selector.remove_all();
        self.selector
            .append(Some("auto"), crate::i18n::tr("Otomatis"));
        for t in tracks {
            let label = t
                .player
                .trim_start_matches(PREFIX)
                .chars()
                .take(14)
                .collect::<String>();
            self.selector.append(Some(&t.player), &label);
        }
        let pref = self.preferred.borrow();
        if !pref.is_empty() && !tracks.iter().any(|t| t.player == *pref) {
            self.selector
                .append(Some(&pref), crate::i18n::tr("Pilihan luring"));
        }
        self.selector
            .set_active_id(Some(if pref.is_empty() { "auto" } else { &pref }));
        self.updating.set(false);
    }
    fn paint(&self) -> bool {
        let pos = self.position.borrow();
        let Some(p) = pos.as_ref() else { return false };
        let us = p.value();
        let clock = |v: i64| format!("{}:{:02}", v / 60_000_000, v / 1_000_000 % 60);
        self.times
            .set_text(&format!("{} / {}", clock(us), clock(p.length)));
        if !self.seek.state_flags().contains(gtk::StateFlags::ACTIVE) {
            self.seek.set_value(us as f64 / p.length as f64);
        }
        (p.rate > 0. && us < p.length) || (p.rate < 0. && us > 0)
    }
    pub fn show(&self, t: &Track) {
        self.updating.set(true);
        self.position.replace(Position::read(t));
        self.timeline.set_visible(self.position.borrow().is_some());
        self.seek.set_sensitive(
            allowed(t, "CanSeek")
                && self
                    .position
                    .borrow()
                    .as_ref()
                    .is_some_and(|p| p.id.is_some()),
        );
        let control = allowed(t, "CanControl");
        let shuffle = t.props.get("Shuffle").and_then(Variant::get::<bool>);
        self.shuffle.set_visible(control && shuffle.is_some());
        self.shuffle.set_active(shuffle.unwrap_or(false));
        let mode = t
            .props
            .get("LoopStatus")
            .and_then(Variant::str)
            .unwrap_or("");
        self.mode.replace(mode.to_string());
        self.repeat.set_visible(control && !mode.is_empty());
        self.repeat.set_tooltip_text(Some(match mode {
            "Track" => crate::i18n::tr("Ulangi lagu"),
            "Playlist" => crate::i18n::tr("Ulangi daftar"),
            _ => crate::i18n::tr("Pengulangan mati"),
        }));
        self.repeat
            .set_opacity(if mode == "None" { 0.6 } else { 1. });
        let vol = t
            .props
            .get("Volume")
            .and_then(Variant::get::<f64>)
            .filter(|n| n.is_finite() && *n >= 0.);
        self.volume.set_visible(control && vol.is_some());
        self.volume.set_value(vol.unwrap_or(0.).min(1.));
        self.updating.set(false);
    }
}
impl Music {
    pub fn bind_transport(self: &Rc<Self>, remember: impl Fn(String) + 'static) {
        let w = Rc::downgrade(self);
        self.transport.selector.connect_changed(move |combo| {
            let Some(m) = w.upgrade().filter(|m| !m.transport.updating.get()) else {
                return;
            };
            let id = combo
                .active_id()
                .filter(|s| s != "auto")
                .unwrap_or_default()
                .to_string();
            m.transport.preferred.replace(id.clone());
            remember(id);
            m.update();
        });
        let w = Rc::downgrade(self);
        self.transport.timeline.connect_map(move |_| {
            if let Some(m) = w.upgrade() {
                m.progress()
            }
        });
        let w = Rc::downgrade(self);
        self.transport.timeline.connect_unmap(move |_| {
            if let Some(m) = w.upgrade() {
                stop(&m.transport.timer)
            }
        });
        let w = Rc::downgrade(self);
        self.transport.shuffle.connect_toggled(move |b| {
            if let Some(m) = w.upgrade().filter(|m| !m.transport.updating.get()) {
                m.property("Shuffle", b.is_active().to_variant());
            }
        });
        let w = Rc::downgrade(self);
        self.transport.repeat.connect_clicked(move |_| {
            if let Some(m) = w.upgrade() {
                let next = match m.transport.mode.borrow().as_str() {
                    "Track" => "Playlist",
                    "Playlist" => "None",
                    _ => "Track",
                };
                m.property("LoopStatus", next.to_variant());
            }
        });
        for (slider, seek) in [
            (&self.transport.seek, true),
            (&self.transport.volume, false),
        ] {
            let w = Rc::downgrade(self);
            slider.connect_change_value(move |_, _, value| {
                if let Some(m) = w.upgrade() {
                    let target = m.active.borrow().clone();
                    let value = value.clamp(0., 1.);
                    let args = if seek {
                        m.transport.position.borrow().as_ref().and_then(|p| {
                            p.id.as_ref()
                                .map(|id| (id, (value * p.length as f64) as i64).to_variant())
                        })
                    } else {
                        None
                    };
                    stop(&m.transport.pending);
                    let weak = w.clone();
                    m.transport.pending.set(Some(glib::timeout_add_local_once(
                        Duration::from_millis(130),
                        move || {
                            if let Some(m) = weak.upgrade() {
                                m.transport.pending.take();
                                if *m.active.borrow() != target {
                                    return;
                                }
                                if let Some(args) = args {
                                    m.command(PLAYER, "SetPosition", args);
                                } else if !seek {
                                    m.property("Volume", value.to_variant());
                                }
                            }
                        },
                    )));
                }
                glib::Propagation::Proceed
            });
        }
    }
    fn property(self: &Rc<Self>, key: &str, value: Variant) {
        self.command(PROPS, "Set", (PLAYER, key, value).to_variant());
    }
    fn command(self: &Rc<Self>, iface: &'static str, method: &'static str, args: Variant) {
        let Some((bus, _)) = &*self.signals.borrow() else {
            return;
        };
        let bus = bus.clone();
        let target = self.active.borrow().clone();
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let ok = call(&bus, &target, iface, method, Some(&args))
                .await
                .is_some();
            if let Some(m) = w.upgrade().filter(|m| *m.active.borrow() == target) {
                if !ok {
                    m.artist.set_tooltip_text(Some("Perintah ditolak pemutar"));
                }
                m.update();
            }
        });
    }
    pub(super) fn progress(self: &Rc<Self>) {
        let t = &self.transport;
        stop(&t.timer);
        if !t.timeline.is_mapped() || !t.paint() {
            return;
        }
        let w = Rc::downgrade(self);
        t.timer.set(Some(glib::timeout_add_local(
            Duration::from_millis(500),
            move || {
                if let Some(m) = w.upgrade() {
                    if m.transport.paint() {
                        return glib::ControlFlow::Continue;
                    }
                    m.transport.timer.take();
                }
                glib::ControlFlow::Break
            },
        )));
    }
}
#[test]
fn position_has_typed_id_and_pauses() {
    let mut t = Track::default();
    t.props.insert("Position".into(), 2_000_000i64.to_variant());
    assert!(Position::read(&t).is_none());
    t.meta
        .insert("mpris:length".into(), 10_000_000i64.to_variant());
    t.meta.insert(
        "mpris:trackid".into(),
        glib::variant::ObjectPath::try_from("/music/one")
            .unwrap()
            .to_variant(),
    );
    let p = Position::read(&t).unwrap();
    assert_eq!(p.value(), 2_000_000);
    assert_eq!(
        (p.id.unwrap(), 2_000_000i64).to_variant().type_().as_str(),
        "(ox)"
    );
}
