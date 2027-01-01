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
    format!("heel: couldn't ask herdr whether a coordinator runs, so nothing was changed: {why}. Run this again")
}

fn why(theirs: &Theirs) -> String {
    match theirs {
        Theirs::MadeByThem => "you made it yourself".to_owned(),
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
        "  - the command heel, its skills for Claude Code, and its other links\n",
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

pub fn look_stays(config: &str) -> String {
    format!(
        "Heel's look is still in {config}, and herdr goes on running \"heel bar\" for it. Take it out by hand: the lines from \
         \"# Heel: names only\" to \"panel_bg\". Then run: herdr server reload-config"
    )
}

pub fn plugin_stays(id: &str) -> String {
    format!("herdr still has the plugin. To take it away: herdr plugin uninstall {id}")
}

pub fn cant_remove(file: &str, why: &impl Display) -> String {
    format!("heel: couldn't take away {file}: {why}")
}

/// Where Heel itself is now.
pub enum Itself<'a> {
    Gone,
    Stays(&'a Theirs),
    /// As it has to finish this.
    Waits,
    /// Only a rest of it, in that folder.
    Rest(String),
}

/// What is left. `clone` and `kept` are where they are. `finishes`: the command that goes on with it, if something couldn't be taken away.
pub fn done(settings: &str, clone: &str, itself: &Itself, kept: &[String], finishes: Option<&str>) -> String {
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
        Itself::Stays(theirs) => format!("  - Heel itself, in {clone}, as {}\n", why(theirs)),
        Itself::Waits => format!("  - Heel itself, in {clone}, to finish this with\n"),
        Itself::Rest(folder) => format!("  - a rest of Heel itself, which you can delete: {folder}\n"),
    };
    let mut yours = String::new();
    if !kept.is_empty() {
        yours += "  - yours, moved out of the way when it was installed. You can give them their names back:\n";
        yours.extend(kept.iter().map(|file| format!("      {file}\n")));
    }
    format!(
        "{begins}Still there:\n  - your settings, rules and lists: {settings}\n{itself}{yours}  - herdr, Claude Code and \
         the other tools, herdr's hook and skill in Claude Code, and ~/.local/bin on your PATH"
    )
}
