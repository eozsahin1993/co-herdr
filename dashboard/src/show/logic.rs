//! What a call wants, and which folder it's about.

use crate::layout::logic::Screen;
use crate::shared::coordinator::Coordinator;

/// The report or the usage.
#[derive(Debug, PartialEq)]
pub struct Call {
    pub screen: Screen,
    /// It's about a folder without a repository.
    pub no_repo: bool,
    /// One frame, and it ends.
    pub once: bool,
    /// A list, for Claude.
    pub chat: bool,
}

#[derive(Debug, PartialEq)]
pub enum Wrong {
    Unknown(String),
    /// All of them.
    Together(String),
}

pub fn call(screen: Screen, flags: &[&str]) -> Result<Call, Wrong> {
    let has = |flag| flags.contains(&flag);
    let (no_repo, once, chat) = (has("--no-repo"), has("--once"), has("--chat"));
    if let Some(flag) = flags.iter().find(|flag| !["--no-repo", "--once", "--chat"].contains(flag)) {
        return Err(Wrong::Unknown((*flag).to_owned()));
    }
    let is_twice = flags.len() > [no_repo, once, chat].into_iter().filter(|is_there| *is_there).count();
    if is_twice || chat && flags.len() > 1 {
        return Err(Wrong::Together(flags.join(" ")));
    }
    Ok(Call { screen, no_repo, once, chat })
}

/// Whether it's about a folder without a repository, or None if there is nothing to report on here. With `ours`, the coordinator whose
/// workspace this is: its report is about the agents beside it, also if its git is something else, like a notes vault's backup.
pub fn is_without(screen: Screen, ours: Option<&Coordinator>, here: &str, in_repo: bool) -> Option<bool> {
    let is_in = |folder: &str| here.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    if ours.is_some_and(|ours| ours.no_repo && is_in(&ours.folder)) {
        return Some(true);
    }
    (in_repo || screen != Screen::Report).then_some(!in_repo)
}

/// What it runs.
pub fn needs(screen: Screen) -> &'static [&'static str] {
    if screen == Screen::Report {
        &["herdr", "git"]
    } else {
        &["git"]
    }
}
