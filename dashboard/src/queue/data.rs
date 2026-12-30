//! What is asked for it: the file, herdr for who is busy, the project's settings, and the agent's own record of what it was told.

use super::logic::{busy, is_over, Seen, State, Waits};
use crate::ask::lock::runs;
use crate::ask::{git, queue, Result};
use crate::repo::Repo;
use crate::shared::queue::Entry;
use std::collections::BTreeSet;
use std::fs;

/// Whether anything is queued.
pub fn is_there() -> bool {
    queue::file().is_some_and(|file| fs::metadata(file).is_ok_and(|about| about.len() > 0))
}

/// The names of those that another process starts right now.
pub fn starting(entries: &[Entry]) -> BTreeSet<String> {
    entries.iter().filter(|entry| entry.by.as_deref().is_some_and(runs)).map(Entry::name).collect()
}

/// Whether its lead was given that brief, by the agent's own record: for a start that was killed right after the sending, and for a
/// lead that got it in another way.
fn was_told(repo: &Repo, entry: &Entry, brief: &str) -> bool {
    repo.seen_agent().was_told(&repo.worktree(&entry.name()), entry.at.unwrap_or_default(), brief)
}

/// Takes off those whose lead has the brief, though the start that sent it was killed, and the workers whose start was.
pub fn tidy(repo: &Repo) -> Result<()> {
    queue::change(|all| tidy_up(repo, all))
}

/// The same within another change of them.
pub fn tidy_up(repo: &Repo, all: &mut Vec<Entry>) {
    all.retain(|entry| entry.worker.is_none() || entry.by.as_deref().is_some_and(runs));
    if all.is_empty() {
        return;
    }
    let Ok(agents) = repo.agents() else { return };
    let starting = starting(all);
    all.retain(|entry| {
        let works = || agents.iter().any(|agent| agent.is_working() && agent.name.as_ref() == Some(&entry.name()));
        let is_over = || is_over(entry, |brief| was_told(repo, entry, brief), || works() || has_commits(entry));
        starting.contains(&entry.name()) || !is_over()
    });
}

/// Whether something was committed on its branch.
fn has_commits(entry: &Entry) -> bool {
    let branch = format!("refs/heads/{}", entry.branch.as_deref().unwrap_or_default());
    let log = git::run(&["reflog", "show", "--format=%gs", &branch, "--"]).unwrap_or_default();
    log.lines().any(|line| line.starts_with("commit"))
}

pub fn look(repo: &Repo) -> std::result::Result<Seen, String> {
    let entries = queue::read().map_err(|failed| failed.to_string())?;
    let starting = starting(&entries);
    let agents = repo.agents().map_err(|failed| failed.to_string())?;
    let places = repo.limit()?.map(|max| (max, busy(&agents, &starting)));
    let waits = entries.into_iter().filter(|entry| entry.branch.is_some()).map(|entry| {
        let its = || agents.iter().find(|agent| agent.name.as_ref() == Some(&entry.name()));
        let state = if starting.contains(&entry.name()) { State::Starting } else { State::of(its()) };
        Waits { entry, state }
    });
    Ok(Seen { waits: waits.collect(), places })
}
