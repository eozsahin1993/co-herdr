//! What is asked for it: the file, herdr for who is busy, the project's settings, and the agent's own record of what it was told.

use super::logic::{busy, is_over, Seen, State, Waits};
use crate::agents;
use crate::ask::lock::runs;
use crate::ask::{git, herdr, queue, Result};
use crate::settings::data::editor::Editor;
use crate::settings::data::place;
use crate::settings::logic::catalog::{limit, Key};
use crate::settings::logic::in_force::Project;
use crate::shared::agent::Agent;
use crate::shared::queue::Entry;
use std::collections::BTreeSet;
use std::fs;

/// The repository that this runs in.
pub struct Place {
    /// Its git folder.
    common: String,
    /// What it's called, as its settings are.
    name: String,
}

impl Place {
    pub fn here() -> Result<Self> {
        let common = String::from_utf8_lossy(&git::common()?).into_owned();
        let name = common.rsplit('/').nth(1).unwrap_or_default().to_owned();
        Ok(Place { common, name })
    }

    /// What is set there. If that can't be read, it says why.
    fn setting(&self, key: Key) -> std::result::Result<String, String> {
        Editor::new(place::Place::here(), &Project::named(&self.name)).settings().now(key)
    }

    /// Where a topic has its worktree, or will have it.
    fn worktree(&self, entry: &Entry) -> String {
        let folder = crate::home().join(".herdr/worktrees").join(&self.name).join(entry.name());
        folder.to_string_lossy().into_owned()
    }

    /// Whether it's there, and this repository's. One in a folder of the same name has its own in the same place.
    pub fn has_worktree(&self, entry: &Entry) -> bool {
        let common = git::run(&["-C", &self.worktree(entry), "rev-parse", "--path-format=absolute", "--git-common-dir"]);
        common.is_ok_and(|common| common.trim_end_matches('\n') == self.common)
    }

    /// The agents in the worktrees of its topics. herdr's names count for all projects, and another one can have a topic of the same
    /// name.
    fn agents(&self) -> Result<Vec<Agent>> {
        let spaces = herdr::spaces()?;
        let ours: Vec<_> = spaces.iter().filter(|space| space.is_topic(Some(&self.common))).map(|space| &space.id).collect();
        Ok(herdr::agents()?.into_iter().filter(|agent| agent.space.is_some() && ours.contains(&&agent.space)).collect())
    }

    /// Whether its lead was given that brief, by the agent's own record: for a start that was killed right after the sending, and for a
    /// lead that got it in another way.
    fn was_told(&self, entry: &Entry, brief: &str) -> bool {
        let kind = self.setting(Key::Agent).ok();
        agents::seen(kind.as_deref()).was_told(&self.worktree(entry), entry.at.unwrap_or_default(), brief)
    }
}

/// Whether anything is queued.
pub fn is_there() -> bool {
    queue::file().is_some_and(|file| fs::metadata(file).is_ok_and(|about| about.len() > 0))
}

/// The names of those that another process starts right now.
fn starting(entries: &[Entry]) -> BTreeSet<String> {
    entries.iter().filter(|entry| entry.by.as_deref().is_some_and(runs)).map(Entry::name).collect()
}

/// Takes off those whose lead has the brief, though the start that sent it was killed.
pub fn tidy(place: &Place) -> Result<()> {
    queue::change(|all| {
        let Ok(agents) = place.agents() else { return };
        let starting = starting(all);
        all.retain(|entry| {
            let works = || agents.iter().any(|agent| agent.is_working() && agent.name.as_ref() == Some(&entry.name()));
            let is_over = || is_over(entry, |brief| place.was_told(entry, brief), || works() || has_commits(entry));
            starting.contains(&entry.name()) || !is_over()
        });
    })
}

/// Whether something was committed on its branch.
fn has_commits(entry: &Entry) -> bool {
    let branch = format!("refs/heads/{}", entry.branch.as_deref().unwrap_or_default());
    let log = git::run(&["reflog", "show", "--format=%gs", &branch, "--"]).unwrap_or_default();
    log.lines().any(|line| line.starts_with("commit"))
}

pub fn look(place: &Place) -> std::result::Result<Seen, String> {
    let entries = queue::read().map_err(|failed| failed.to_string())?;
    let starting = starting(&entries);
    let agents = place.agents().map_err(|failed| failed.to_string())?;
    let max = place.setting(Key::Workers).map_err(|why| {
        eprintln!("settings.sh: {why}");
        format!("can't read Workers in the settings of {}", place.name)
    })?;
    let places = limit(&max).map(|max| (max, busy(&agents, &starting)));
    let waits = entries.into_iter().filter(|entry| entry.branch.is_some()).map(|entry| {
        let its = || agents.iter().find(|agent| agent.name.as_ref() == Some(&entry.name()));
        let state = if starting.contains(&entry.name()) { State::Starting } else { State::of(its()) };
        Waits { entry, state }
    });
    Ok(Seen { waits: waits.collect(), places })
}
