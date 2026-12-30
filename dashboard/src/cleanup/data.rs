//! Where /heel cleanup is typed, and what waits there until the turn is over.

use crate::ask::beside::outlives;
use crate::ask::git::At;
use crate::ask::{enter, herdr, set, Result};
use crate::repo::Repo;
use crate::shared::agent::Agent;
use crate::shared::topic::Space;
use crate::{clone, state};
use std::time::Duration;

/// herdr's id of this workspace, if this runs in one.
pub fn space_id() -> Option<String> {
    herdr::space().filter(|_| herdr::is_there())
}

pub fn is_workers() -> bool {
    herdr::is_workers()
}

pub fn pane() -> Option<String> {
    herdr::pane()
}

pub fn space(id: &str) -> Result<Option<Space>> {
    Ok(herdr::spaces()?.into_iter().find(|space| space.id.as_deref() == Some(id)))
}

pub fn agents() -> Result<Vec<Agent>> {
    herdr::agents()
}

pub fn branch(path: &str) -> Result<Option<String>> {
    At(path).branch()
}

/// From here on, this program is in that folder.
pub fn goes_to(folder: &str) -> Result<()> {
    enter(folder)
}

/// The repository, from here on in its main checkout: a topic's own folder goes, and sweep.sh leaves the one that it runs in alone.
pub fn goes_to_main() -> Result<Repo> {
    let repo = Repo::here()?;
    enter(repo.checkout())?;
    Ok(repo)
}

/// Leaves the rest to a process of its own, which outlives this session.
pub fn goes_on(repo: &Repo, words: &[&str]) -> Result<()> {
    let script = clone().join("skills/heel/cleanup.sh");
    let log = state().join(format!("{}.sweep.log", repo.name));
    outlives(&log, &script.to_string_lossy(), words).map(drop)
}

/// How long it waits between two looks at the lead.
pub fn tick() -> Duration {
    let said = set("CLEANUP_TICK").and_then(|tick| tick.parse().ok()).filter(|tick| (0.01..60.0).contains(tick));
    Duration::from_secs_f64(said.unwrap_or(1.0))
}

pub fn notify(title: &str, text: &str) {
    let _ = herdr::notify(title, text);
}
