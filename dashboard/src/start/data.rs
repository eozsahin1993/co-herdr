//! Where one is started, and with what: the repository and its settings, who is busy there, and what the agent says to that.

use super::logic::{Given, Model};
use crate::agents::{self, Agent, Runs, Topic};
use crate::ask::{git, queue, turns, Group, Result};
use crate::queue::data::starting;
use crate::queue::logic::busy;
use crate::repo::Repo;
use crate::settings::logic::catalog::{Key, Role, DEFAULT};
use crate::shared::{agent, turn};

type Said<T> = std::result::Result<T, String>;

pub struct Place {
    pub repo: Repo,
    /// The worktree that this runs in.
    pub folder: String,
}

/// How it's started, but for where.
pub struct Start {
    /// The project's `Permissions`.
    pub mode: String,
    pub args: Vec<String>,
}

impl Place {
    pub fn here() -> Result<Self> {
        let repo = Repo::here()?;
        let folder = git::run(&["rev-parse", "--show-toplevel"])?.trim_end_matches('\n').to_owned();
        Ok(Place { repo, folder })
    }

    /// What leads and workers run on here. If Heel doesn't work with that, why.
    pub fn agent(&self) -> Said<Said<&'static dyn Agent>> {
        let kind = self.repo.setting(Key::Agent)?;
        Ok(agents::of(if kind.is_empty() { DEFAULT } else { &kind }))
    }

    /// How many are busy, if that is as many as may be: with that.
    pub fn is_full(&self, agents: &[agent::Agent]) -> Said<Option<(usize, usize)>> {
        let Some(max) = self.repo.limit()? else { return Ok(None) };
        let queued = queue::read().map_err(|failed| failed.to_string())?;
        let busy = busy(agents, &starting(&queued));
        Ok((busy >= max).then_some((busy, max)))
    }

    /// What one is to run on: what was given, or else what the settings say. If one of them can't be a name, it's that one.
    pub fn model(&self, role: Role, given: Given) -> Said<Said<Model>> {
        let or_set = |given: Option<&str>, key| given.map_or_else(|| self.repo.setting(key), |given| Ok(given.to_owned()));
        let (model, effort) = (or_set(given.model, Key::Model(role))?, or_set(given.effort, Key::Effort(role))?);
        Ok(Model::of(&model, &effort))
    }

    /// With which words it's started there, in that folder. What its agent has to say about that is said.
    pub fn starts(&self, agent: &dyn Agent, name: &str, role: Role, its: &Model, folder: &str) -> Said<Start> {
        let mode = Some(self.repo.setting(Key::Permissions)?).filter(|mode| !mode.is_empty()).unwrap_or("auto".to_owned());
        let color = self.repo.setting(Key::MessageColor)?;
        let start = agent.starts(&Topic {
            role: if role == Role::Worker { turn::Role::Worker } else { turn::Role::Lead },
            mode: &mode,
            model: &its.model,
            effort: &its.effort,
            folder,
            color: &color,
            turns: Some(&turns::file(name, folder)),
        })?;
        start.notes.iter().for_each(|note| eprintln!("{note}"));
        Ok(Start { mode, args: start.args })
    }
}

/// Before anything is made: an agent may start all the same with an effort that it doesn't have, on its default and without a word.
/// What to know about them. If it can't run with them, why. One that doesn't answer is started all the same, and that is said.
pub fn check(agent: &dyn Agent, its: &Model) -> Said<String> {
    match agent.check(Group::Tied, &its.model, &its.effort) {
        Ok(Runs::Yes(note)) => Ok(note),
        Ok(Runs::No(why)) => Err(why),
        Err(failed) => Ok(failed.to_string()),
    }
}
