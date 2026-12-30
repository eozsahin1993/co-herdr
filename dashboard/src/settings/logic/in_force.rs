//! The settings of a project, and which value is in force: the project's own, else the one for all projects, else the default.
//! This is the only place that decides it. Only Merge is never taken from the file for all projects: a new project, perhaps with
//! real users, would then be merged into without anyone having said so.
//!
//! Each role has a model and an effort, apart, in the words of the agent they are for, or `default` for its own:
//! "- Lead model: opus" and "- Lead effort: xhigh". Set together, as in `set 'Lead model' 'opus xhigh'`, they become two
//! lines, and one line with both, written by hand, is read as two. A line that names no agent is always for Claude Code. One
//! for another agent ends with its name, as in "- Worker model: big (other)", and only counts where the role runs on that.

use super::catalog::{split_words, Key, Role, COORDINATOR, DEFAULT};
use super::lines::{In, Lines};
use super::tidy::{with_moved, Untidy};

/// Without what it's about, or with why not, in words for the user.
pub type Result<T, E = String> = std::result::Result<T, E>;

/// Where a value is from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    Project,
    All,
    Default,
}

/// Which project a folder is: the repo that it's in, by its main checkout's folder name, or the folder itself outside a repo.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    /// Whether it's one without any settings yet.
    pub is_one: bool,
}

impl Project {
    pub fn named(name: &str) -> Self {
        Project { name: name.to_owned(), is_one: true }
    }
}

/// One of the files, as it was read.
pub struct File {
    pub path: String,
    pub is_there: bool,
    /// All that is in it, None without one.
    pub text: Option<String>,
    /// What it says, or why it can't be read. One that isn't there says nothing.
    pub said: Result<Lines>,
}

/// The settings of a project, as they were read. What counts of them is here, what changes one in change.rs, and what
/// settings.sh does with them in commands.rs. ../data/editor.rs reads them, and writes what was changed.
pub struct Settings {
    pub project: Project,
    /// Whether it's about those for all projects.
    pub is_shared: bool,
    /// The three, as In has them.
    pub files: [File; 3],
    /// The agents that there are.
    agents: Vec<String>,
    /// The file that says something else now than what was read, and is to be written.
    pub changed: Option<In>,
}

impl Settings {
    pub fn new(project: &Project, files: [File; 3], agents: Vec<String>) -> Self {
        Settings { project: project.clone(), is_shared: false, files, agents, changed: None }
    }

    pub fn path(&self, file: In) -> &str {
        &self.files[file as usize].path
    }

    pub fn is_there(&self, file: In) -> bool {
        self.files[file as usize].is_there
    }

    /// What that file says. It fails if it can't be read: nothing may go on then as if it said nothing.
    pub fn said(&self, file: In) -> Result<&Lines> {
        self.files[file as usize].said.as_ref().map_err(Clone::clone)
    }

    /// From here on, go by that instead of what the file says.
    pub fn take_as(&mut self, file: In, lines: Lines) {
        self.files[file as usize].said = Ok(lines);
    }

    /// Only what is for all projects.
    pub fn leave_out_the_project(&mut self) {
        self.take_as(In::Own, Lines::default());
        self.take_as(In::Notes, Lines::default());
    }

    /// For what may not write at all: the notes have the rules and the list of an older file too.
    pub fn read_untidied(&mut self) -> Result<()> {
        let shared = self.said(In::Shared).cloned().unwrap_or_default();
        if let Some(found) = Untidy::of(&self.project.name, self.said(In::Own)?, &shared) {
            let notes = with_moved(&self.project.name, self.said(In::Notes)?, &found.after);
            self.take_as(In::Notes, notes);
        }
        Ok(())
    }

    /// Outside a repo and without any settings yet, it's about those for all projects.
    pub fn for_all_outside(&mut self) {
        let there = [In::Own, In::Notes].into_iter().any(|file| self.is_there(file));
        self.is_shared = self.is_shared || self.project.name.is_empty() || !(self.project.is_one || there);
    }

    /// A value without the agent that it names, and that agent: one that is known here, or that `Agent` says. Other words in brackets
    /// are no agent's name: they stay, as a wrong value, and not one that quietly doesn't count.
    pub fn split_mark<'a>(&self, value: &'a str) -> (&'a str, &'a str) {
        let named = value.strip_suffix(')').and_then(|rest| rest.rsplit_once('('));
        match named.and_then(|(before, kind)| Some((before.strip_suffix(' ')?, kind))) {
            Some((value, kind)) if self.agents.iter().any(|agent| agent == kind) || self.is_set_to(kind) => (value, kind),
            _ => (value, "claude"),
        }
    }

    /// Whether a file says that agent, which this program may not know: an older one can have set it.
    fn is_set_to(&self, kind: &str) -> bool {
        let says = |file| self.said(file).is_ok_and(|lines| lines.value(Key::Agent) == kind);
        !kind.is_empty() && [In::Own, In::Shared].into_iter().any(says)
    }

    /// What a role runs on: here, or for all projects where one doesn't say. Leads and workers share one setting so far.
    pub fn runs_on(&self, role: Role) -> Result<String> {
        if role == Role::Coordinator {
            return Ok(COORDINATOR.to_owned());
        }
        for file in [In::Own, In::Shared] {
            let kind = if file == In::Own && self.is_shared { "" } else { self.said(file)?.value(Key::Agent) };
            if !kind.is_empty() {
                return Ok(kind.to_owned());
            }
        }
        Ok(DEFAULT.to_owned())
    }

    /// What a file says for the model or the effort of a role, and the agent that it's for.
    pub fn part(&self, file: In, key: Key) -> Result<(String, String)> {
        let lines = self.said(file)?;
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
