//! What CI says of a pull request, from how the checks or the workflow runs of its last commit ended. And which workflows are for
//! a topic's commits at all.

use super::facts::Stage::{self, Bad, Finished, Later, Now, Unknown, Unrun};
use super::project::Pull;
use super::topics::Topic;
use std::collections::{BTreeMap, HashMap, HashSet};

const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const FAILED: [&str; 6] = ["FAILURE", "ERROR", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE", "STALE"];
const CANCELLED: &str = "CANCELLED";

/// How a check or a workflow run ended, in GitHub's words and in capitals, "" if it hasn't. With its workflow and its run if known.
#[derive(Clone)]
pub struct End {
    pub end: String,
    pub workflow: String,
    pub run: Option<i64>,
}

/// A workflow run.
pub struct Run {
    pub end: End,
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

impl End {
    fn passed(&self) -> bool {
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
    ends: Option<Vec<End>>,
    /// Whether that's from the workflow runs, for a token that can't read checks.
    from_runs: bool,
    /// Whether all that was cancelled there never ran.
    pub never_ran: bool,
}

impl Checks {
    pub fn new(ends: Vec<End>) -> Self {
        Checks { ends: Some(ends), ..Checks::default() }
    }

    /// From all runs of the last commit of that branch.
    pub fn of_runs(runs: &[&Run], branch: &str) -> Self {
        Checks { from_runs: true, ..Checks::new(latest(runs, branch)) }
    }

    fn ends(&self) -> &[End] {
        self.ends.as_deref().unwrap_or_default()
    }

    pub fn stage(&self) -> Stage {
        let Some(ends) = &self.ends else { return Unknown };
        let hasnt_ended = |end: &End| end.end.is_empty();
        if ends.is_empty() {
            Later
        } else if self.from_runs && ends.iter().any(hasnt_ended) {
            Now // what failed there may be tried again by the one that runs
        } else if ends.iter().any(|end| FAILED.contains(&end.end.as_str())) {
            Bad
        } else if ends.iter().all(End::passed) {
            Finished
        } else if ends.iter().all(|end| end.end == CANCELLED || end.passed()) {
            if self.never_ran {
                Unrun
            } else {
                Bad
            }
        } else {
            Now
        }
    }

    /// Whether there are any. One that couldn't be read says nothing of it.
    pub fn are_there(&self) -> bool {
        !self.ends().is_empty()
    }

    /// Whether to look closer, as CI isn't right: the run may have been replaced by a later one, or cancelled before it began.
    pub fn are_unsure(&self) -> bool {
        self.stage() == Bad && (self.have_reruns() || self.ends().iter().any(|end| end.end == CANCELLED))
    }

    /// Whether a workflow has several runs here: one may have replaced another, or be for another event.
    pub fn have_reruns(&self) -> bool {
        let named = |end: &&End| !end.workflow.is_empty() && end.run.is_some();
        let another = |a: &End| self.ends().iter().any(|b| a.workflow == b.workflow && b.run.is_some() && a.run != b.run);
        self.ends().iter().filter(named).any(another)
    }

    /// Take out what was replaced, given all runs of that commit.
    pub fn without_replaced(&mut self, runs: &[&Run], branch: &str) {
        let last = latest(runs, branch);
        let mut ends = self.ends.take().unwrap_or_default();
        // Only what's known to be replaced, or to be another branch's, goes. What replaced it counts as a whole too: a job that waits
        // for another one, or a run that has just begun, has no check yet.
        ends.retain(|end| !runs.iter().any(|run| run.end.run == end.run) || last.iter().any(|last| last.run == end.run));
        ends.extend(last);
        *self = Checks::new(ends);
    }

    /// The runs that were cancelled, if nothing else is wrong here and all of them are known.
    pub fn cancelled(&self) -> Option<Vec<i64>> {
        let stopped = || self.ends().iter().filter(|end| !end.passed());
        if self.stage() != Bad || stopped().any(|end| end.end != CANCELLED) {
            return None;
        }
        let mut runs = stopped().map(|end| end.run).collect::<Option<Vec<i64>>>()?;
        runs.sort_unstable();
        runs.dedup(); // each job of a run is a check
        Some(runs)
    }
}

/// How the last run of each workflow and event ended, as may-merge.sh and watch-ci.sh take them. Of those that are for that branch:
/// another one can have the same commit, and its next push ends the run that it had there.
fn latest(runs: &[&Run], branch: &str) -> Vec<End> {
    let mut last: BTreeMap<(&str, &str), &Run> = BTreeMap::new();
    for &run in runs.iter().filter(|run| run.branch.as_deref().is_none_or(|its| its == branch)) {
        let kept = last.entry((&run.end.workflow, &run.event)).or_insert(run);
        if run.end.run > kept.end.run {
            *kept = run;
        }
    }
    last.into_values().map(|run| run.end.clone()).collect()
}

/// Each branch as it was last pushed from here, and how often GitHub was asked about that since.
#[derive(Default)]
pub struct Pushed(HashMap<String, (String, u8)>);

impl Pushed {
    /// The branches that were pushed while this runs, until GitHub has it. It's asked six times at most, as a
    /// pull request can be ahead of what was pushed from here.
    pub fn ahead(&mut self, topics: &[Topic], pulls: &[Pull], asked: bool) -> HashSet<String> {
        let mut ahead = HashSet::new();
        for topic in topics.iter().filter(|topic| !topic.pushed.is_empty()) {
            let Some((commit, left)) = self.0.get_mut(&topic.branch) else {
                self.0.insert(topic.branch.clone(), (topic.pushed.clone(), 0));
                continue;
            };
            if *commit != topic.pushed {
                (*commit, *left) = (topic.pushed.clone(), 6);
            } else if asked {
                *left = left.saturating_sub(1);
            }
            if *left > 0 && topic.pull(pulls).is_some_and(|pull| pull.head != *commit) {
                ahead.insert(topic.branch.clone());
            }
        }
        ahead
    }
}

/// Whether an event under `on:` in these workflows is one that a topic brings.
pub fn runs_for_topics(files: &str, default: &str) -> bool {
    let mut events: Vec<String> = vec![]; // each with its options, a line for each
    let mut on = false;
    let mut level = None; // how far in the events are
    for line in files.lines().map(|line| line.split(" #").next().unwrap_or_default()) {
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 && !text.starts_with('-') {
            (on, level) = (["on:", "\"on\":", "'on':"].iter().any(|key| text.starts_with(key)), None);
        } else if on && level.is_none() {
            level = Some(indent);
        }
        if on && (indent == 0 || level == Some(indent)) {
            events.push(text.to_owned());
        } else if let Some(event) = events.last_mut().filter(|_| on) {
            *event += "\n";
            *event += text;
        }
    }
    events.iter().any(|event| is_topics(event, default))
}

/// Whether that's a pull request into the default branch that is opened or gets a commit, or a push that isn't
/// only for some branches or tags, as those are for the default branch or a release.
fn is_topics(event: &str, default: &str) -> bool {
    let words = |text: &'_ str| -> Vec<String> {
        text.split(|c: char| c.is_whitespace() || "[]{},:'\"".contains(c)).map(str::to_owned).collect()
    };
    let (names, all) = (words(event.lines().next().unwrap_or_default()), words(event));
    let is = |name: &str| names.iter().any(|word| word == name);
    let only = |option: &str| event.contains(option);
    let pull = (is("pull_request") || is("pull_request_target"))
        && (!only("types:") || all.iter().any(|word| ["opened", "synchronize"].contains(&word.as_str())))
        && (!only("branches:") || all.iter().any(|word| word == default || word.contains('*')));
    let all_branches = !only("branches:") || all.iter().any(|word| word == "**");
    pull || is("push") && all_branches && !only("tags:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workflow_for_topics_is_told_from_one_for_main_or_a_release() {
        for (file, runs) in [
            ("name: a\non:\n  pull_request:\n  push:\n    branches: [main]\njobs:\n", true),
            ("on: pull_request\njobs:\n", true),
            ("on: [push, workflow_dispatch]\njobs:\n", true),
            ("on:\n- push\njobs:\n", true),
            ("on:\n  - pull_request\njobs:\n", true),
            ("\"on\":\n  push:\njobs:\n", true),
            ("on:\n  push:\n    paths: ['src/**']\n", true),
            ("on:\n  pull_request_target:\n    types: [opened]\n", true),
            ("on:\n  pull_request:\n    branches:\n      - 'main'\n", true),
            ("on:\n  pull_request:\n    branches: ['**']\n    types: [labeled, synchronize]\n", true),
            ("on:\n  pull_request:\n    types: [closed]\njobs:\n", false),
            ("on:\n  pull_request:\n    types:\n      - closed\n    branches: [main]\n", false),
            ("on:\n  pull_request:\n    branches: [release]\n  push:\n    branches: [main]\n", false),
            ("on:\n  pull_request:\n    branches: [release]\n  push:\n", true),
            ("on:\n  push:\n    branches: [main]\njobs:\n", false),
            ("on:\n  push:\n    branches: ['**']\njobs:\n", true),
            ("on:\n  push:  # a pull_request has its own\n    # all of them\n    tags: ['v*']\n", false),
            ("on:\n  schedule:\n    - cron: '0 0 * * *'\njobs:\n  a:\n    steps:\n      - run: docker push x\n", false),
            ("name: pull_request\non: workflow_dispatch\n", false),
            ("on:\n  workflow_dispatch:\n    inputs:\n      push:\n        type: boolean\njobs:\n", false),
            ("on: { push: { branches: [main] } }\njobs:\n", false),
            ("on:\n  push:\n    branches-ignore: [main]\n  schedule:\njobs:\n", true),
            // One file after another.
            ("on:\n  release:\njobs:\n  a:\nname: b\non: push\n", true),
            ("", false),
        ] {
            assert_eq!(runs_for_topics(file, "main"), runs, "{file}");
        }
    }
}
