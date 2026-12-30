//! What the runs of a commit come to, and whether to look again.

use crate::shared::ci::{latest, Check, Run};

/// How far CI is on a commit.
#[derive(Debug, PartialEq)]
pub enum Comes {
    Runs,
    Ended(End),
}

/// The run that stands for all of them: one that went wrong, if there is one.
#[derive(Debug, PartialEq)]
pub struct End {
    /// In GitHub's words, and in capitals: "SUCCESS".
    pub how: String,
    pub run: i64,
    /// Its workflow, if it went wrong.
    pub wrong: Option<String>,
}

/// A branch, the commit that it's at, and that.
#[derive(Debug, PartialEq)]
pub struct Its<T> {
    pub branch: String,
    pub commit: String,
    pub comes: T,
}

impl Comes {
    /// The last run of each workflow and event counts, as may-merge.sh takes them. None without a run.
    pub fn of(runs: &[&Run], branch: &str) -> Option<Self> {
        let last = latest(runs, branch);
        if last.iter().any(|run| run.end.is_empty()) {
            return Some(Comes::Runs);
        }
        // A failure says more than a run that was cancelled or never got a runner.
        let weight = |run: &&Check| (run.end != "FAILURE", run.end == "CANCELLED");
        let wrong = last.iter().filter(|run| !run.passed()).min_by_key(weight);
        let newest = |only: &str| last.iter().filter(|run| only.is_empty() || run.end == only).max_by_key(|run| run.run);
        let one = wrong.or_else(|| newest("SUCCESS")).or_else(|| newest(""))?;
        let wrong = wrong.map(|run| run.workflow.clone());
        Some(Comes::Ended(End { how: one.end.clone(), run: one.run.unwrap_or_default(), wrong }))
    }
}

#[derive(Debug, PartialEq)]
pub enum Next {
    /// Look again, a while later.
    Again,
    /// It has finished on these.
    Ended(Vec<Its<End>>),
    /// No run has shown up at all.
    GivesUp,
}

pub struct Looks {
    /// How often it may find no run at all, one after the other.
    most: u32,
    /// How often it just did.
    misses: u32,
}

impl Looks {
    pub fn new(most: u32) -> Self {
        Looks { most, misses: 0 }
    }

    /// After one that found that: each branch with a run.
    pub fn after(&mut self, found: Vec<Its<Comes>>) -> Next {
        self.misses = if found.is_empty() { self.misses + 1 } else { 0 };
        let ended = |its: Its<Comes>| match its.comes {
            Comes::Ended(comes) => Some(Its { branch: its.branch, commit: its.commit, comes }),
            Comes::Runs => None,
        };
        let ended: Vec<_> = found.into_iter().filter_map(ended).collect();
        if !ended.is_empty() {
            Next::Ended(ended)
        } else if self.misses >= self.most.max(1) {
            Next::GivesUp
        } else {
            Next::Again
        }
    }
}
