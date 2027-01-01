//! `heel key`

use super::super::logic::key::{No, Wrong};
use super::{Unwritten, RELOAD};

pub const NO_HERDR: &str = "heel: herdr isn't installed";
pub const NO: &str = "No key. For one later: heel key --write";

pub fn wrong(wrong: &Wrong) -> String {
    match wrong {
        Wrong::TooMany(word) => format!("heel: key takes one flag, not also {word}. See: heel help key"),
        Wrong::Unknown(word) => format!("heel: key doesn't know {word}. See: heel help key"),
    }
}

pub fn question(key: &str, path: &str) -> String {
    format!(
        "A key for it, in herdr? {key} opens the coordinator of the project you're in.\nThat adds a few lines to {path}. [Y/n] "
    )
}

pub fn is_there(path: &str) -> String {
    format!("There is a key for it already, in {path}")
}

pub fn is_not_there(path: &str) -> String {
    format!("There is no key for it in {path}")
}

fn why(no: &No, key: &str, path: &str) -> String {
    match no {
        No::Cant(cant) => super::cant(path, *cant),
        No::Taken => format!("{key} does something else in your herdr already"),
        No::Refused(why) => format!("herdr doesn't accept {path} with it. It says: {why}"),
        No::Untried(why) => format!("it couldn't be tried out: {why}"),
    }
}

pub fn no(no: &No, key: &str, path: &str, lines: &str) -> String {
    format!(
        "{}, so nothing was changed.\n\nTo have it, put this in {path} by hand, with a key of your choice:\n\n{lines}\n\nThen run: {RELOAD}",
        why(no, key, path)
    )
}

pub fn would_add(key: &str, path: &str, lines: &str) -> String {
    format!(
        "{key} would open the coordinator of the project you're in. This would go at the end of {path}:\n\n{lines}\n\n\
         Nothing is changed yet. To add it, run in a terminal: heel key --write"
    )
}

fn and_kept(kept: Option<&str>) -> String {
    kept.map_or_else(String::new, |kept| format!(", and kept the old one as {kept}"))
}

/// `is_read`: whether each herdr that runs has read it by now.
pub fn added(key: &str, path: &str, kept: Option<&str>, is_read: bool) -> String {
    let press = if is_read { format!("In herdr, press {key}") } else { format!("{}\nThen press {key}", not_read()) };
    format!("Added it to {path}{}. {press}", and_kept(kept))
}

pub fn removed(path: &str, kept: Option<&str>, is_read: bool) -> String {
    let still = if is_read { String::new() } else { format!(". {}", not_read()) };
    format!("Took the key out of {path}{}{still}", and_kept(kept))
}

/// What the user does then, as herdr goes by its old config until it has read that.
pub fn not_read() -> String {
    format!("But herdr hasn't taken that yet. In each of its sessions, run: {RELOAD}")
}

pub fn cant_write(path: &str, unwritten: &Unwritten) -> String {
    format!("heel: {}", super::unwritten(path, unwritten))
}

/// `cant` is why, where it can't be changed at all.
pub fn why_it_stays(path: &str, cant: Option<super::Cant>) -> String {
    cant.map_or_else(|| format!("the key in {path} isn't as Heel wrote it"), |cant| super::cant(path, cant))
}

pub fn stays(why: &str) -> String {
    format!("heel: {why}, so it stays as it is. Take it out by hand")
}

pub fn no_plugin(folder: &str) -> String {
    format!("\n\nherdr doesn't have the plugin yet that the key needs. To add it: herdr plugin link {folder}")
}
