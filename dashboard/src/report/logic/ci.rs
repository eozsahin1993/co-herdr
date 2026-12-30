//! What CI is for a topic: whether what GitHub says of it is about its last commit, and which workflows are for a topic's commits
//! at all.

use super::facts::Stage;
use super::topics::Watched;
use crate::shared::ci::Ci;
use crate::shared::pull::Pull;
use std::collections::{HashMap, HashSet};

impl From<Ci> for Stage {
    fn from(ci: Ci) -> Self {
        match ci {
            Ci::NoneYet => Stage::Later,
            Ci::Runs => Stage::Now,
            Ci::Passed => Stage::Finished,
            Ci::Failed => Stage::Bad,
            Ci::NeverRan => Stage::Unrun,
            Ci::Unknown => Stage::Unknown,
        }
    }
}

/// Each branch as it was last pushed from here, and how often GitHub was asked about that since.
#[derive(Default)]
pub struct Pushed(HashMap<String, (String, u8)>);

impl Pushed {
    /// The branches that were pushed while this runs, until GitHub has it. It's asked six times at most, as a
    /// pull request can be ahead of what was pushed from here.
    pub fn ahead(&mut self, topics: &[Watched], pulls: &[Pull], asked: bool) -> HashSet<String> {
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
