//! What to do about each lead, given what herdr, git and GitHub say, and what its hook wrote down.

use crate::shared::topic::Branch;
use crate::shared::turn::{Notes, Record, State, Talk, Turn};

/// An agent that the coordinator watches.
pub struct Lead {
    pub name: String,
    /// In herdr's words.
    pub status: String,
    pub branch: Branch,
    pub notes: Notes,
    /// Whether hooks write to those notes, for the agent that runs now.
    pub hooks: bool,
    /// Whether its screen shows that a job of its own runs. That is only asked for if `needs_screen` says so.
    pub job: bool,
    /// The kind of agent that it is, if its screen was read and Heel doesn't know how that kind shows a job.
    pub unknown: Option<String>,
    /// Its open pull request.
    pub pull: Option<i64>,
}

/// All that was found.
pub struct Seen {
    pub leads: Vec<Lead>,
    /// The branches here that are on hold, or that the user reviews.
    pub kept: Vec<Branch>,
    /// What the user wrote to leads, there or not any more, each with the branches here that it's about.
    pub talks: Vec<(Talk, Vec<Branch>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo {
    /// Its turn is over, or it's blocked, or herdr can't tell.
    Read,
    /// It's working, or a job of its own is.
    Wait,
}

/// A line of it.
pub struct Row {
    pub todo: Todo,
    pub what: What,
    /// What keeps its branch from being merged.
    pub marks: Marks,
}

pub enum What {
    Lead {
        name: String,
        status: String,
        pull: Option<i64>,
        gave: Option<State>,
        /// The kind of agent that it is, if that leaves open whether a job of its own runs.
        unknown: Option<String>,
    },
    /// A branch without a lead.
    Gone(String),
}

#[derive(Default, PartialEq)]
pub struct Marks {
    /// That the user wrote to its lead, or to a worker there.
    pub wrote: Vec<String>,
    /// It's on hold, and why, or "".
    pub held: Option<String>,
    /// The user reviews it, and with which words they asked for that, or "".
    pub review: Option<String>,
    /// With which words they said that it can be merged, or "".
    pub merge: String,
    /// The branch of the topic that it waits for, or "".
    pub waits: String,
}

impl Marks {
    fn of(branch: &Branch, talks: &[(Talk, Vec<Branch>)]) -> Self {
        let of = |talk: &&(Talk, Vec<Branch>)| counts(&talk.0, branch);
        Marks {
            wrote: talks.iter().filter(of).map(|(talk, _)| talk.line.clone()).collect(),
            held: (branch.hold == "true").then(|| branch.hold_why.clone()),
            review: (branch.reviewer == "you").then(|| branch.review_words.clone()),
            merge: branch.merge_words.clone(),
            waits: branch.waits.clone(),
        }
    }
}

/// Whether what the user wrote then still counts for that branch: not if they have said since that it can be merged.
fn counts(talk: &Talk, branch: &Branch) -> bool {
    let digits = !branch.merge_when.is_empty() && branch.merge_when.bytes().all(|c| c.is_ascii_digit());
    talk.branches.contains(&branch.name) && talk.when > if digits { branch.merge_when.parse().unwrap_or_default() } else { 0.0 }
}

/// Whether only its screen can tell if a job of its own runs.
pub fn needs_screen(status: &str, hooks: bool) -> bool {
    !hooks && !["working", "blocked"].contains(&status)
}

impl Lead {
    fn gave(&self) -> Option<State> {
        self.notes.record()?.given(&self.branch.head)?.state.clone()
    }

    fn todo(&self) -> Todo {
        let turn = |record: &Record| record.turn.as_ref().is_some_and(|turn: &Turn| turn.is_done() && turn.holds());
        let waits = match self.status.as_str() {
            "working" => true,
            "blocked" => false,
            // One that has handed over is to be read, whatever still runs.
            _ if self.hooks => self.gave().is_none() && self.notes.record().is_some_and(turn),
            _ => self.job,
        };
        if waits {
            Todo::Wait
        } else {
            Todo::Read
        }
    }
}

pub fn rows(seen: &Seen) -> Vec<Row> {
    let lead = |lead: &Lead| {
        let what = What::Lead {
            name: lead.name.clone(),
            status: lead.status.clone(),
            pull: lead.pull,
            gave: lead.gave(),
            unknown: lead.unknown.clone(),
        };
        Row { todo: lead.todo(), what, marks: Marks::of(&lead.branch, &seen.talks) }
    };
    let mut rows: Vec<Row> = seen.leads.iter().map(lead).collect();
    // What the user said stays with a branch, also when its lead is gone.
    let left = |(talk, branches): &'_ (Talk, Vec<Branch>)| {
        let live = seen.leads.iter().any(|lead| lead.name == talk.lead);
        // The first of its branches that isn't cleared of all that the user wrote about it.
        branches.iter().position(|branch| !live && seen.talks.iter().any(|(talk, _)| counts(talk, branch)))
    };
    let left = seen.talks.iter().filter_map(|talk| Some(&talk.1[left(talk)?]));
    let mut gone: Vec<&Branch> = seen.kept.iter().chain(left).collect();
    gone.retain(|branch| !seen.leads.iter().any(|lead| lead.branch.name == branch.name));
    gone.sort_by(|a, b| a.name.cmp(&b.name));
    gone.dedup_by(|a, b| a.name == b.name);
    let gone =
        gone.into_iter().map(|branch| (branch, Marks::of(branch, &seen.talks))).filter(|(_, marks)| *marks != Marks::default());
    rows.extend(gone.map(|(branch, marks)| Row { todo: Todo::Read, what: What::Gone(branch.name.clone()), marks }));
    rows
}
