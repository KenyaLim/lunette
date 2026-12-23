use crate::config::*;
use gtk::{gdk, glib, prelude::*, ResponseType};
use serde_json::{json, Value};

type Reader = (&'static str, Box<dyn Fn() -> Value>);

fn page(tabs: &gtk::Notebook, name: &str) -> gtk::Grid {
    let grid = gtk::Grid::builder()
        .column_spacing(14)
        .row_spacing(9)
        .margin(14)
        .build();
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.add(&grid);
    tabs.append_page(&scroll, Some(&gtk::Label::new(Some(crate::i18n::tr(name)))));
    grid
}
fn field(grid: &gtk::Grid, label: &str, item: &impl IsA<gtk::Widget>) {
    let row = grid.children().len() as i32 / 2;
    let title = gtk::Label::new(Some(crate::i18n::tr(label)));
    title.set_xalign(0.);
    title.set_hexpand(true);
    grid.attach(&title, 0, row, 1, 1);
    grid.attach(item, 1, row, 1, 1);
}
#[cfg(test)]
pub fn open_in(
    parent: &gtk::Window,
    c: Config,
    dir: std::path::PathBuf,
    apply: impl Fn(Config) + 'static,
) {
    open(parent, c.clone(), std::rc::Rc::new(writer(dir, c)), apply);
}
pub fn open(
    parent: &gtk::Window,
    c: Config,
    queue: std::rc::Rc<Writer>,
    apply: impl Fn(Config) + 'static,
) {
    if let Some(d) = gtk::Window::list_toplevels()
        .into_iter()
        .find(|w| w.widget_name() == "preferences" && w.is_visible())
    {
        if let Ok(d) = d.downcast::<gtk::Window>() {
            d.present();
            return;
        }
    }
    let dialog = gtk::Dialog::with_buttons(
        Some(crate::i18n::tr("Preferensi Lunette")),
        Some(parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        &[
            (crate::i18n::tr("Batal"), ResponseType::Cancel),
            (crate::i18n::tr("Simpan"), ResponseType::Ok),
        ],
    );
    dialog.set_default_size(510, 540);
    dialog.set_widget_name("preferences");
    let tabs = gtk::Notebook::new();
    tabs.set_widget_name("preferences-tabs");
    tabs.set_scrollable(true);
    dialog.content_area().pack_start(&tabs, true, true, 6);
    let grid = page(&tabs, "Widget");
    let mut checks = vec![];
    let mut order = WIDGETS;
    let enabled = c.keys();
    order.sort_by_key(|key| {
        enabled
            .iter()
            .position(|value| value == key)
            .unwrap_or(WIDGETS.len())
    });
    let mut positions = vec![];
    for (idx, key) in order.into_iter().enumerate() {
        let check = gtk::Switch::new();
        check.set_active(c.keys().contains(&key));
        let item = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let rank = gtk::SpinButton::with_range(1., WIDGETS.len() as f64, 1.);
        rank.set_value((idx + 1) as f64);
        rank.set_tooltip_text(Some(
            "Urutan dari atas. Nomor sama mengikuti urutan sebelumnya.",
        ));
        item.add(&rank);
        item.add(&check);
        positions.push((key, rank));
        field(
            &grid,
            match key {
                "clock" => "Jam & tanggal",
                "media" => "Musik",
                "calendar" => "Google Calendar",
                _ => "Sistem",
            },
            &item,
        );
        checks.push((key, check));
    }
    let mut fields: Vec<Reader> = vec![];
    let compact = gtk::Switch::new();
    compact.set_active(c.0["compact_music"] == true);
    field(&grid, "Lagu saat ringkas", &compact);
    fields.push((
        "compact_music",
        Box::new(move || json!(compact.is_active())),
    ));
    let top = gtk::Switch::new();
    top.set_active(c.0["always_on_top"] == true);
    field(&grid, "Selalu di atas", &top);
    fields.push(("always_on_top", Box::new(move || json!(top.is_active()))));
    for (key, label, list) in [
        (
            "language",
            "Bahasa / Language ↻",
            &["Indonesia", "English"][..],
        ),
        ("profile", "Kinerja", &crate::theme::PROFILES[..]),
        ("clock_format", "Jam", &CLOCK[..]),
        ("position", "Posisi", &POS[..]),
    ] {
        let combo = gtk::ComboBoxText::new();
        for choice in list {
            combo.append(Some(choice), crate::i18n::tr(choice));
        }
        combo.set_active_id(Some(c.s(key)));
        field(&grid, label, &combo);
        fields.push((
            key,
            Box::new(move || json!(combo.active_id().unwrap().as_str())),
        ));
    }
    transparency(&tabs, &c, &mut fields);
    let grid = page(&tabs, "Alat");
    for (key, label) in OPTIONS.into_iter().chain([
        ("auto_focus", "Lanjut fokus dan jeda otomatis"),
        ("resume_focus", "Pulihkan sesi saat dibuka"),
        ("art_accent", "Aksen dari sampul"),
    ]) {
        let check = gtk::Switch::new();
        check.set_active(c.0[key] == true);
        field(&grid, label, &check);
        fields.push((key, Box::new(move || json!(check.is_active()))));
    }
    let events = page(&tabs, "Peristiwa");
    for (key, label, _) in crate::events::OPTIONS {
        let check = gtk::Switch::new();
        check.set_active(c.0[key] == true);
        field(&events, label, &check);
        fields.push((key, Box::new(move || json!(check.is_active()))));
    }
    let mascot = page(&tabs, "Maskot");
    for (key, label) in REACTIONS.into_iter().chain([("bow", "Pita Mimi")]) {
        let check = gtk::Switch::new();
        check.set_active(c.0[key] == true);
        field(&mascot, label, &check);
        fields.push((key, Box::new(move || json!(check.is_active()))));
    }
    let skin = gtk::ComboBoxText::new();
    for (key, label, choices) in [
        ("mascot_skin", "Desain", &SKINS[..]),
        ("mascot_side", "Posisi", &SIDES[..]),
        ("expression", "Ekspresi", &FACES[..]),
    ] {
        let selector = if key == "mascot_skin" {
            skin.clone()
        } else {
            gtk::ComboBoxText::new()
        };
        for value in choices {
            selector.append(Some(value), crate::i18n::tr(value));
        }
        selector.set_active_id(Some(c.s(key)));
        field(&mascot, label, &selector);
        fields.push((
            key,
            Box::new(move || json!(selector.active_id().unwrap().as_str())),
        ));
    }
    let choose = gtk::FileChooserButton::new("Pilih PNG atau JPEG", gtk::FileChooserAction::Open);
    choose.set_width_chars(16);
    let filter = gtk::FileFilter::new();
    filter.add_mime_type("image/png");
    filter.add_mime_type("image/jpeg");
    choose.add_filter(filter);
    let prev = c.s("mascot_path").to_owned();
    if !prev.is_empty() {
        choose.set_filename(&prev);
    }
    choose.connect_file_set(move |_| {
        skin.set_active_id(Some(SKINS[1]));
    });
    field(&mascot, "Gambar lokal (≤ 5 MiB)", &choose);
    fields.push((
        "mascot_path",
        Box::new(move || {
            json!(choose
                .filename()
                .and_then(|p| p.to_str().map(str::to_owned))
                .unwrap_or_else(|| prev.clone()))
        }),
    ));
    let grid = page(&tabs, "Ukuran & posisi");
    let animate = gtk::Switch::new();
    animate.set_active(c.0["animations"] == true);
    field(&grid, "Aktifkan animasi", &animate);
    fields.push(("animations", Box::new(move || json!(animate.is_active()))));
    let labels = [
        "Monitor (-1 utama)",
        "Geser X",
        "Geser Y",
        "Lebar ringkas",
        "Tinggi tombol",
        "Lebar terbuka",
        "Radius",
        "Opasitas (%)",
        "Huruf (px)",
        "Metrik (detik)",
        "Latar (%)",
        "Animasi (ms, 0 mati)",
        "Panjang lagu (karakter)",
        "Kalender (menit)",
        "Ukuran (px)",
        "Kecepatan (%)",
        "Tidur setelah (detik)",
        "Durasi pesan (detik)",
        "Intensitas (%)",
        "Interval kedip (detik)",
        "Pomodoro (menit)",
        "Jeda pendek (menit)",
        "Jeda panjang (menit)",
    ];
    for ((key, _, min, max), label) in NUM.into_iter().zip(labels) {
        if matches!(key, "opacity" | "background_opacity") {
            continue;
        }
        let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
        spin.set_value(c.n(key) as f64);
        field(
            if key == "event_seconds" {
                &events
            } else if key.starts_with("mascot_") || key == "sleep_seconds" {
                &mascot
            } else {
                &grid
            },
            label,
            &spin,
        );
        fields.push((key, Box::new(move || json!(spin.value_as_int()))));
    }
    let grid = page(&tabs, "Tema");
    let mode = gtk::ComboBoxText::new();
    for name in crate::theme::MODES {
        mode.append(Some(name), crate::i18n::tr(name));
    }
    mode.set_active_id(Some(c.s("theme_mode")));
    field(&grid, "Mode", &mode);
    let choice = mode.clone();
    fields.push((
        "theme_mode",
        Box::new(move || json!(choice.active_id().unwrap_or_default().as_str())),
    ));
    for (key, label) in [("light_at", "Terang (HH:MM)"), ("dark_at", "Gelap (HH:MM)")] {
        let entry = gtk::Entry::new();
        entry.set_text(c.s(key));
        entry.set_max_length(5);
        field(&grid, label, &entry);
        fields.push((key, Box::new(move || json!(entry.text().as_str()))));
    }
    let presets = gtk::ComboBoxText::new();
    field(&grid, "Palet", &presets);
    let font = gtk::FontButton::new();
    font.set_font(&format!("{} 11", c.s("font_family")));
    font.set_show_size(false);
    field(&grid, "Jenis huruf", &font);
    let weight = gtk::ComboBoxText::new();
    for name in WEIGHTS {
        weight.append(Some(name), name);
    }
    weight.set_active_id(Some(c.s("font_weight")));
    field(&grid, "Ketebalan huruf", &weight);
    fields.push((
        "font_weight",
        Box::new(move || json!(weight.active_id().unwrap().as_str())),
    ));
    let old = c.s("font_family").to_owned();
    fields.push((
        "font_family",
        Box::new(move || {
            json!(font
                .font_desc()
                .and_then(|d| d.family())
                .map(|s| s.to_string())
                .unwrap_or_else(|| old.clone()))
        }),
    ));
    let mut picks = vec![];
    for (key, _) in COLORS {
        let picker = gtk::ColorButton::with_rgba(&c.s(key).parse::<gdk::RGBA>().unwrap());
        field(
            &grid,
            match key {
                "foreground" => "Teks",
                "accent" => "Aksen",
                "secondary" => "Sekunder",
                _ => "Latar",
            },
            &picker,
        );
        picks.push(picker.clone());
        fields.push((
            key,
            Box::new(move || {
                let color = picker.rgba();
                let rgb =
                    [color.red(), color.green(), color.blue()].map(|v| (v * 255.).round() as u8);
                json!(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
            }),
        ));
    }
    let preview = gtk::Label::new(Some("Lunette    •    09:41"));
    preview.set_widget_name("theme-sample");
    preview.set_height_request(48);
    field(&grid, "Pratinjau", &preview);
    let css = gtk::CssProvider::new();
    preview.style_context().add_provider(&css, 650);
    let colors = picks.iter().map(|p| p.downgrade()).collect::<Vec<_>>();
    let refresh = std::rc::Rc::new(move || {
        let v = colors
            .iter()
            .filter_map(|p| p.upgrade().map(|b| b.rgba().to_string()))
            .collect::<Vec<_>>();
        if v.len() == 4 {
            let _=css.load_from_data(format!("#theme-sample {{ background:{};color:{};border-radius:16px;border:2px solid {};font-weight:bold;}}",v[0],v[1],v[2]).as_bytes());
        }
    });
    refresh();
    for picker in &picks {
        let refresh = refresh.clone();
        let mode = mode.clone();
        picker.connect_rgba_notify(move |_| {
            mode.set_active(Some(0));
            refresh();
        });
    }
    for (name, _) in crate::theme::PRESETS {
        presets.append_text(name);
    }
    presets.connect_changed(move |combo| {
        if let Some(i) = combo.active() {
            mode.set_active(Some(0));
            for (picker, hex) in picks.iter().zip(crate::theme::PRESETS[i as usize].1) {
                picker.set_rgba(&hex.parse().unwrap());
            }
        }
    });
    let apply = std::rc::Rc::new(apply);
    dialog.connect_response(move |d, response| {
        if !d.is_sensitive() {
            return;
        }
        if response == ResponseType::DeleteEvent {
            return;
        }
        if response != ResponseType::Ok {
            d.close();
            return;
        }
        let mut data = c.0.clone();
        for (key, read) in &fields {
            data[*key] = read();
        }
        if ["light_at", "dark_at"]
            .iter()
            .any(|k| data[*k].as_str().and_then(crate::theme::minute).is_none())
            || data["light_at"] == data["dark_at"]
        {
            d.set_title("Pilih dua waktu berbeda (HH:MM)");
            return;
        }
        let mut ranked = positions.clone();
        ranked.sort_by_key(|(_, spin)| spin.value_as_int());
        let mut order: Vec<_> = ranked.into_iter().map(|(key, _)| key).collect();
        order.retain(|k| {
            checks
                .iter()
                .any(|(name, check)| name == k && check.is_active())
        });
        data["widgets"] = json!(order);
        let next = Config::parse(&data.to_string());
        let receipt = queue.submit((c.clone(), next.clone()));
        let apply = apply.clone();
        let d = d.clone();
        d.set_sensitive(false);
        glib::MainContext::default().spawn_local(async move {
            match receipt.await {
                Ok(Ok(())) => {
                    apply(next);
                    d.close();
                }
                _ => {
                    d.set_sensitive(true);
                    d.set_title("Gagal menyimpan config.json");
                }
            }
        });
    });
    dialog.show_all();
}

fn transparency(tabs: &gtk::Notebook, c: &Config, fields: &mut Vec<Reader>) {
    let grid = page(tabs, "Transparansi");
    let enabled = gtk::Switch::new();
    enabled.set_widget_name("transparency");
    enabled.set_active(c.0["transparency"] == true);
    enabled.set_halign(gtk::Align::End);
    field(&grid, "Aktifkan transparansi", &enabled);
    let preview = gtk::DrawingArea::new();
    preview.set_size_request(-1, 104);
    grid.attach(&preview, 0, 1, 2, 1);
    let slider = |key: &'static str, name: &str, row: i32| {
        let (_, _, min, max) = NUM.iter().find(|item| item.0 == key).unwrap();
        let scale =
            gtk::Scale::with_range(gtk::Orientation::Horizontal, *min as f64, *max as f64, 1.);
        scale.set_widget_name(key);
        scale.set_digits(0);
        scale.set_value_pos(gtk::PositionType::Right);
        scale.connect_format_value(|_, n| format!("{n:.0}%"));
        scale.set_value(c.n(key) as f64);
        scale.set_size_request(220, -1);
        scale.set_hexpand(true);
        let title = gtk::Label::new(Some(name));
        title.set_xalign(0.);
        grid.attach(&title, 0, row, 1, 1);
        grid.attach(&scale, 1, row, 1, 1);
        enabled
            .bind_property("active", &scale, "sensitive")
            .sync_create()
            .build();
        let weak = preview.downgrade();
        scale.connect_value_changed(move |_| {
            if let Some(p) = weak.upgrade() {
                p.queue_draw();
            }
        });
        scale
    };
    let fill = slider("background_opacity", "Opasitas latar", 2);
    let window = slider("opacity", "Seluruh jendela", 3);
    let presets = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    presets.set_homogeneous(true);
    for (label, value) in [("Tipis", 35.), ("Sedang", 65.), ("Pekat", 90.)] {
        let button = gtk::Button::with_label(label);
        let (s, f, w) = (enabled.clone(), fill.clone(), window.clone());
        button.connect_clicked(move |_| {
            s.set_active(true);
            f.set_value(value);
            w.set_value(100.);
        });
        presets.add(&button);
    }
    grid.attach(&presets, 0, 4, 2, 1);
    let hint=gtk::Label::new(Some("Matikan untuk tampilan solid. Nilai slider tetap disimpan.\nAgar teks tetap jelas, biarkan seluruh jendela di 100%."));
    hint.set_xalign(0.);
    hint.set_line_wrap(true);
    hint.set_max_width_chars(52);
    grid.attach(&hint, 0, 5, 2, 1);
    let weak = preview.downgrade();
    enabled.connect_active_notify(move |_| {
        if let Some(p) = weak.upgrade() {
            p.queue_draw();
        }
    });
    let (s, f, w) = (enabled.clone(), fill.clone(), window.clone());
    let (text, accent, _) = crate::style::palette(c);
    let [bg, fg, pink] = [c.s("background"), text, accent].map(|v| v.parse::<gdk::RGBA>().unwrap());
    // Draw a local sample over a two-tone backdrop, without changing the live window.
    preview.connect_draw(move |area, cr| {
        let width = area.allocated_width() as f64;
        let height = area.allocated_height() as f64;
        let gradient = gtk::cairo::LinearGradient::new(0., 0., width, 0.);
        gradient.add_color_stop_rgb(0., 0.29, 0.34, 0.59);
        gradient.add_color_stop_rgb(1., 1., 0.83, 0.90);
        let _ = cr.set_source(&gradient);
        let _ = cr.paint();
        let (a, b) = if s.is_active() {
            (f.value() / 100., w.value() / 100.)
        } else {
            (1., 1.)
        };
        cr.translate(width / 2., height / 2.);
        cr.push_group();
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_source_rgba(bg.red(), bg.green(), bg.blue(), a);
        cr.set_line_width(44.);
        cr.move_to(-76., 0.);
        cr.line_to(76., 0.);
        let _ = cr.stroke();
        cr.set_source_rgb(fg.red(), fg.green(), fg.blue());
        cr.select_font_face(
            "sans-serif",
            gtk::cairo::FontSlant::Normal,
            gtk::cairo::FontWeight::Bold,
        );
        cr.set_font_size(15.);
        cr.move_to(-58., 5.);
        let _ = cr.show_text("Lunette");
        cr.set_source_rgb(pink.red(), pink.green(), pink.blue());
        cr.set_line_width(3.);
        for (i, h) in [2., 6., 9., 4., 7.].into_iter().enumerate() {
            let x = 29. + i as f64 * 6.;
            cr.move_to(x, -h);
            cr.line_to(x, h);
        }
        let _ = cr.stroke();
        let _ = cr.pop_group_to_source();
        let _ = cr.paint_with_alpha(b);
        glib::Propagation::Proceed
    });
    fields.push(("transparency", Box::new(move || json!(enabled.is_active()))));
    for (key, scale) in [("background_opacity", fill), ("opacity", window)] {
        fields.push((key, Box::new(move || json!(scale.value().round() as i32))));
    }
}
