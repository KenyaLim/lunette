use std::{fs, path::Path};
type Sample = (u64, u64);
fn parse_cpu(text: &str) -> Option<Sample> {
    let mut fields = text.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    // Guest counters are already included in user and nice.
    let values: Vec<u64> = fields
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let idle = values.get(3)?.checked_add(*values.get(4).unwrap_or(&0))?;
    Some((values.into_iter().try_fold(0u64, u64::checked_add)?, idle))
}
fn percent(total: u64, idle: u64) -> Option<u64> {
    if total == 0 || idle > total {
        return None;
    }
    Some((((total - idle) as u128 * 100 + total as u128 / 2) / total as u128) as u64)
}
fn delta(a: Option<Sample>, b: Option<Sample>) -> Option<u64> {
    let (total, idle) = a?;
    let (t, i) = b?;
    percent(t.checked_sub(total)?, i.checked_sub(idle)?)
}
fn memory(text: &str) -> Option<u64> {
    let read = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    };
    percent(read("MemTotal:")?, read("MemAvailable:")?)
}
fn capacity(kind: &str, value: &str) -> Option<u64> {
    if kind.trim() != "Battery" {
        return None;
    }
    value.trim().parse().ok().filter(|v| *v <= 100)
}
pub fn power() -> (Option<u64>, bool) {
    battery(Path::new("/sys/class/power_supply")).unwrap_or_default()
}
fn battery(root: &Path) -> Option<(Option<u64>, bool)> {
    fs::read_dir(root).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        let value = capacity(
            &fs::read_to_string(path.join("type")).ok()?,
            &fs::read_to_string(path.join("capacity")).ok()?,
        )?;
        let charging =
            fs::read_to_string(path.join("status")).is_ok_and(|s| s.trim() == "Charging");
        Some((Some(value), charging))
    })
}
pub fn read(previous: &mut Option<Sample>) -> (String, String, String) {
    let current = fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|s| parse_cpu(&s));
    let cpu = delta(*previous, current);
    *previous = current;
    let ram = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| memory(&s));
    let (bat, charging) = power();
    let show = |v: Option<u64>| v.map(|x| format!("{x}%")).unwrap_or_else(|| "—".into());
    (
        format!("CPU  {}", show(cpu)),
        format!("RAM  {}", show(ram)),
        format!(
            "{}  {}",
            if charging { "Mengisi" } else { "Baterai" },
            show(bat)
        ),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu() {
        let a = parse_cpu("cpu 10 0 20 60 10 0 0 0 10 0");
        assert_eq!(a, Some((100, 70)));
        assert_eq!(delta(a, Some((200, 90))), Some(80));
        assert_eq!(delta(a, a), None);
        assert_eq!(delta(None, a), None);
    }
    #[test]
    fn ram() {
        assert_eq!(memory("MemTotal: 100 kB\nMemAvailable: 30 kB"), Some(70));
        assert_eq!(memory("MemTotal: abc"), None);
    }
    #[test]
    fn battery_range() {
        assert_eq!(capacity("Battery", "0"), Some(0));
        assert_eq!(capacity("Battery", "120"), None);
        assert_eq!(capacity("AC", "60"), None);
    }
}
