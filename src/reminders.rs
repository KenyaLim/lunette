//! Local wall-clock alarms. Only one deadline per task is ever pending.
use gtk::glib::DateTime;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

#[derive(Clone, Debug, Default)]
pub struct Task {
    pub title: String,
    pub due: Option<i64>,
    pub repeat: i64,
    pub done: bool,
}

impl Task {
    pub fn fire(&mut self, now: i64) -> bool {
        let Some(at) = self.due else { return false };
        if self.done || at > now {
            return false;
        }
        // Never replay a burst of missed intervals after sleep.
        self.due = if self.repeat > 0 {
            Some(at + ((now - at) / self.repeat + 1) * self.repeat)
        } else {
            None
        };
        true
    }
    fn decode(item: &Value) -> Option<Self> {
        let title = item["title"].as_str()?.trim();
        if title.is_empty() || title.contains('\0') {
            return None;
        }
        let due = item["due"]
            .as_i64()
            .filter(|n| (1..=253402300799).contains(n));
        let repeat = item["repeat"]
            .as_i64()
            .filter(|n| (60..=86400).contains(n))
            .unwrap_or(0);
        Some(Self {
            title: title.to_string(),
            due,
            repeat,
            done: item["done"].as_bool().unwrap_or(false),
        })
    }
}

pub fn deadline(text: &str, now: &DateTime) -> Result<Option<i64>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let bad = "Gunakan 14:30 atau +10 untuk 10 menit.";
    if let Some(raw) = text.strip_prefix('+') {
        let mins = raw
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=525600).contains(n))
            .ok_or(bad)?;
        return Ok(Some(now.to_unix() + mins * 60));
    }
    let (h, m) = text.split_once(':').ok_or(bad)?;
    if m.len() != 2 || h.len() > 2 || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(bad);
    }
    let h = h.parse::<i32>().ok().filter(|x| *x < 24).ok_or(bad)?;
    let m = m.parse::<i32>().ok().filter(|x| *x < 60).ok_or(bad)?;
    let day = if (h, m) <= (now.hour(), now.minute()) {
        now.add_days(1).map_err(|_| bad)?
    } else {
        now.clone()
    };
    DateTime::from_local(day.year(), day.month(), day.day_of_month(), h, m, 0.)
        .map(|t| Some(t.to_unix()))
        .map_err(|_| bad)
}

#[derive(Default, Clone)]
pub struct Data {
    pub tasks: Vec<Task>,
    pub note: String,
}
impl Data {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let bytes = match fs::read(dir.join("planner.json")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result?,
        };
        let v: Value = serde_json::from_slice(&bytes)?;
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "planner.json");
        let tasks = v["tasks"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(Task::decode)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(invalid)?;
        let note = v["note"]
            .as_str()
            .filter(|s| !s.contains('\0'))
            .ok_or_else(invalid)?
            .to_string();
        Ok(Self { tasks, note })
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tasks: Vec<_> = self
            .tasks
            .iter()
            .map(|t| json!({"title":t.title,"due":t.due,"repeat":t.repeat,"done":t.done}))
            .collect();
        let tmp = dir.join(format!(".planner-{}", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            f.write_all(&serde_json::to_vec_pretty(
                &json!({"tasks":tasks,"note":self.note}),
            )?)?;
            f.sync_all()?;
            fs::rename(&tmp, dir.join("planner.json"))
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_input() {
        let now = DateTime::from_local(2026, 12, 31, 23, 50, 0.).unwrap();
        assert_eq!(deadline("00:05", &now), Ok(Some(now.to_unix() + 900)));
        assert_eq!(deadline("+15", &now), deadline("00:05", &now));
        assert_eq!(deadline("", &now), Ok(None));
        for input in ["24:00", "09:60", "+0", "08:", "-1:03"] {
            assert!(deadline(input, &now).is_err())
        }
    }
    #[test]
    fn once_and_repeating() {
        let mut t = Task {
            due: Some(50),
            ..Task::default()
        };
        assert!(!t.fire(49));
        assert!(t.fire(50));
        assert!(!t.fire(51));
        t.due = Some(50);
        t.repeat = 60;
        assert!(t.fire(250));
        assert_eq!(t.due, Some(290));
        assert!(!t.fire(251));
        t.done = true;
        assert!(!t.fire(350));
    }
    #[test]
    fn persistence() {
        let dir = std::env::temp_dir().join(format!("planner-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let data = Data {
            note: "Satu\nDua".into(),
            tasks: vec![Task {
                title: "Minum".into(),
                due: Some(100),
                repeat: 120,
                ..Task::default()
            }],
        };
        data.save(&dir).unwrap();
        let read = Data::load(&dir).unwrap();
        assert_eq!(read.note, data.note);
        assert_eq!(read.tasks[0].due, Some(100));
        let file = dir.join("planner.json");
        fs::write(&file, "{").unwrap();
        assert!(Data::load(&dir).is_err());
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
