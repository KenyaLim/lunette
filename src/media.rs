use std::process::Command;
pub const ACTIONS: [&str; 3] = ["previous", "play-pause", "next"];
pub fn run(args: &[&str]) -> Option<String> {
    static PLAYER: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    let executable = PLAYER
        .get_or_init(|| gtk::glib::find_program_in_path("playerctl"))
        .as_ref()?;
    let output = Command::new("timeout")
        .args(["-k", "1", "2"])
        .arg(executable)
        .args(args)
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .replace('\0', "")
    })
}
fn display(text: Option<String>) -> String {
    text.filter(|s| !s.is_empty())
        .map(|s| s.replace('\t', " — "))
        .unwrap_or_else(|| "Media tidak tersedia".into())
}
pub fn title() -> String {
    display(run(&["metadata", "--format", "{{artist}}\t{{title}}"]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn track() {
        assert_eq!(display(None), "Media tidak tersedia");
        assert_eq!(display(Some("Artist\tTitle".into())), "Artist — Title");
    }
}
