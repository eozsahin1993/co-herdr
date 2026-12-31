//! What is ours of what an install finds, and what of it is gone.

use crate::settings::logic::lines;

/// The theme that all the fixed colors became.
pub const THEME: &str = "heel-theme.json";
const FIXED: [&str; 4] = ["heel-blue", "heel-teal", "heel-purple", "heel-amber"];

#[derive(Debug, Default, PartialEq)]
pub struct Call {
    pub dry: bool,
    pub stays_on_main: bool,
}

/// None for words that it doesn't know.
pub fn call(words: &[&str]) -> Option<Call> {
    let mut call = Call::default();
    for word in words {
        match *word {
            "--dry-run" => call.dry = true,
            "--main" => call.stays_on_main = true,
            _ => return None,
        }
    }
    Some(call)
}

/// Whether that path came here with a stand-in for something that isn't UTF-8. A link to it would lead nowhere.
pub fn is_odd(path: &str) -> bool {
    lines::bytes(path) != path.as_bytes()
}

/// What is at a path.
#[derive(Debug, Default)]
pub struct At {
    /// It's a link to that.
    pub leads_to: Option<String>,
    /// Something is there. Not with a link that leads nowhere.
    pub is_there: bool,
}

/// What an install finds in the place of one of its links.
#[derive(Debug, PartialEq)]
pub enum Found<'a> {
    Nothing,
    Ours,
    /// Ours too, but the clone was renamed or moved, so it leads nowhere now: there.
    OursFromBefore(&'a str),
    Theirs,
}

/// `name` is what the clone has for it, at `from`. By another path it's still the same, as when the clone is reached through a link.
pub fn found<'a>(at: &'a At, from: &str, name: &str, is_same: bool) -> Found<'a> {
    match &at.leads_to {
        Some(to) if to == from || is_same => Found::Ours,
        Some(to) if !at.is_there && to.ends_with(&format!("/{name}")) => Found::OursFromBefore(to),
        None if !at.is_there => Found::Nothing,
        _ => Found::Theirs,
    }
}

/// Whether a link that leads nowhere was one of ours, and what it led to is gone from Heel. `folder` is bin, skills or themes. `was` is
/// where the clone was at the last install, "" if there was none: `is_here` says whether it has that now, in its new place.
pub fn is_gone(leads_to: &str, folder: &str, here: &str, was: &str, is_here: impl Fn(&str) -> bool) -> bool {
    let is_in = |clone: &str| leads_to.starts_with(&format!("{clone}/{folder}/"));
    is_in(here) || !was.is_empty() && is_in(was) && !is_here(leads_to.rsplit('/').next().unwrap_or_default())
}

/// Whether that's our link to one of the fixed colors. `has_role`: whether that folder is a clone of Heel.
pub fn is_gone_theme(name: &str, at: &At, has_role: impl Fn(&str) -> bool) -> bool {
    let Some(to) = &at.leads_to else { return false };
    let is_ours = || {
        let clone = to.strip_suffix(&format!("/themes/{name}.json"));
        clone.is_some_and(|clone| !at.is_there || has_role(clone))
    };
    FIXED.contains(&name.strip_suffix("-light").unwrap_or(name)) && (to == THEME || is_ours())
}

/// Whether one of these texts names that theme, as Claude Code's settings do. In doubt it's so, as when they couldn't be read.
pub fn may_be_used(theme: &str, texts: Option<&[String]>) -> bool {
    let is_in = |text: &String| {
        text.split("custom:").skip(1).any(|rest| {
            let name = rest.find(|c: char| !c.is_ascii_lowercase() && c != '-').map_or(rest, |end| &rest[..end]);
            name == theme
        })
    };
    texts.is_none_or(|texts| texts.iter().any(is_in))
}

/// The settings file that a lead or a worker was started with, in the command of a process.
pub fn settings_file(command: &str) -> Option<&str> {
    const FLAG: &str = " --settings ";
    const ENDS: &str = ".settings.json";
    let file = |(at, _): (usize, &str)| {
        let rest = &command[at + FLAG.len()..];
        rest.starts_with('/').then(|| rest.rfind(ENDS).map(|end| &rest[..end + ENDS.len()]))?
    };
    command.rmatch_indices(FLAG).find_map(file)
}

/// What a machine should have, and this one hasn't.
#[derive(Debug, PartialEq)]
pub enum Lack {
    Tool(&'static str),
    Stack,
    Login,
    /// herdr's hook in Claude Code.
    Hook,
    /// Each session of Claude Code gets Remote Control, by the user's settings in that file.
    OnlySomeRemote(String),
    OnPath,
}
