//! What CI says of a commit, from how its checks or its workflow runs ended.

use std::collections::BTreeMap;

const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const FAILED: [&str; 6] = ["FAILURE", "ERROR", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE", "STALE"];
const CANCELLED: &str = "CANCELLED";

/// How a check or a workflow run ended, in GitHub's words and in capitals, "" if it hasn't. With its workflow and its run if known.
#[derive(Clone)]
pub struct Check {
    pub end: String,
    pub workflow: String,
    pub run: Option<i64>,
}

/// A workflow run.
pub struct Run {
    pub check: Check,
    pub event: String,
    /// The branch that it's for, if GitHub says so.
    pub branch: Option<String>,
    pub commit: String,
    pub made: Option<f64>,
}

/// A job of a run.
pub struct Job {
    pub end: String,
    /// Whether a runner took it: then it has steps.
    pub began: bool,
}

impl Check {
    pub fn passed(&self) -> bool {
        PASSED.contains(&self.end.as_str())
    }
}

/// Whether a cancelled run was cancelled before a runner took it: then the jobs that didn't pass haven't begun. GitHub also cancels
/// what runs too long, and that has.
pub fn never_ran(jobs: &[Job]) -> bool {
    jobs.iter().all(|job| PASSED.contains(&job.end.as_str()) || job.end == CANCELLED && !job.began)
}

/// What GitHub said of a pull request's CI.
#[derive(Clone, Default)]
pub struct Checks {
    /// None if it couldn't be read.
    ends: Option<Vec<Check>>,
    /// Whether that's from the workflow runs, for a token that can't read checks.
    from_runs: bool,
    /// Whether all that was cancelled there never ran.
    pub never_ran: bool,
}

/// What it comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ci {
    /// There is none, or not yet.
    NoneYet,
    Runs,
    Passed,
    Failed,
    /// It was cancelled before it began: it didn't pass, and didn't fail either.
    NeverRan,
    /// It couldn't be read.
    Unknown,
}

impl Checks {
    pub fn new(ends: Vec<Check>) -> Self {
        Checks { ends: Some(ends), ..Checks::default() }
    }

    /// From all runs of the last commit of that branch.
    pub fn of_runs(runs: &[&Run], branch: &str) -> Self {
        Checks { from_runs: true, ..Checks::new(latest(runs, branch)) }
    }

    fn ends(&self) -> &[Check] {
        self.ends.as_deref().unwrap_or_default()
    }

    pub fn come_to(&self) -> Ci {
        let Some(ends) = &self.ends else { return Ci::Unknown };
        let hasnt_ended = |end: &Check| end.end.is_empty();
        if ends.is_empty() {
            Ci::NoneYet
        } else if self.from_runs && ends.iter().any(hasnt_ended) {
            Ci::Runs // what failed there may be tried again by the one that runs
        } else if ends.iter().any(|end| FAILED.contains(&end.end.as_str())) {
            Ci::Failed
        } else if ends.iter().all(Check::passed) {
            Ci::Passed
        } else if ends.iter().all(|end| end.end == CANCELLED || end.passed()) {
            if self.never_ran {
                Ci::NeverRan
            } else {
                Ci::Failed
            }
        } else {
            Ci::Runs
        }
    }

    /// Whether there are any. One that couldn't be read says nothing of it.
    pub fn are_there(&self) -> bool {
        !self.ends().is_empty()
    }

    /// Whether to look closer, as CI isn't right: the run may have been replaced by a later one, or cancelled before it began.
    pub fn are_unsure(&self) -> bool {
        self.come_to() == Ci::Failed && (self.have_reruns() || self.ends().iter().any(|end| end.end == CANCELLED))
    }

    /// Whether a workflow has several runs here: one may have replaced another, or be for another event.
    pub fn have_reruns(&self) -> bool {
        let named = |end: &&Check| !end.workflow.is_empty() && end.run.is_some();
        let another = |a: &Check| self.ends().iter().any(|b| a.workflow == b.workflow && b.run.is_some() && a.run != b.run);
        self.ends().iter().filter(named).any(another)
    }

    /// Take out what was replaced, given all runs of that commit.
    pub fn without_replaced(&mut self, runs: &[&Run], branch: &str) {
        let last = latest(runs, branch);
        let mut ends = self.ends.take().unwrap_or_default();
        // Only what's known to be replaced, or to be another branch's, goes. What replaced it counts as a whole too: a job that waits
        // for another one, or a run that has just begun, has no check yet.
        ends.retain(|end| !runs.iter().any(|run| run.check.run == end.run) || last.iter().any(|last| last.run == end.run));
        ends.extend(last);
        *self = Checks::new(ends);
    }

    /// The runs that were cancelled, if nothing else is wrong here and all of them are known.
    pub fn cancelled(&self) -> Option<Vec<i64>> {
        let stopped = || self.ends().iter().filter(|end| !end.passed());
        if self.come_to() != Ci::Failed || stopped().any(|end| end.end != CANCELLED) {
            return None;
        }
        let mut runs = stopped().map(|end| end.run).collect::<Option<Vec<i64>>>()?;
        runs.sort_unstable();
        runs.dedup(); // each job of a run is a check
        Some(runs)
    }
}

/// Whether that's a branch on which a commit is only checked before it's pushed: a run there ends as a success whatever has failed
/// in it, and says so to whoever pushes. So nobody else may go by one.
pub fn is_a_try(branch: &str) -> bool {
    branch.starts_with("try/")
}

/// How the last run of each workflow and event ended, as may-merge.sh and watch-ci.sh take them. Of those that are for that branch:
/// another one can have the same commit, and its next push ends the run that it had there.
pub fn latest(runs: &[&Run], branch: &str) -> Vec<Check> {
    let mut last: BTreeMap<(&str, &str), &Run> = BTreeMap::new();
    for &run in runs.iter().filter(|run| run.branch.as_deref().is_none_or(|its| its == branch)) {
        let kept = last.entry((&run.check.workflow, &run.event)).or_insert(run);
        if run.check.run > kept.check.run {
            *kept = run;
        }
    }
    last.into_values().map(|run| run.check.clone()).collect()
}
