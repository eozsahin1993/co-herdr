//! What follows from what herdr lists, and from what the skills keep with a branch: which workspaces are topics, who leads there,
//! what they are at, and since when.

use super::facts::{Ask, Doing};
use super::testing::Running;
use super::topics::{Topic, Wait};
use crate::report::data::branches::Branch;
use crate::report::data::herdr::{Agent, Space, Tab};
use crate::text::clean;
use crate::time::now;
use std::collections::BTreeMap;

/// The project's settings that count here.
#[derive(Default)]
pub struct Rules {
    pub user_merges: bool,
    /// Whether the project wants no review by agents: then theirs doesn't count as one.
    pub no_review: bool,
    /// How many leads and workers may be busy at once, if there's a limit.
    pub limit: Option<usize>,
}

impl Space {
    /// The filter of the heel-watch skill's quiet.sh: this repo's worktrees, but not the coordinators' or general's.
    pub fn is_topic(&self, repo: Option<&str>) -> bool {
        self.linked
            && self.repo.as_deref() == repo
            && !self.label.ends_with("-coord")
            && !["coordinator", "general"].contains(&self.label.as_str())
    }

    /// What the topic in it is called, given its folder.
    pub fn name(&self, path: &str) -> String {
        clean(if self.label.is_empty() { path.rsplit('/').next().unwrap_or_default() } else { &self.label })
    }
}

/// Whether a coordinator of that repository runs.
pub fn led(spaces: &[Space], agents: &[Agent], repo: Option<&str>) -> bool {
    let its = |space: &Space| agents.iter().any(|agent| agent.space == space.id && agent.is_coordinator());
    spaces.iter().filter(|space| space.repo.as_deref() == repo).any(its)
}

impl Agent {
    pub fn is_blocked(&self) -> bool {
        self.status.as_deref() == Some("blocked")
    }

    fn is_working(&self) -> bool {
        self.status.as_deref() == Some("working")
    }

    /// Whether it's in the middle of something.
    pub fn is_busy(&self) -> bool {
        self.is_working() || self.is_blocked()
    }

    fn is_coordinator(&self) -> bool {
        self.name.as_deref().unwrap_or_default().ends_with("-coord")
    }

    /// Whether it sits beside the coordinator, in its workspace: where there are no worktrees, that is where they are.
    pub fn is_beside(&self, space: Option<&str>) -> bool {
        self.space.as_deref() == space && !self.is_coordinator()
    }

    /// What it's called where it stands for a topic of its own.
    pub fn shown_name(&self) -> String {
        clean(self.name.as_deref().filter(|name| !name.is_empty()).unwrap_or("unnamed"))
    }

    /// A worker's name without its lead's in front, as start-worker.sh puts it there.
    fn short(&self, lead: Option<&Agent>) -> &str {
        let name = self.name.as_deref().unwrap_or("unnamed");
        let lead = lead.and_then(|lead| lead.name.as_deref()).unwrap_or_default();
        name.strip_prefix(lead).and_then(|rest| rest.strip_prefix('-')).filter(|_| !lead.is_empty()).unwrap_or(name)
    }
}

/// The agents of a topic: its lead is the one in the first tab of its workspace, and any other one is its worker.
pub struct Team<'a> {
    lead: Option<&'a Agent>,
    workers: Vec<&'a Agent>,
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

    fn any(&self, is: impl Fn(&Agent) -> bool) -> bool {
        self.lead.iter().chain(&self.workers).any(|agent| is(agent))
    }
}

/// When each status, review and test run was first seen, by its topic's key. herdr reports no times.
#[derive(Default, PartialEq)]
pub struct Seen(pub BTreeMap<String, f64>);

impl Seen {
    /// What there is to keep of these.
    pub fn of(topics: &[Topic]) -> Self {
        let mut seen: BTreeMap<String, f64> = topics.iter().map(|topic| (topic.key.clone(), topic.since)).collect();
        seen.extend(topics.iter().filter_map(|topic| Some((topic.review_key.clone(), topic.reviewing?))));
        seen.extend(topics.iter().filter_map(|topic| Some((topic.test_key.clone(), topic.testing?))));
        Seen(seen)
    }

    /// When that was first seen: now, if it's new.
    fn since(&self, key: &str) -> f64 {
        self.0.get(key).copied().filter(|&since| since != 0.0).unwrap_or_else(now)
    }
}

impl Topic {
    /// What its agents say of it, given its workspace and what its lead asks, if it does. Not yet what git says: on().
    pub fn new(name: String, place: Option<String>, team: &Team, asks: Option<Ask>, running: &Running, seen: &Seen) -> Self {
        let (lead, workers) = (team.lead, &team.workers);
        let pane = lead.and_then(|lead| lead.pane.clone());
        let mut status = lead.and_then(|lead| lead.status.clone());
        let stuck = workers.iter().find(|worker| worker.is_blocked()).filter(|_| status.as_deref() != Some("blocked"));
        let doing = match (asks, stuck, lead) {
            (Some(ask), ..) => Doing::Asks(ask),
            (_, Some(stuck), _) => {
                // A worker is its lead's: it shows there.
                status = Some("blocked".to_owned());
                Doing::Worker(clean(stuck.short(lead)))
            }
            (.., Some(lead)) if lead.name.as_ref() != Some(&lead.title) && ![&name, "Claude Code"].contains(&&*lead.title) => {
                Doing::Title(clean(&lead.title))
            }
            _ => Doing::default(),
        };
        // As the file from before this was Rust has it, so that the minutes go on.
        let or_none = |text: Option<&str>| text.unwrap_or("None").to_owned();
        let changes = lead.map(|lead| &lead.changes).filter(|changes| !changes.is_null()).map(ToString::to_string);
        let at = or_none(place.as_deref().or(pane.as_deref()));
        let key = format!("{at} {name} {} {}", or_none(status.as_deref()), or_none(changes.as_deref()));
        let (review_key, test_key) = (format!("{at} {name} reviewing"), format!("{at} {name} testing"));
        let reviewed = |agent: &Agent| agent.reviewers.iter().any(|reviewer| running.alive.contains(reviewer));
        let tests = |agent: &Agent| agent.pane.as_ref().is_some_and(|pane| running.testing.contains(pane));
        Topic {
            since: seen.since(&key),
            reviewing: team.any(reviewed).then(|| seen.since(&review_key)),
            testing: team.any(tests).then(|| seen.since(&test_key)),
            helped: workers.iter().any(|worker| worker.is_working()),
            stuck: workers.iter().any(|worker| worker.is_blocked()),
            asker: stuck.and_then(|worker| worker.pane.clone()),
            workers: workers.len(),
            worker_panes: workers.iter().filter_map(|worker| worker.pane.clone()).collect(),
            doing,
            key,
            review_key,
            test_key,
            place,
            name,
            status,
            pane,
            ..Topic::default()
        }
    }

    /// The same with its branch.
    pub fn on(self, branch: Branch, rules: &Rules) -> Self {
        // The final check is a look by another agent too, and often the only one at the last commit.
        let looks = [&branch.checked, &branch.reviewed];
        let reviewed = looks.into_iter().find(|commit| **commit == branch.head && !rules.no_review);
        Topic {
            reviewed: reviewed.cloned().unwrap_or_default(),
            yours: rules.user_merges && branch.merge_words.is_empty() || branch.reviewer == "you",
            held: branch.hold == "true",
            waits: Some(Wait { branch: branch.name.clone(), other: branch.waits, at: branch.waits_at })
                .filter(|wait| !wait.other.is_empty()),
            branch: branch.name,
            head: branch.head,
            work: branch.work,
            pushed: branch.pushed,
            checked: branch.checked,
            ..self
        }
    }
}
