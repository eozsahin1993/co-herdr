//! What CI says of a commit, from how its checks or its workflow runs ended.

use std::collections::BTreeMap;

const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const FAILED: [&str; 6] = ["FAILURE", "ERROR", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE", "STALE"];
const CANCELLED: &str = "CANCELLED";

/// How a check or a workflow run ended, in GitHub's words and in capitals, "" if it hasn't. With its workflow and its run if known.
#[derive(Clone, Default)]
pub struct Check {
    pub end: String,
    pub workflow: String,
    pub run: Option<i64>,
}

/// A workflow run.
pub struct Run {
    pub check: Check,
    /// The number of its workflow, or its name if GitHub gives none.
    pub of: String,
    /// How far it is, in GitHub's words, such as "queued".
    pub status: String,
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

/// How CI went on a commit, for whoever says that it's ready or merges it.
#[derive(Clone, Debug, PartialEq)]
pub enum Went {
    /// It only ran on a try of it, or the branch is one itself: see `is_a_try`.
    OnlyTried,
    /// The last run there of each workflow, one for each event. None if no run is known.
    Runs(Vec<Last>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub end: LastEnd,
    pub workflow: String,
    /// The workflow's number.
    pub of: String,
    /// The branch that it ran on, or "".
    pub branch: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LastEnd {
    Passed,
    /// It was skipped, or says neither.
    Nothing,
    /// The workflow has only runs that were skipped, and none for the push: it may have checked nothing.
    Unchecked,
    /// It hasn't ended: how far it is.
    Runs(String),
    /// How it went wrong.
    Wrong(String),
}

impl Went {
    /// From all runs of that commit on that branch. If there are none, from those on any: it may have had another name then. But never
    /// from those of a try.
    pub fn of(runs: &[Run], branch: &str) -> Self {
        let its: Vec<&Run> = runs.iter().filter(|run| !run.branch.as_deref().is_some_and(is_a_try)).collect();
        if is_a_try(branch) || its.is_empty() && !runs.is_empty() {
            return Went::OnlyTried;
        }
        let mut last: BTreeMap<&str, BTreeMap<(&str, Option<&str>), &Run>> = BTreeMap::new();
        for run in its {
            let of = last.entry(&run.check.workflow).or_default();
            let kept = of.entry((&run.event, run.branch.as_deref())).or_insert(run);
            if run.check.run >= kept.check.run {
                *kept = run;
            }
        }
        let told = |of: BTreeMap<_, &Run>| {
            let skipped = |run: &&Run| run.check.end == "SKIPPED" && run.event != "push";
            let unchecked = of.values().all(skipped);
            let end = |run: &Run| if unchecked { LastEnd::Unchecked } else { LastEnd::of(run) };
            let one = |run: &Run| Last {
                end: end(run),
                workflow: run.check.workflow.clone(),
                of: run.of.clone(),
                branch: run.branch.clone().unwrap_or_default(),
            };
            let most = if unchecked { 1 } else { of.len() };
            of.into_values().take(most).map(one).collect::<Vec<_>>()
        };
        Went::Runs(last.into_values().flat_map(told).collect())
    }
}

impl LastEnd {
    fn of(run: &Run) -> Self {
        match run.check.end.as_str() {
            "" if run.status != "completed" => LastEnd::Runs(run.status.clone()),
            "SUCCESS" => LastEnd::Passed,
            "SKIPPED" | "NEUTRAL" => LastEnd::Nothing,
            end => LastEnd::Wrong(end.to_lowercase()),
        }
    }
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
