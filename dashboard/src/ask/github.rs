//! GitHub, with `gh`: pull requests, what CI says of them, workflow runs and their jobs.

use super::{git, in_terminal, run, Failed, Result, Why};
use crate::shared::ci::{is_a_try, Check, Checks, Job, Run, Went};
use crate::shared::pull::{Outcome, Pull, Words};
use crate::text::clean;
use crate::time::parse;
use serde_json::Value;

/// How many workflow runs are asked for at once: one page of GitHub's.
pub const RUNS: usize = 100;

/// Whether there is a gh to ask.
pub fn is_there() -> bool {
    super::has("gh")
}

/// Whether the user has logged in to that host. That doesn't ask GitHub, which would also fail without a network.
pub fn has_login(host: &str) -> bool {
    run("gh", &["auth", "token", "--hostname", host]).is_ok()
}

/// Whether there is a login for the host that gh goes to by itself: the only one that the user has logged in to, or github.com. That
/// doesn't ask GitHub either.
pub fn has_own_login() -> bool {
    run("gh", &["auth", "token"]).is_ok()
}

/// Whether GitHub takes the login of whoever is logged in to any host. It's asked, so without a network that's no.
pub fn takes_login() -> bool {
    run("gh", &["auth", "status"]).is_ok()
}

/// Whether gh has that extension, given as in "github/gh-stack".
pub fn has_extension(name: &str) -> bool {
    run("gh", &["extension", "list"]).is_ok_and(|list| list.contains(name))
}

/// Has them log in there, in this terminal. False if they don't. With `by_key` git reaches the project by an ssh key, which works
/// already.
pub fn logs_in(host: &str, by_key: bool) -> bool {
    let mut args = vec!["auth", "login", "--hostname", host, "--web", "--git-protocol", if by_key { "ssh" } else { "https" }];
    // An older gh doesn't know that.
    if by_key && run("gh", &["auth", "login", "--help"]).is_ok_and(|help| help.contains("--skip-ssh-key")) {
        args.push("--skip-ssh-key");
    }
    in_terminal(None, "gh", &args).is_ok()
}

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

/// Whether it's not on GitHub, rather than out of reach, given why that gave no answer: it has no remote, or only folders, or gh says
/// that none is a GitHub it knows. It always knows github.com, and a GitHub Enterprise only once it's logged in there.
pub fn is_elsewhere(failed: &Failed) -> bool {
    let remotes = git::run(&["config", "--get-regexp", r"^remote\..*\.url$"]).unwrap_or_default();
    let folder = |url: &str| ["/", ".", "~", "file:"].iter().any(|start| url.starts_with(start));
    remotes.lines().filter_map(|line| line.split_once(' ')).all(|(_, url)| folder(url))
        || failed.says("point to a known GitHub host")
}

/// The branch that the pull request of this one goes into. None if there is none, or it can't be told.
pub fn base_of(branch: &str) -> Option<String> {
    view(branch, "baseRefName").ok()?["baseRefName"].as_str().filter(|base| !base.is_empty()).map(str::to_owned)
}

/// What the pull request of a branch says.
pub fn words_of(branch: &str) -> Result<Words> {
    let pull = view(branch, "number,title,body,isDraft")?;
    let text = |name: &str| pull[name].as_str().unwrap_or_default().to_owned();
    let number = pull["number"].as_i64().ok_or_else(|| Failed::new("gh pr view", Why::Odd))?;
    Ok(Words { number, title: text("title"), body: text("body"), is_draft: pull["isDraft"] == true })
}

/// Its checks. A token can be good for the rest and not for these.
pub fn outcomes_of(branch: &str) -> Result<Vec<Outcome>> {
    let pull = view(branch, "statusCheckRollup")?;
    let first =
        |check: &Value, names: [&str; 2]| names.iter().find_map(|name| check[name].as_str()).unwrap_or_default().to_owned();
    let outcome = |check| Outcome { name: first(check, ["name", "context"]), end: first(check, ["conclusion", "state"]) };
    Ok(pull["statusCheckRollup"].as_array().into_iter().flatten().map(outcome).collect())
}

/// What the repository that this runs in is called there: owner/name.
pub fn repo() -> Result<String> {
    name_in(&super::json("gh", &["repo", "view", "--json", "nameWithOwner"])?)
}

/// What the one is called now that had that name once, or has it. None if there is none.
pub fn now_called(repo: &str) -> Result<Option<String>> {
    let found = there(super::json("gh", &["repo", "view", repo, "--json", "nameWithOwner"]))?;
    found.map(|found| name_in(&found)).transpose()
}

fn name_in(repo: &Value) -> Result<String> {
    let name = repo["nameWithOwner"].as_str().filter(|name| !name.is_empty()).map(str::to_owned);
    name.ok_or_else(|| Failed::new("gh repo view", Why::Odd))
}

/// The branch that new ones begin at, for a clone in which git doesn't know it.
pub fn default_branch() -> Result<String> {
    let found = super::json("gh", &["repo", "view", "--json", "defaultBranchRef"])?;
    let name = found.pointer("/defaultBranchRef/name").and_then(Value::as_str).filter(|name| !name.is_empty());
    name.map(str::to_owned).ok_or_else(|| Failed::new("gh repo view", Why::Odd))
}

/// The branch of the pull request with that number in that repository, if it's open. None if it isn't, or there is none.
pub fn open_branch(repo: &str, number: i64) -> Result<Option<String>> {
    let args = ["pr", "view", &number.to_string(), "-R", repo, "--json", "state,headRefName"];
    let Some(found) = there(super::json("gh", &args))? else { return Ok(None) };
    match (found["state"].as_str(), found["headRefName"].as_str()) {
        (Some("OPEN"), Some(branch)) => Ok(Some(branch.to_owned())),
        (Some("OPEN") | None, _) => Err(Failed::new("gh pr view", Why::Odd)),
        _ => Ok(None),
    }
}

/// None if GitHub says that there is no such thing. No answer at all isn't that.
fn there<T>(found: Result<T>) -> Result<Option<T>> {
    match found {
        Err(failed) if failed.says("Could not resolve to a ") => Ok(None),
        found => found.map(Some),
    }
}

fn view(branch: &str, fields: &str) -> Result<Value> {
    super::json("gh", &["pr", "view", branch, "--json", fields])
}

/// Workflow runs, the last ones first.
pub fn runs(more: &[&str]) -> Result<Vec<Run>> {
    let limit = RUNS.to_string();
    let fields = "databaseId,workflowName,workflowDatabaseId,event,headBranch,headSha,status,conclusion,createdAt";
    list(&[&["run", "list", "--limit", &limit, "--json", fields], more].concat(), Run::new)
}

/// How CI went on that commit of a branch.
pub fn went(branch: &str, commit: &str) -> Result<Went> {
    if is_a_try(branch) {
        return Ok(Went::OnlyTried);
    }
    let mut found = runs(&["--branch", branch, "--commit", commit])?;
    if found.is_empty() {
        found = runs(&["--commit", commit])?;
    }
    Ok(Went::of(&found, branch))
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
            draft: pull["isDraft"].as_bool().unwrap_or_default(),
            review: text("reviewDecision"),
            merged_at: text("mergedAt"),
            closed_at: text("closedAt"),
            merged_as: pull["mergeCommit"]["oid"].as_str().unwrap_or_default().to_owned(),
            into: text("baseRefName"),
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
            of: found["workflowDatabaseId"].as_i64().map_or_else(|| text("workflowName").to_owned(), |id| id.to_string()),
            status: text("status").to_owned(),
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
