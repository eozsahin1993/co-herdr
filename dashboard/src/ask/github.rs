//! GitHub, with `gh`: pull requests, what CI says of them, workflow runs and their jobs.

use super::{Failed, Result, Why};
use crate::shared::ci::{Check, Checks, Job, Run};
use crate::shared::pull::Pull;
use crate::text::clean;
use crate::time::parse;
use serde_json::Value;

/// How many workflow runs are asked for at once: one page of GitHub's.
pub const RUNS: usize = 100;

/// What gh lists for that.
fn list<T>(args: &[&str], new: fn(&Value) -> T) -> Result<Vec<T>> {
    let found = super::json("gh", args)?;
    let odd = || Failed::new(super::named("gh", args), Why::Odd);
    Ok(found.as_array().ok_or_else(odd)?.iter().map(new).collect())
}

/// Pull requests: `gh pr list` with that.
pub fn pulls(args: &[&str]) -> Result<Vec<Pull>> {
    list(&[&["pr", "list"], args].concat(), Pull::new)
}

/// Workflow runs, the last ones first.
pub fn runs(more: &[&str]) -> Result<Vec<Run>> {
    let limit = RUNS.to_string();
    let fields = "databaseId,workflowName,event,headBranch,headSha,status,conclusion,createdAt";
    list(&[&["run", "list", "--limit", &limit, "--json", fields], more].concat(), Run::new)
}

/// The jobs of a run.
pub fn jobs(run: i64) -> Result<Vec<Job>> {
    let job = |job: &Value| Job {
        end: job["conclusion"].as_str().unwrap_or_default().to_uppercase(),
        began: job["steps"].as_array().is_some_and(|steps| !steps.is_empty()),
    };
    let found = super::json("gh", &["run", "view", &run.to_string(), "--json", "jobs"])?;
    let odd = || Failed::new("gh run view", Why::Odd);
    Ok(found["jobs"].as_array().ok_or_else(odd)?.iter().map(job).collect())
}

impl Pull {
    pub fn new(pull: &Value) -> Self {
        let text = |name: &str| pull[name].as_str().unwrap_or_default().to_owned();
        let end = |check: &Value| {
            let set = |name: &str| check[name].as_str().filter(|end| !end.is_empty());
            Check {
                end: set("conclusion").or_else(|| set("state")).unwrap_or_default().to_uppercase(),
                workflow: set("workflowName").unwrap_or_default().to_owned(),
                run: run_of(check),
            }
        };
        let checks = pull.get("statusCheckRollup").map(|checks| checks.as_array().into_iter().flatten().map(end).collect());
        Pull {
            number: pull["number"].as_i64(),
            url: text("url"),
            title: clean(&text("title")),
            branch: text("headRefName"),
            fork: pull["isCrossRepository"].as_bool().unwrap_or_default(),
            review: text("reviewDecision"),
            merged_at: text("mergedAt"),
            head: text("headRefOid"),
            checks: checks.map(Checks::new).unwrap_or_default(),
        }
    }
}

impl Run {
    fn new(found: &Value) -> Self {
        let text = |name: &str| found[name].as_str().unwrap_or_default();
        Run {
            check: Check {
                end: if text("status") == "completed" { text("conclusion").to_uppercase() } else { String::new() },
                workflow: text("workflowName").to_owned(),
                run: found["databaseId"].as_i64(),
            },
            event: text("event").to_owned(),
            branch: found["headBranch"].as_str().map(str::to_owned),
            commit: text("headSha").to_owned(),
            made: parse(text("createdAt")),
        }
    }
}

/// The workflow run that a check is a job of, from its page: .../actions/runs/<run>/job/<job>.
fn run_of(check: &Value) -> Option<i64> {
    let (_, rest) = check["detailsUrl"].as_str()?.split_once("/actions/runs/")?;
    rest.split('/').next()?.parse().ok()
}
