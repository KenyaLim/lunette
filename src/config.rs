use serde_json::{json, Value};
use std::{env, fs, io, path::PathBuf};

pub const OPTIONS: [(&str, &str); 5] = [
    ("tasks", "Tugas & pengingat"),
    ("focus", "Fokus & timer"),
    ("notes", "Catatan"),
    ("world", "Jam dunia & progres hari"),
    ("desktop_alerts", "Notifikasi desktop"),
];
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
pub const NUM: [(&str, i32, i32, i32); 14] = [
    ("monitor", -1, -1, 63),
    ("offset_x", 0, -16000, 16000),
    ("offset_y", 8, -16000, 16000),
    ("width", 126, 64, 800),
    ("height", 34, 24, 120),
    ("expanded_width", 388, 220, 1000),
    ("radius", 18, 0, 60),
    ("opacity", 100, 20, 100),
    ("font_size", 14, 10, 26),
    ("refresh", 3, 1, 300),
    ("background_opacity", 82, 0, 100),
    ("animation_ms", 240, 0, 800),
    ("track_chars", 20, 5, 48),
    ("calendar_minutes", 10, 2, 120),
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
            ("position", &POS[..], POS[1]),
            ("clock_format", &CLOCK[..], CLOCK[0]),
        ] {
            if !list.contains(&v[k].as_str().unwrap_or_default()) {
                v[k] = json!(d);
            }
        }
        for (key, _) in OPTIONS {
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
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!(".config-{}", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(&self.0)?)?;
        fs::rename(tmp, dir.join("config.json"))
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
    fn placement() {
        let c = Config::parse(r#"{"position":"bottom-right","offset_y":-8,"offset_x":99}"#);
        assert_eq!(c.place((-1200, 28, 1200, 700), 300, 40), (-300, 680));
        assert_eq!(c.place((-1200, 28, 1200, 700), 1400, 800), (-1200, 28));
    }
}
