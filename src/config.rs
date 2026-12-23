use serde_json::{json, Value};
use std::{env, fs, io, path::PathBuf};

pub const OPTIONS: [(&str, &str); 9] = [
    ("album_art", "Sampul album"),
    ("online_art", "Sampul daring (HTTPS)"),
    ("visualizer", "Spektrum audio"),
    ("compact_visualizer", "Spektrum saat ringkas"),
    ("tasks", "Tugas & pengingat"),
    ("focus", "Fokus & timer"),
    ("notes", "Catatan"),
    ("world", "Jam dunia & progres hari"),
    ("desktop_alerts", "Notifikasi desktop"),
];
pub const REACTIONS: [(&str, &str); 13] = [
    ("mascot", "Tampilkan maskot"),
    ("mascot_peek", "Mengintip tanpa hover"),
    ("breath", "Bernapas"),
    ("blink", "Berkedip"),
    ("hover", "Menoleh ke kursor"),
    ("jump", "Lompat saat diklik"),
    ("dance", "Gerakan musik"),
    ("low", "Baterai lemah"),
    ("charge", "Mengisi daya"),
    ("sleep", "Tidur saat tidak aktif"),
    ("greet", "Salam pembuka"),
    ("happy_task", "Tugas selesai"),
    ("happy_focus", "Pomodoro selesai"),
];
pub const WEIGHTS: [&str; 4] = ["Regular", "Medium", "SemiBold", "Bold"];
pub const SIDES: [&str; 3] = ["Bawah", "Kiri", "Kanan"];
pub const FACES: [&str; 4] = ["Otomatis", "Lembut", "Ceria", "Mengantuk"];
pub const SKINS: [&str; 2] = ["Mimi", "Gambar lokal"];
pub const LIGHT: [&str; 4] = ["#FFF6FA", "#32273B", "#97375F", "#345D90"];
pub const WIDGETS: [&str; 4] = ["clock", "media", "calendar", "system"];
pub const POS: [&str; 6] = [
    "top-left",
    "top-center",
    "top-right",
    "bottom-left",
    "bottom-center",
    "bottom-right",
];
pub const CLOCK: [&str; 4] = ["%H:%M", "%H:%M:%S", "%I:%M %p", "%I:%M:%S %p"];
pub const COLORS: [(&str, &str); 4] = [
    ("background", "#20202C"),
    ("foreground", "#F9EDF5"),
    ("accent", "#F4B8D7"),
    ("secondary", "#A9CBF9"),
];
pub const NUM: [(&str, i32, i32, i32); 23] = [
    ("monitor", -1, -1, 63),
    ("offset_x", 0, -16000, 16000),
    ("offset_y", 8, -16000, 16000),
    ("width", 126, 64, 800),
    ("height", 30, 20, 120),
    ("expanded_width", 388, 220, 1000),
    ("radius", 18, 0, 60),
    ("opacity", 100, 20, 100),
    ("font_size", 14, 10, 26),
    ("refresh", 3, 1, 300),
    ("background_opacity", 82, 0, 100),
    ("animation_ms", 350, 0, 800),
    ("track_chars", 20, 5, 48),
    ("calendar_minutes", 10, 2, 120),
    ("mascot_size", 46, 24, 96),
    ("mascot_speed", 100, 25, 200),
    ("sleep_seconds", 15, 5, 1800),
    ("event_seconds", 5, 1, 60),
    ("mascot_intensity", 100, 0, 120),
    ("mascot_frequency", 5, 2, 30),
    ("work_minutes", 25, 1, 720),
    ("short_minutes", 5, 1, 720),
    ("long_minutes", 15, 1, 720),
];

#[derive(Clone)]
pub struct Config(pub Value);
impl Config {
    pub fn load(input: &str) -> Self {
        let mut raw: Value = serde_json::from_str(input).unwrap_or_default();
        // Version 0.1 only knew three tiles. Migrate its complete default list once.
        if raw.get("calendar_minutes").is_none()
            && raw["widgets"] == json!(["clock", "media", "system"])
        {
            raw["widgets"] = json!(WIDGETS);
        }
        Self::validate(raw)
    }
    pub fn parse(input: &str) -> Self {
        Self::validate(serde_json::from_str(input).unwrap_or_default())
    }
    fn validate(mut v: Value) -> Self {
        if !v.is_object() {
            v = json!({});
        }
        for (k, d, min, max) in NUM {
            v[k] = json!(v[k]
                .as_i64()
                .unwrap_or(d as i64)
                .clamp(min as i64, max as i64));
        }
        for (k, d) in COLORS {
            let s = v[k].as_str().unwrap_or_default();
            if !(s.len() == 7
                && s.starts_with('#')
                && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
            {
                v[k] = json!(d);
            }
        }
        for (k, list, d) in [
            ("language", &["Indonesia", "English"][..], "Indonesia"),
            ("profile", &crate::theme::PROFILES[..], "Balanced"),
            ("theme_mode", &crate::theme::MODES[..], "Kustom"),
            ("font_weight", &WEIGHTS[..], WEIGHTS[3]),
            ("mascot_side", &SIDES[..], "Kanan"),
            ("expression", &FACES[..], FACES[0]),
            ("mascot_skin", &SKINS[..], SKINS[0]),
            ("position", &POS[..], POS[1]),
            ("clock_format", &CLOCK[..], CLOCK[0]),
        ] {
            if !list.contains(&v[k].as_str().unwrap_or_default()) {
                v[k] = json!(d);
            }
        }
        for (key, default) in [("light_at", "07:00"), ("dark_at", "19:00")] {
            if v[key].as_str().and_then(crate::theme::minute).is_none() {
                v[key] = json!(default);
            }
        }
        if !v["font_family"].as_str().is_some_and(|s| {
            !s.trim().is_empty()
                && s.len() <= 80
                && s.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c))
        }) {
            v["font_family"] = json!("Ubuntu Sans");
        }
        if !v["preferred_player"]
            .as_str()
            .is_some_and(|n| n.len() <= 255 && !n.contains('\0'))
        {
            v["preferred_player"] = json!("");
        }
        if !v["mascot_path"].as_str().is_some_and(|s| {
            s.is_empty() || (s.starts_with('/') && s.len() <= 4096 && !s.contains('\0'))
        }) {
            v["mascot_path"] = json!("");
        }
        if !v["transparency"].is_boolean() {
            v["transparency"] = json!(v["opacity"] != 100 || v["background_opacity"] != 100);
        }
        for key in ["bow", "auto_focus", "resume_focus", "art_accent"] {
            if !v[key].is_boolean() {
                v[key] = json!(false);
            }
        }
        if !v["animations"].is_boolean() {
            v["animations"] = json!(true);
        }
        for (key, _, default) in crate::events::OPTIONS {
            if !v[key].is_boolean() {
                v[key] = json!(default);
            }
        }
        for (key, _) in OPTIONS.into_iter().chain(REACTIONS) {
            if !v[key].is_boolean() {
                v[key] = json!(true);
            }
        }
        if !v["compact_music"].is_boolean() {
            v["compact_music"] = json!(true);
        }
        if !v["always_on_top"].is_boolean() {
            v["always_on_top"] = json!(true);
        }
        let mut keys = vec![];
        if let Some(items) = v["widgets"].as_array() {
            for item in items.iter().filter_map(Value::as_str) {
                if WIDGETS.contains(&item) && !keys.contains(&item) {
                    keys.push(item);
                }
            }
        } else {
            keys.extend(WIDGETS);
        }
        v["widgets"] = json!(keys);
        Self(v)
    }
    pub fn opacities(&self) -> (f64, f64) {
        if self.0["transparency"] == true {
            (
                self.n("background_opacity") as f64 / 100.,
                self.n("opacity") as f64 / 100.,
            )
        } else {
            (1., 1.)
        }
    }
    pub fn duration(&self, base: u32) -> u32 {
        if self.0["animations"] != true {
            return 0;
        }
        (base * self.n("animation_ms") as u32 + 175) / 350
    }
    pub fn n(&self, k: &str) -> i32 {
        self.0[k].as_i64().unwrap() as i32
    }
    pub fn s(&self, k: &str) -> &str {
        self.0[k].as_str().unwrap()
    }
    pub fn keys(&self) -> Vec<&str> {
        self.0["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect()
    }
    pub fn set_position(&mut self, monitor: i32, x: i32, y: i32) {
        self.0["position"] = json!("top-center");
        self.0["monitor"] = json!(monitor);
        self.0["offset_x"] = json!(x.clamp(-16000, 16000));
        self.0["offset_y"] = json!(y.clamp(0, 16000));
    }
    pub fn place(&self, (x, y, w, h): (i32, i32, i32, i32), width: i32, height: i32) -> (i32, i32) {
        let dx = (w - width).max(0);
        let dy = (h - height).max(0);
        let pos = self.s("position");
        let left = if pos.ends_with("right") {
            dx
        } else if pos.ends_with("center") {
            dx / 2
        } else {
            0
        };
        let top = if pos.starts_with("bottom") { dy } else { 0 };
        (
            x + (left + self.n("offset_x")).clamp(0, dx),
            y + (top + self.n("offset_y")).clamp(0, dy),
        )
    }
    pub fn save(&self, dir: PathBuf) -> io::Result<()> {
        match fs::read(dir.join("config.json")) {
            Ok(old) if !serde_json::from_slice::<Value>(&old).is_ok_and(|v| v.is_object()) => {
                crate::storage::replace(
                    &dir,
                    &format!("config.corrupt-{}", gtk::glib::real_time()),
                    &old,
                )?;
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        crate::storage::replace(&dir, "config.json", &serde_json::to_vec_pretty(&self.0)?)
    }
}
pub fn directory() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").expect("HOME is required")).join(".config")
        })
        .join("lunette")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration() {
        let old = r#"{"widgets":["clock","media","system"]}"#;
        assert_eq!(Config::load(old).keys(), WIDGETS);
        let hidden = Config::parse(old);
        assert_eq!(Config::load(&hidden.0.to_string()).keys(), hidden.keys());
    }
    #[test]
    fn transparency() {
        assert_eq!(Config::parse("{}").opacities(), (0.82, 1.));
        let old = Config::load(r#"{"background_opacity":82,"opacity":98}"#);
        assert_eq!(old.opacities(), (0.82, 0.98));
        let mut solid =
            Config::parse(r#"{"background_opacity":35,"opacity":81,"transparency":false}"#);
        assert_eq!(solid.opacities(), (1., 1.));
        solid.0["transparency"] = json!(true);
        assert_eq!(solid.opacities(), (0.35, 0.81));
        assert_eq!(
            Config::parse(r#"{"background_opacity":100,"opacity":100}"#).0["transparency"],
            false
        );
        assert_eq!(
            Config::parse(r#"{"background_opacity":-1,"opacity":2,"transparency":"yes"}"#)
                .opacities(),
            (0., 0.2)
        );
    }
    #[test]
    fn typography() {
        let c = Config::parse(r#"{"font_family":"Inter","font_weight":"Bold"}"#);
        assert_eq!((c.s("font_family"), c.s("font_weight")), ("Inter", "Bold"));
        assert_eq!(
            Config::parse(r#"{"font_weight":999}"#).s("font_weight"),
            "Bold"
        );
    }
    #[test]
    fn compact_defaults() {
        let c = Config::parse("{}");
        assert_eq!(
            (c.n("height"), c.n("mascot_size"), c.n("sleep_seconds")),
            (30, 46, 15)
        );
        assert_eq!(c.0["mascot_peek"], true);
        assert_eq!(c.s("mascot_side"), "Kanan");
        assert_eq!(
            Config::parse(r#"{"mascot_side":"Bawah"}"#).s("mascot_side"),
            "Bawah"
        );
        let saved = Config::parse(r#"{"height":25,"font_weight":"SemiBold","mascot_peek":false}"#);
        assert_eq!(saved.0["mascot_peek"], false);
        assert_eq!(
            (saved.n("height"), saved.s("font_weight")),
            (25, "SemiBold")
        );
    }
    #[test]
    fn mascot_and_motion() {
        let c = Config::parse(
            r#"{"font_family":"bad; }","mascot_size":800,"mascot_speed":0,"expression":123,"mascot_path":"relative"}"#,
        );
        assert_eq!(
            (
                c.s("font_family"),
                c.n("mascot_size"),
                c.n("mascot_speed"),
                c.s("mascot_path")
            ),
            ("Ubuntu Sans", 96, 25, "")
        );
        assert_eq!(
            (c.duration(350), c.duration(175), c.duration(225)),
            (350, 175, 225)
        );
        assert_eq!(Config::parse(r#"{"animations":false}"#).duration(350), 0);
        assert_eq!(Config::parse(r#"{"animation_ms":0}"#).duration(225), 0);
    }
    #[test]
    fn malformed() {
        for raw in ["null", "[", "3"] {
            assert_eq!(Config::parse(raw).n("width"), 126);
        }
    }
    #[test]
    fn validation() {
        let c = Config::parse(
            r#"{"opacity":400,"width":true,"accent":"red","widgets":["media",{},"media"]}"#,
        );
        assert_eq!(
            (c.n("opacity"), c.n("width"), c.s("accent"), c.keys()),
            (100, 126, "#F4B8D7", vec!["media"])
        );
    }
    #[test]
    fn round_trip() {
        let dir = env::temp_dir().join(format!("lunette-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for items in [json!([]), json!(["media", "clock"])] {
            let c = Config::parse(&json!({"widgets":items,"future":42}).to_string());
            c.save(dir.clone()).unwrap();
            assert_eq!(
                Config::parse(&fs::read_to_string(dir.join("config.json")).unwrap()).0,
                c.0
            );
        }
        fs::remove_file(dir.join("config.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn drag_and_reset() {
        let mut c = Config::parse(r#"{"position":"bottom-left","font_size":17}"#);
        c.set_position(1, -100, 60);
        assert_eq!(c.place((-1000, 30, 1000, 700), 200, 50), (-700, 90));
        c.set_position(-1, 0, 8);
        assert_eq!(c.place((0, 30, 1000, 700), 200, 50), (400, 38));
        assert_eq!(c.n("font_size"), 17);
    }
    #[test]
    fn placement() {
        let c = Config::parse(r#"{"position":"bottom-right","offset_y":-8,"offset_x":99}"#);
        assert_eq!(c.place((-1200, 28, 1200, 700), 300, 40), (-300, 680));
        assert_eq!(c.place((-1200, 28, 1200, 700), 1400, 800), (-1200, 28));
    }
}

pub type Writer = crate::storage::Queue<(Config, Config)>;
pub fn merge(latest: &mut Config, base: &Config, edited: &Config) {
    for (k, v) in edited.0.as_object().into_iter().flatten() {
        if base.0[k] != *v {
            latest.0[k] = v.clone();
        }
    }
}
pub fn writer(dir: PathBuf, mut latest: Config) -> Writer {
    Writer::new(move |(base, next)| {
        let mut candidate = latest.clone();
        merge(&mut candidate, base, next);
        candidate.save(dir.clone())?;
        latest = candidate;
        Ok(())
    })
}
#[test]
fn overlapping_edits() {
    let dir = std::env::temp_dir().join(format!("lunette-merge-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("config.json"), "{").unwrap();
    let base = Config::parse(r#"{"extra":42}"#);
    let w = writer(dir.clone(), base.clone());
    let mut position = base.clone();
    position.set_position(1, 44, 33);
    let mut theme = base.clone();
    theme.0["height"] = json!(52);
    drop(w.submit((base.clone(), position)));
    drop(w.submit((base, theme)));
    drop(w);
    let c = Config::load(&fs::read_to_string(dir.join("config.json")).unwrap());
    assert_eq!((c.n("offset_x"), c.n("height"), c.n("extra")), (44, 52, 42));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn logical_work_areas() {
    for (width, height) in [(1366, 768), (1920, 1080), (2560, 1440)] {
        for scale in [1, 2] {
            let (w, h) = (width / scale, height / scale - 30);
            for left in [0, -w] {
                for position in POS {
                    let c = Config::parse(
                        &json!({"position":position,"offset_x":16000,"offset_y":16000}).to_string(),
                    );
                    let (x, y) = c.place((left, 30, w, h), 340, 260);
                    assert!(x >= left && x + 340 <= left + w && y >= 30 && y + 260 <= h + 30);
                }
            }
        }
    }
}
