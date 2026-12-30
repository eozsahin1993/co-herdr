//! What it prints, for a lead or the coordinator to read.

use super::logic::{End, Its};

/// The commit as long as people write it.
const SHORT: usize = 7;

pub fn line(its: &Its<End>) -> String {
    let Its { branch, commit, comes: End { how, run, wrong } } = its;
    let commit = commit.get(..SHORT).unwrap_or(commit);
    let wrong = wrong.as_ref().map_or_else(String::new, |workflow| format!(" {workflow}"));
    format!("{branch} {commit} {} {run}{wrong}", how.to_lowercase())
}

pub fn none(branches: &[&str]) -> String {
    format!("no CI run for {}", branches.join(" "))
}

/// The same words as those of `ci_tried` in ci-runs.sh.
pub fn tried(branch: &str) -> String {
    format!(
        "CI says nothing on a branch called try/...: each run there ends as a success, whatever failed in it. Give {branch} another \
         name with git branch -m, and push that"
    )
}
