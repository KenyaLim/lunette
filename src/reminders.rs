//! Local wall-clock alarms. Only one deadline per task is ever pending.
use gtk::glib::DateTime;
use serde_json::{json, Value};
use std::{fs, io, path::Path};

#[derive(Clone, Debug, Default)]
pub struct Task {
    pub title: String,
    pub due: Option<i64>,
    pub repeat: i64,
    pub done: bool,
    pub important: bool,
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
        if (!item["due"].is_null()
            && !item["due"]
                .as_i64()
                .is_some_and(|n| (1..=253402300799).contains(&n)))
            || item.get("repeat").is_some_and(|r| {
                !r.as_i64()
                    .is_some_and(|n| n == 0 || (60..=31536000).contains(&n))
            })
            || ["done", "important"]
                .iter()
                .any(|k| item.get(*k).is_some_and(|v| !v.is_boolean()))
        {
            return None;
        }
        let due = item["due"]
            .as_i64()
            .filter(|n| (1..=253402300799).contains(n));
        let repeat = item["repeat"]
            .as_i64()
            .filter(|n| (60..=31536000).contains(n))
            .unwrap_or(0);
        Some(Self {
            title: title.to_string(),
            due,
            repeat,
            important: item["important"] == true,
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
    if let Some((day, hour)) = text.split_once(' ') {
        let iso = format!("{day}T{hour}:00");
        let d =
            DateTime::from_iso8601(&iso, Some(&gtk::glib::TimeZone::local())).map_err(|_| bad)?;
        if d.format("%F %R").map_err(|_| bad)?.as_str() != text {
            return Err(bad);
        }
        return Ok(Some(d.to_unix()));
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
    pub notes: Vec<String>,
    pub history: Vec<(i64, u32)>,
    pub session: Option<(u32, i32, i64)>,
}
impl Data {
    pub fn restore_task(&mut self, index: usize, task: Task) {
        self.tasks.insert(index.min(self.tasks.len()), task);
    }
    pub fn load(dir: &Path) -> io::Result<Self> {
        let bytes = match fs::read(dir.join("planner.json")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result?,
        };
        Self::decode(&bytes)
    }
    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let v: Value = serde_json::from_slice(bytes)?;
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
        let notes: Vec<String> = v
            .get("notes")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        let history: Vec<(i64, u32)> = v
            .get("history")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        let session: Option<(u32, i32, i64)> = serde_json::from_value(v["session"].clone())?;
        if notes.iter().any(|n| n.contains('\0'))
            || v.get("schema").is_some_and(|n| n != 1 && n != 2)
            || session.is_some_and(|(mode, min, elapsed)| {
                mode > 4 || !(1..=720).contains(&min) || !(0..=31536000000000).contains(&elapsed)
            })
            || history.iter().any(|(_, min)| !(1..=720).contains(min))
        {
            return Err(invalid());
        }
        Ok(Self {
            tasks,
            note,
            notes,
            history,
            session,
        })
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tasks: Vec<_> = self
            .tasks
            .iter()
            .map(|t| json!({"title":t.title,"due":t.due,"repeat":t.repeat,"done":t.done,"important":t.important}))
            .collect();
        let bytes = serde_json::to_vec_pretty(
            &json!({"schema":2,"tasks":tasks,"note":self.note,"notes":self.notes,"history":self.history,"session":self.session}),
        )?;
        Self::decode(&bytes)?;
        match fs::read(dir.join("planner.json")) {
            Ok(old) => {
                Self::decode(&old)?;
                if old == bytes {
                    return Ok(());
                }
                crate::storage::replace(dir, "planner.bak", &old)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if !dir.join("planner.bak").try_exists()? {
                    crate::storage::replace(dir, "planner.bak", &bytes)?;
                }
            }
            Err(e) => return Err(e),
        }
        crate::storage::replace(dir, "planner.json", &bytes)
    }
    pub fn restore(dir: &Path) -> io::Result<()> {
        let backup = fs::read(dir.join("planner.bak"))?;
        Self::decode(&backup)?;
        let file = dir.join("planner.json");
        match fs::read(file) {
            Ok(old) => crate::storage::replace(
                dir,
                &format!("planner.before-{}", gtk::glib::real_time()),
                &old,
            )?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        crate::storage::replace(dir, "planner.json", &backup)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_input() {
        let now = DateTime::from_local(2026, 12, 31, 23, 50, 0.).unwrap();
        assert_eq!(deadline("00:05", &now), Ok(Some(now.to_unix() + 900)));
        assert_eq!(deadline("2027-01-01 00:05", &now), deadline("+15", &now));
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
    fn legacy_and_undo() {
        let mut data = Data::decode(br#"{"tasks":[{"title":"Demo"}],"note":"A"}"#).unwrap();
        let task = data.tasks.remove(0);
        data.restore_task(0, task);
        assert_eq!(data.tasks[0].title, "Demo");
        assert_eq!(data.note, "A");
        assert!(data.notes.is_empty());
        assert!(Data::decode(br#"{"schema":3,"tasks":[],"note":"A"}"#).is_err());
    }
    #[test]
    fn persistence() {
        let dir = std::env::temp_dir().join(format!("planner-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let data = Data {
            note: "Satu\nDua".into(),
            notes: vec!["Dua".into()],
            history: vec![],
            session: None,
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
        Data::default().save(&dir).unwrap();
        fs::write(&file, "{").unwrap();
        assert!(data.save(&dir).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{");
        Data::restore(&dir).unwrap();
        assert_eq!(Data::load(&dir).unwrap().note, data.note);
        fs::write(&file, "{").unwrap();
        assert!(Data::load(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn shutdown_flushes_note_and_reports_failure() {
    let dir = std::env::temp_dir().join(format!("lunette-flush-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.clone();
    let q = crate::storage::Queue::new(move |d: &Data| d.save(&path));
    let d = Data {
        note: "Pending".into(),
        ..Default::default()
    };
    drop(q.submit(d.clone()));
    assert!(q.drain());
    assert_eq!(Data::load(&dir).unwrap().note, d.note);
    fs::write(
        dir.join("planner.json"),
        br#"{"tasks":[{"title":"X","due":"bad"}],"note":""}"#,
    )
    .unwrap();
    drop(q.submit(d));
    assert!(!q.drain());
    assert!(!q.retry_failed());
    assert!(Data::load(&dir).is_err());
    fs::remove_dir_all(dir).unwrap();
}
