//! A topic: a workspace of herdr's, the branch that its worktree is on, and the agents there.

use super::agent::Agent;
use crate::text::clean;

/// All that herdr has open.
pub struct Herd {
    pub spaces: Vec<Space>,
    pub tabs: Vec<Tab>,
    pub agents: Vec<Agent>,
}

/// A workspace.
#[derive(Default)]
pub struct Space {
    pub id: Option<String>,
    pub label: String,
    /// The git folder of the repository that its folder is in.
    pub repo: Option<String>,
    /// Whether that's a worktree of its own, not the main checkout.
    pub linked: bool,
    pub path: Option<String>,
    /// herdr's one status for all agents in it.
    pub status: Option<String>,
}

/// A tab of one.
pub struct Tab {
    /// Its workspace's, with a colon and more behind that.
    pub id: Option<String>,
    pub number: Option<i64>,
    pub label: Option<String>,
}

impl Tab {
    /// Whether it's still called by its number, as herdr does it.
    pub fn has_no_name(&self) -> bool {
        self.number.is_some_and(|number| self.label == Some(number.to_string()))
    }
}

/// A workspace with a worktree of its own, whose first agent leads what is done there.
pub struct Topic<'a> {
    pub space: &'a Space,
    /// The folder of its worktree.
    pub path: &'a str,
    pub branch: Branch,
    pub team: Team<'a>,
}

/// The branch that a worktree is on, with what the skills keep with it.
#[derive(Clone, Default)]
pub struct Branch {
    /// "" if it's on none.
    pub name: String,
    /// Its last commit.
    pub head: String,
    /// As it was last pushed from here.
    pub pushed: String,
    /// The last commit that passed the coordinator's final check, and the last one that agents have reviewed.
    pub checked: String,
    pub reviewed: String,
    /// Who else reviews it: "you" is the user. And with which words they asked for that.
    pub reviewer: String,
    pub review_words: String,
    /// With which words the user said that it can be merged, at which commit it was then, and when, in seconds since 1970.
    pub merge_words: String,
    pub merge_at: String,
    pub merge_when: String,
    /// "true" if it's on hold, and why.
    pub hold: String,
    pub hold_why: String,
    /// The branch of the topic that it waits for, and since when.
    pub waits: String,
    pub waits_at: String,
}

impl Herd {
    /// The topics of that repository, each with the branch that `on` finds in its folder.
    pub fn topics(&self, repo: Option<&str>, on: impl Fn(&str) -> Branch) -> Vec<Topic<'_>> {
        let its = self.spaces.iter().filter(|space| space.is_topic(repo));
        its.filter_map(|space| {
            let (id, path) = (space.id.as_deref()?, space.path.as_deref()?);
            Some(Topic { space, path, branch: on(path), team: Team::of(id, &self.tabs, &self.agents) })
        })
        .collect()
    }

    /// Whether a coordinator of that repository runs.
    pub fn is_led(&self, repo: Option<&str>) -> bool {
        let its = |space: &Space| self.agents.iter().any(|agent| agent.space == space.id && agent.is_coordinator());
        self.spaces.iter().filter(|space| space.repo.as_deref() == repo).any(its)
    }
}

impl Topic<'_> {
    pub fn name(&self) -> String {
        self.space.name(self.path)
    }

    /// What its lead is called in herdr, wherever that is: it's named after the worktree's folder.
    pub fn lead_name(&self) -> &str {
        self.path.trim_end_matches('/').rsplit('/').next().unwrap_or_default()
    }
}

impl Space {
    /// This repo's worktrees, but not the coordinators' or general's.
    pub fn is_topic(&self, repo: Option<&str>) -> bool {
        self.linked
            && self.repo.as_deref() == repo
            && !self.label.ends_with("-coord")
            && !["coordinator", "general"].contains(&self.label.as_str())
    }

    /// Whether it's called like the folder of the main checkout that it's in, as herdr does it.
    pub fn is_main_checkout(&self) -> bool {
        !self.linked && self.path.as_deref().and_then(|path| path.rsplit('/').next()) == Some(self.label.as_str())
    }

    /// What the topic in it is called, given its folder.
    fn name(&self, path: &str) -> String {
        clean(if self.label.is_empty() { path.rsplit('/').next().unwrap_or_default() } else { &self.label })
    }
}

/// The agents of a topic: its lead is the one in the first tab of its workspace, and any other one is its worker.
pub struct Team<'a> {
    pub lead: Option<&'a Agent>,
    pub workers: Vec<&'a Agent>,
}

impl<'a> Team<'a> {
    pub fn of(space: &str, tabs: &[Tab], agents: &'a [Agent]) -> Self {
        let is_there = |id: &str| id.strip_prefix(space).is_some_and(|rest| rest.starts_with(':'));
        let its = tabs.iter().filter(|tab| tab.id.as_deref().is_some_and(is_there));
        let first = its.min_by_key(|tab| tab.number).and_then(|tab| tab.id.as_deref());
        let mut workers: Vec<&Agent> = agents.iter().filter(|agent| agent.space.as_deref() == Some(space)).collect();
        let lead = workers.iter().position(|agent| agent.tab.as_deref() == first);
        Team { lead: lead.map(|at| workers.remove(at)), workers }
    }

    pub fn alone(agent: &'a Agent) -> Self {
        Team { lead: Some(agent), workers: vec![] }
    }

    /// Its lead, if that asks the user something. What it asks is in its log.
    pub fn asks(&self) -> Option<&'a Agent> {
        self.lead.filter(|lead| lead.is_blocked())
    }

    pub fn any(&self, is: impl Fn(&Agent) -> bool) -> bool {
        self.lead.iter().chain(&self.workers).any(|agent| is(agent))
    }
}
