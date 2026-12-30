//! The Claude Code theme that has the user's messages in the colors of herdr's theme: its file. The colors are from ui/theme.rs.
//! It's part of the panes' program in dashboard/.

use crate::ui::theme::{hex, is_light, message_colors, Palette};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::{fs, io};

/// What it's called inside. By it, a file of ours is told from one of the user's.
const NAME: &str = "Heel, as herdr's theme";

fn theme(p: &Palette) -> String {
    let (accent, message, hover) = message_colors(p);
    let theme = json!({
        "name": NAME,
        "base": if is_light(p.ink) { "light" } else { "dark" },
        "overrides": {
            "claude": hex(accent),
            "briefLabelYou": hex(accent),
            "userMessageBackground": hex(message),
            "userMessageBackgroundHover": hex(hover),
        },
    });
    format!("{theme:#}\n")
}

/// The theme file that Claude Code sessions started with `Message color: theme` have. A session that
/// runs takes a change of it within seconds.
fn file() -> PathBuf {
    crate::home().join(".claude/themes/heel-theme.json")
}

/// Whether Claude Code can read one there, ours or not.
pub fn is_there() -> bool {
    fs::File::open(file()).is_ok()
}

fn is_ours(file: &Path) -> bool {
    let theme = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
    theme.is_some_and(|theme| theme["name"] == NAME)
}

/// Keep a file of the user's that has the same name, never over an earlier one.
fn set_aside(file: &Path) -> io::Result<()> {
    let mut kept = file.with_extension("json.before-heel");
    let mut n = 1;
    while kept.symlink_metadata().is_ok() {
        n += 1;
        kept = file.with_extension(format!("json.before-heel.{n}"));
    }
    fs::rename(file, kept)
}

/// For agents/claude.sh: writes that file, in these colors, unless it's as it should be.
pub fn write(p: &Palette) -> io::Result<()> {
    put(&theme(p))
}

fn put(theme: &str) -> io::Result<()> {
    // Several sessions can start at once, each in a thread.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let file = file();
    if fs::read_to_string(&file).is_ok_and(|before| before == theme) {
        return Ok(());
    }
    if file.symlink_metadata().is_ok() && !is_ours(&file) {
        set_aside(&file)?;
    }
    fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
    // Into its place at once, as Claude Code may read it meanwhile.
    let new = file.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, theme).and_then(|()| fs::rename(&new, &file)).inspect_err(|_| drop(fs::remove_file(&new)))
}

/// The same for a pane, after herdr's theme or the terminal changed: only if some session has used the
/// file, and not one of the user's. It can't tell whether one still does, so it goes on after
/// `Message color` is off, for the sessions that are open.
pub fn keep(p: &Palette) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let theme = theme(p);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    // Only what is news to this pane: one that hasn't heard yet of a change would undo another's.
    if *last != theme && is_ours(&file()) && put(&theme).is_ok() {
        *last = theme;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{OWN, WHITE};

    #[test]
    fn claudes_theme_is_light_or_dark_as_herdrs_is() {
        let of = |ink| theme(&Palette { ink, blue: (129, 161, 193), ..OWN });
        assert!(of(OWN.ink).contains(r#""base": "dark""#) && of(WHITE).contains(r#""base": "light""#));
        assert!(of(OWN.ink).contains(r##""claude": "#81a1c1""##));
    }
}
