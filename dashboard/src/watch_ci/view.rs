//! What it prints, for a lead or the coordinator to read.

use super::logic::{End, Its};

/// The commit as long as people write it.
pub fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

pub fn line(its: &Its<End>) -> String {
    let Its { branch, commit, comes: End { how, run, wrong } } = its;
    let commit = short(commit);
    let wrong = wrong.as_ref().map_or_else(String::new, |workflow| format!(" {workflow}"));
    format!("{branch} {commit} {} {run}{wrong}", how.to_lowercase())
}

pub fn none(branches: &[&str]) -> String {
    format!("no CI run for {}", branches.join(" "))
}

/// That of a commit which only a try of it was checked for.
pub fn only_tried(branch: &str, commit: &str) -> String {
    let commit = short(commit);
    format!(
        "CI hasn't run on {branch} at {commit}, only on a try of it, where a run ends as a success, whatever failed in it. Wait for its \
         own with watch-ci.sh {branch}"
    )
}

/// And of a branch that is one. Both are the words of `ci_tried` in ci-runs.sh.
pub fn tried(branch: &str) -> String {
    format!(
        "CI says nothing on a branch called try/...: each run there ends as a success, whatever failed in it. Give {branch} another \
         name with git branch -m, and push that"
    )
}
