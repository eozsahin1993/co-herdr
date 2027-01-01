//! What `heel uninstall` says.

use super::logic::Theirs;
use std::fmt::Display;

pub fn wrong(word: &str) -> String {
    format!("heel: uninstall doesn't know {word}. See: heel help uninstall")
}

pub fn still_run(names: &[String]) -> String {
    format!(
        "heel: these still run with it, so nothing was changed: {}. Merge or push what their leads have, end each with /exit, then \
         run this again",
        names.join(", ")
    )
}

pub fn cant_ask(why: &impl Display) -> String {
    format!(
        "heel: couldn't ask herdr whether a coordinator runs, so nothing was changed: {why}. Run this again once herdr answers, or is off \
         your PATH if you don't use it any more"
    )
}

/// `clone`: the one that this was called in. `other`: the one in use, and the command that takes that away.
pub fn is_another(clone: &str, other: &str, command: &str) -> String {
    format!(
        "heel: the Heel that is installed is the one in {other}, not this one in {clone}, so nothing was changed. To uninstall that \
         one: {command}"
    )
}

fn why(theirs: &Theirs) -> String {
    match theirs {
        Theirs::MadeByThem => "you made it yourself".to_owned(),
        Theirs::NoGit(why) => format!("git doesn't say what is in it: {why}"),
        Theirs::Files(None) => "it may have files of yours in it".to_owned(),
        Theirs::Files(Some(file)) => format!("it may have files of yours in it, such as {file}"),
        Theirs::Worktree => "there may be another worktree of it".to_owned(),
        Theirs::Unasked => "GitHub couldn't be asked now whether it has all that is in there".to_owned(),
        Theirs::Commits => "it may have a commit, a branch or a tag that GitHub doesn't have".to_owned(),
    }
}

/// What is there to take away.
pub struct There {
    pub plugin: bool,
    pub key: bool,
    pub look: bool,
    /// Ours, and not another one by that name.
    pub command: bool,
}

/// `clone`: where it is, and why it stays if it does.
pub fn takes_away(there: &There, clone: &str, stays: Option<&Theirs>) -> String {
    let its = |is_there: bool, what: &str| if is_there { format!("  - {what}\n") } else { String::new() };
    let itself = its(stays.is_none(), &format!("Heel itself, in {clone}"));
    let stays = stays.map_or_else(String::new, |theirs| format!("Heel itself stays in {clone}, as {}.\n", why(theirs)));
    [
        "This takes away:\n",
        &its(there.plugin, "the plugin in herdr"),
        &its(there.key, "the key in herdr's config"),
        &its(there.look, "Heel's look in herdr's config"),
        if there.command { "  - the command heel, its skills" } else { "  - Heel's skills" },
        " for Claude Code, and its other links\n",
        &itself,
        &stays,
        "Your settings stay, and so do your projects, with every branch and worktree in them.",
    ]
    .concat()
}

pub const QUESTION: &str = "Go ahead? [y/N] ";
pub const NOBODY: &str =
    "heel: there is no terminal to ask you in, so nothing was changed. To go ahead without being asked: heel uninstall --yes";
pub const NOTHING: &str = "Nothing was changed.";

pub fn key_stays(why: &str) -> String {
    format!("heel: {why}.\nSo the key isn't taken out of herdr's config: do that by hand")
}

/// `lines`: what is left of it. `has_bar`: whether the one that herdr runs is among them.
pub fn look_stays(config: &str, lines: &[String], has_bar: bool) -> String {
    let runs = if has_bar { ", and herdr goes on running \"heel bar\" for it" } else { "" };
    let is_at = |line: Option<&String>, begins: &str| line.is_some_and(|line| line.starts_with(begins));
    if is_at(lines.first(), "# Heel: names only") && is_at(lines.last(), "panel_bg") {
        return format!(
            "Heel's look is still in {config}{runs}. Take it out by hand: the lines from \"# Heel: names only\" to \"panel_bg\". \
             Then run: herdr server reload-config"
        );
    }
    format!(
        "A part of Heel's look is still in {config}{runs}. Take these lines out by hand, but for those that are your own:\n  {}\n\
         Then run: herdr server reload-config",
        lines.join("\n  ")
    )
}

pub fn cant_ask_for_plugin(why: &impl Display) -> String {
    format!("heel: couldn't ask herdr whether it has the plugin: {why}")
}

pub fn cant_remove(file: &str, why: &impl Display) -> String {
    format!("heel: couldn't take away {file}: {why}")
}

pub fn cant_look_into(folder: &str, why: &impl Display) -> String {
    format!("heel: couldn't look into {folder} for links to Heel: {why}")
}

pub fn cant_look_for_copies(config: &str, why: &impl Display) -> String {
    format!("heel: couldn't look for copies of {config}, named {config}.before-heel: {why}")
}

pub fn cant_look_at_config(file: &str, why: &str) -> String {
    format!("heel: couldn't look into {file} for Heel's key and look: {why}")
}

/// Not even what is in herdr: an update would add that again.
pub fn is_taken(clone: &str) -> String {
    format!("heel: a heel update, or another heel uninstall, is at work on {clone}, so nothing was changed. Once it's done, run this again")
}

/// Its last words if it's stopped on the way. A line of its own, behind the ^C of the terminal.
pub fn stopped(command: &str) -> String {
    format!("\nheel: stopped halfway, so a part of Heel may be gone. This finishes it: {command}\n")
}

// --- What is left in herdr ---

pub const KEY: &str = "the key in herdr's config: see above";
pub const LOOK: &str = "Heel's look in herdr's config, or a part of it: see above";

pub fn plugin_stays(id: &str) -> String {
    format!("the plugin in herdr. To take it away: herdr plugin uninstall {id}")
}

pub fn plugin_may_stay(id: &str) -> String {
    format!("maybe the plugin in herdr. To take it away: herdr plugin uninstall {id}")
}

// --- At the end ---

/// Where Heel itself is now.
pub enum Itself<'a> {
    Gone,
    /// With the command that takes it away later.
    Stays(&'a Theirs, String),
    /// As it has to finish this.
    Waits,
    /// Only a rest of it, in that folder.
    Rest(String),
}

/// Each file and folder is where it is.
pub struct Left<'a> {
    pub settings: &'a str,
    /// What scripts remember, if there is a folder for it.
    pub state: Option<&'a String>,
    pub clone: &'a str,
    pub itself: &'a Itself<'a>,
    /// What couldn't be taken out of herdr.
    pub in_herdr: &'a [String],
    /// herdr's config, if that has its welcome screen off.
    pub without_welcome: Option<&'a String>,
    /// herdr's config from before each change.
    pub copies: &'a [String],
    /// Whether all of Heel's went out of that config, or there was nothing. Else one of those may be needed, or be all there is of it.
    pub is_out: bool,
    /// What an install moved out of its way.
    pub kept: &'a [String],
    /// Links as Heel makes them that lead nowhere.
    pub lost: &'a [String],
}

/// `finishes`: the command that goes on with it, if something couldn't be taken away.
pub fn done(left: &Left, finishes: Option<&str>) -> String {
    let Left { settings, state, clone, itself, in_herdr, without_welcome, copies, is_out, kept, lost } = left;
    let begins = match (finishes, itself) {
        (_, Itself::Rest(_)) => "Heel is uninstalled, but a rest of it couldn't be taken away. ".to_owned(),
        (None, _) => "Heel is uninstalled. ".to_owned(),
        (Some(command), _) => format!(
            "Heel isn't uninstalled yet: what couldn't be taken away is named above. Once that is put right, this finishes it:\n  \
             {command}\n"
        ),
    };
    let itself = match itself {
        Itself::Gone => String::new(),
        Itself::Stays(Theirs::MadeByThem, _) => format!("  - Heel itself, in {clone}, as {}\n", why(&Theirs::MadeByThem)),
        Itself::Stays(theirs, command) => {
            format!("  - Heel itself, in {clone}, as {}. Once that has changed, this takes it away: {command}\n", why(theirs))
        }
        Itself::Waits => format!("  - Heel itself, in {clone}, to finish this with\n"),
        Itself::Rest(folder) => format!("  - a rest of Heel itself, which you can delete: {folder}\n"),
    };
    let in_herdr: String = in_herdr.iter().map(|one| format!("  - {one}\n")).collect();
    let named = |files: &[String], what: &str| match files {
        [] => String::new(),
        files => format!("  - {what}:\n      {}\n", files.join("\n      ")),
    };
    let state = state.map_or_else(String::new, |folder| format!("  - what Heel remembers of your projects: {folder}\n"));
    let without_welcome = without_welcome
        .map_or_else(String::new, |config| format!("  - \"onboarding = false\" in {config}: herdr's welcome screen stays off\n"));
    let needless = if *is_out { ". You can delete them" } else { "" };
    let copies = named(copies, &format!("herdr's config as it was before each change of Heel's{needless}"));
    let yours = named(kept, "yours, moved out of the way when it was installed. You can give them their names back")
        + &named(lost, "links to a Heel that isn't there any more, as one that was moved. You can delete them");
    format!(
        "{begins}Still there:\n  - your settings, rules and lists: {settings}\n{state}{itself}{in_herdr}{without_welcome}{copies}{yours}  \
         - herdr, Claude Code and the other tools, herdr's hook and skill in Claude Code, and ~/.local/bin on your PATH"
    )
}
