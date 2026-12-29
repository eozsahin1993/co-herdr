//! The settings of a project, and which value is in force: the project's own, else the one for all projects, else the default. This is the only place that
//! decides it. Only Merge is never taken from the file for all projects: a new project, perhaps with real users, would then be
//! merged into without anyone having said so.
//!
//! Each role has a model and an effort, apart, in the words of the agent they are for, or `default` for its own:
//! "- Lead model: opus" and "- Lead effort: xhigh". Set together, as in `set 'Lead model' 'opus xhigh'`, they become two
//! lines, and one line with both, written by hand, is read as two. A line that names no agent is always for Claude Code. One
//! for another agent ends with its name, as in "- Worker model: big (other)", and only counts where the role runs on that.

use super::catalog::{split_words, Key, Role};
use super::commands::Told;
use crate::settings::data::agents::{COORDINATOR, DEFAULT};
use crate::settings::data::files::{Files, In, Result};
use crate::settings::data::place::{Place, Project};

/// Where a value is from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    Project,
    All,
    Default,
}

/// The settings of a project. What is read of them is here, what changes one in change.rs, and what settings.sh does with them
/// in commands.rs.
pub struct Settings {
    pub files: Files,
    pub place: Place,
    /// Whether it's about those for all projects.
    pub is_shared: bool,
    is_project: bool,
    /// What there is to say so far.
    pub told: Vec<Told>,
}

impl Settings {
    pub fn new(place: &Place, project: &Project) -> Self {
        Settings {
            files: Files::new(&place.data, &project.name),
            place: place.clone(),
            is_shared: false,
            is_project: project.is_one,
            told: Vec::new(),
        }
    }

    pub fn for_all(mut self, all: bool) -> Self {
        self.is_shared = all;
        self
    }

    /// Outside a repo and without any settings yet, it's about those for all projects.
    pub fn for_all_outside(&mut self) {
        let there = [In::Own, In::Notes].into_iter().any(|file| self.files.is_there(file));
        self.is_shared = self.is_shared || self.files.project.is_empty() || !(self.is_project || there);
    }

    /// A value without the agent that it names, and that agent. Other words in brackets are no agent's name: they stay, as a
    /// wrong value, and not one that quietly doesn't count.
    pub fn split_mark<'a>(&self, value: &'a str) -> (&'a str, &'a str) {
        let named = value.strip_suffix(')').and_then(|rest| rest.rsplit_once('('));
        match named.and_then(|(before, kind)| Some((before.strip_suffix(' ')?, kind))) {
            Some((value, kind)) if self.place.agents.has(kind) => (value, kind),
            _ => (value, "claude"),
        }
    }

    /// What a role runs on: here, or for all projects where one doesn't say. Leads and workers share one setting so far.
    pub fn runs_on(&self, role: Role) -> Result<String> {
        if role == Role::Coordinator {
            return Ok(COORDINATOR.to_owned());
        }
        for file in [In::Own, In::Shared] {
            let kind = if file == In::Own && self.is_shared { "" } else { self.files.said(file)?.value(Key::Agent) };
            if !kind.is_empty() {
                return Ok(kind.to_owned());
            }
        }
        Ok(DEFAULT.to_owned())
    }

    /// What a file says for the model or the effort of a role, and the agent that it's for.
    pub fn part(&self, file: In, key: Key) -> Result<(String, String)> {
        let lines = self.files.said(file)?;
        let own = |(said, kind): (&str, &str)| (said.to_owned(), kind.to_owned());
        let Some(role) = key.role() else { return Ok(own((lines.value(key), "claude"))) };
        if let Key::Effort(_) = key {
            let (said, kind) = self.split_mark(lines.value(key));
            if !said.is_empty() {
                return Ok(own((said, kind)));
            }
        }
        let (said, kind) = self.split_mark(lines.model(role));
        Ok(own(match (key, split_words(said)) {
            (Key::Model(_), Some((model, _))) => (model, kind),
            (Key::Model(_), None) => (said, kind),
            (_, Some((_, effort))) => (effort, kind),
            (_, None) => ("", kind),
        }))
    }

    /// The value that counts from a file, "" if none does. The model or the effort of a role only if it's for the agent that the
    /// role runs on, and without its name.
    pub fn counts(&self, file: In, key: Key) -> Result<String> {
        let (said, kind) = self.part(file, key)?;
        let Some(role) = key.role() else { return Ok(said) };
        Ok(if kind == self.runs_on(role)? { said } else { String::new() })
    }

    /// What is said for a role here but doesn't count, as it's for another agent than the one it runs on.
    pub fn passed_over(&self, key: Key) -> Result<Vec<String>> {
        let mut passed = Vec::new();
        let Some(role) = key.role() else { return Ok(passed) };
        let on = self.runs_on(role)?;
        for file in [In::Own, In::Shared] {
            let (said, kind) = self.part(file, key)?;
            if !said.is_empty() {
                if kind == on {
                    break;
                }
                passed.push(format!("{said} is for {kind}"));
            }
        }
        Ok(passed)
    }

    /// The value in force, and whose it is.
    pub fn in_force(&self, key: Key) -> Result<(String, Whose)> {
        for (file, whose) in [(In::Own, Whose::Project), (In::Shared, Whose::All)] {
            if file == In::Own || key != Key::Merge {
                let value = self.counts(file, key)?;
                if !value.is_empty() {
                    return Ok((value, whose));
                }
            }
        }
        Ok((key.default().to_owned(), Whose::Default))
    }

    /// The same, but for all projects what counts where one has none of its own.
    pub fn now(&self, key: Key) -> Result<String> {
        if self.is_shared {
            self.counts(In::Shared, key)
        } else {
            Ok(self.in_force(key)?.0)
        }
    }
}
