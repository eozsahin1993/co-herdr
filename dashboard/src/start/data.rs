//! Where one is started, and with what: the repository and its settings, who is busy there, and what the agent says to that.

use super::logic::{Given, Model};
use crate::agents::{self, Agent, Runs, Topic};
use crate::ask::{git, herdr, lock, queue, turns, Group, Result};
use crate::queue::data::{starting, tidy_up};
use crate::queue::logic::busy;
use crate::repo::Repo;
use crate::settings::logic::catalog::{Key, Role, DEFAULT};
use crate::shared::queue::Entry;
use crate::shared::topic::Space;
use crate::shared::turn;
use crate::time::now;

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

/// The place of a worker that is being started, by its name and this process. None without a limit.
pub struct Taken(Option<(String, String)>);

impl Drop for Taken {
    fn drop(&mut self) {
        let Some((name, me)) = &self.0 else { return };
        let is_it = |entry: &Entry| entry.worker.as_ref() == Some(name) && entry.by.as_ref() == Some(me);
        let _ = queue::change(|all| all.retain(|entry| !is_it(entry))); // else it counts until this process has ended
    }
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

    /// Takes a place for a worker of that name. It's counted as busy from here on, until what comes back is dropped, or this process is
    /// gone. If all are taken: how many are busy, and how many may be.
    pub fn takes_place(&self, name: &str, spaces: &[Space]) -> Said<std::result::Result<Taken, (usize, usize)>> {
        let Some(max) = self.repo.limit()? else { return Ok(Ok(Taken(None))) };
        let me = lock::me();
        let taken = queue::change_or_begin(|all| {
            tidy_up(&self.repo, all);
            let busy = busy(&self.repo.of_its(spaces, herdr::agents()?), &starting(all));
            if busy >= max {
                return Ok(Err((busy, max)));
            }
            let (worker, at) = (Some(name.to_owned()), Some(now().floor()));
            all.push(Entry { worker, by: Some(me.clone()), at, ..Entry::default() });
            Ok(Ok(Taken(Some((name.to_owned(), me)))))
        });
        taken.and_then(|taken| taken).map_err(|failed| failed.to_string())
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
