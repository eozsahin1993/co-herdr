//! What the project is: whether it's on GitHub and has CI, its open pull requests, and what was merged.
//! From gh, and from git what GitHub can't say.

use crate::report::Stage::{self, Bad, Finished, Later, Now, Unknown, Unrun};
use crate::system::{run, run_json};
use crate::text::clean;
use crate::time::parse;
use crate::ui::mouse::{page, Target};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::BTreeMap;

const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const FAILED: [&str; 6] = ["FAILURE", "ERROR", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE", "STALE"];
const CANCELLED: &str = "CANCELLED";
/// How many workflow runs are asked for at once: one page of GitHub's.
const RUNS: usize = 100;

fn git(args: &[&str]) -> String {
    run("git", args).unwrap_or_default().trim().to_owned()
}

#[derive(Clone)]
pub struct Project {
    /// Whether it's on GitHub. One whose GitHub can't be read just now is.
    pub github: bool,
    pub ci: bool,
    pub pulls: Vec<Pull>,
    pub merged: Vec<Pull>,
    /// The branches that work is merged into: the default one, on the remote and here.
    default: Vec<String>,
    /// Whether a pull request was ever seen with checks.
    checked: bool,
    /// Whether the ones merged before were looked at for checks.
    looked_back: bool,
}

/// Until the first look: the most steps there can be.
impl Default for Project {
    fn default() -> Self {
        Project { github: true, ci: true, pulls: vec![], merged: vec![], default: vec![], checked: false, looked_back: false }
    }
}

/// How far a branch is, as far as git knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    /// Nothing is committed on it.
    Fresh,
    Open,
    Merged,
}

impl Project {
    /// What git knows of it without GitHub.
    pub fn ask_git(&mut self) {
        self.default = default_branches();
        self.ci = self.checked || self.default.first().is_some_and(|default| has_workflow(default));
    }

    /// Its pull requests, and whether it's on GitHub at all. Returns whether all of it could be read.
    pub fn ask_github(&mut self) -> bool {
        let fields = "number,url,headRefName,headRefOid,isCrossRepository,reviewDecision";
        let open = |fields: &str| run_json("gh", &["pr", "list", "--state", "open", "--limit", "100", "--json", fields]);
        // Some tokens can't read checks: then CI is what the workflow runs say.
        let pulls = open(&format!("{fields},statusCheckRollup")).map(|pulls| Pull::list(&pulls)).or_else(|| {
            let mut pulls = Pull::list(&open(fields)?);
            read_runs(&mut pulls);
            Some(pulls)
        });
        if pulls.is_none() && elsewhere() {
            self.leave_github();
            return true;
        }
        self.github = true;
        // gh lists by creation. The last updated ones hold those merged last, whenever they were opened.
        let merged = |limit: &str, fields: &str| {
            let search = ["--search", "sort:updated-desc", "--limit", limit, "--json", fields];
            run_json("gh", &[&["pr", "list", "--state", "merged"], &search[..]].concat())
        };
        let last = merged("50", "number,url,title,headRefName,isCrossRepository,mergedAt");
        let read = pulls.is_some() && last.is_some();
        if let Some(mut pulls) = pulls {
            settle(&mut pulls);
            self.checked |= pulls.iter().any(Pull::has_checks);
            self.pulls = pulls;
        }
        if let Some(last) = last {
            self.merged = Pull::list(&last);
            self.merged.sort_by_key(|pull| Reverse(pull.merged_at.clone()));
        }
        // CI of another kind than GitHub's own leaves no file here, only checks. Looked for once.
        if read && !self.ci && !self.checked && !self.looked_back {
            self.looked_back = true;
            let last = merged("5", "statusCheckRollup").map(|pulls| Pull::list(&pulls)).unwrap_or_default();
            self.checked = last.iter().any(Pull::has_checks);
        }
        self.ci |= self.checked;
        read
    }

    /// Without GitHub, git says what was merged.
    fn leave_github(&mut self) {
        (self.github, self.ci, self.pulls) = (false, false, vec![]);
        let merged = |(at, title): (String, String)| Pull { title: clean(&title), merged_at: at, ..Pull::new(&Value::Null) };
        self.merged = merges(&self.default).into_iter().map(merged).collect();
    }

    /// The branches whose commits are all in the default one, for work(). Only without GitHub, which knows it itself.
    pub fn in_default(&self) -> Vec<String> {
        if self.github || self.default.is_empty() {
            return vec![];
        }
        let merged: Vec<String> = self.default.iter().map(|branch| format!("--merged={branch}")).collect();
        let args = ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"].map(str::to_owned);
        let args = [&args[..], &merged].concat();
        git(&args.iter().map(String::as_str).collect::<Vec<_>>()).lines().map(str::to_owned).collect()
    }

    /// How far a branch is, given those. A new one is in the default branch as well, and so is one that was
    /// set back to it: only the branch's reflog tells what was committed on it.
    pub fn work(&self, branch: &str, in_default: &[String]) -> Work {
        if self.github || branch.is_empty() {
            Work::Fresh
        } else if !in_default.iter().any(|merged| merged == branch) {
            Work::Open
        } else {
            let branch = format!("refs/heads/{branch}");
            let log = git(&["reflog", "show", "--format=%H %gs", &branch, "--"]);
            let made: Vec<&str> = log.lines().filter_map(made_here).collect();
            // Those that are no longer in it were thrown away.
            let gone = || run("git", &[&["rev-list"], &made[..], &["--not", &branch, "--"]].concat());
            if !made.is_empty() && gone().is_some_and(|gone| made.iter().any(|made| !gone.lines().any(|line| line == *made))) {
                Work::Merged
            } else {
                Work::Fresh
            }
        }
    }
}

/// The commit that a line of a branch's reflog made, if it did. A rebase says what it went onto: that's the
/// commit itself if there was nothing to take along.
fn made_here(line: &str) -> Option<&str> {
    let (commit, how) = line.split_once(' ')?;
    let made = ["commit", "cherry-pick", "revert", "am"].iter().any(|made| how.starts_with(made));
    (made || how.contains("(finish)") && !how.ends_with(commit)).then_some(commit)
}

/// Whether it's not on GitHub, rather than out of reach: it has no remote, or only folders, or gh says that
/// none is a GitHub it knows. It always knows github.com, and a GitHub Enterprise only once it's logged in there.
fn elsewhere() -> bool {
    let remotes = git(&["config", "--get-regexp", r"^remote\..*\.url$"]);
    let folder = |url: &str| ["/", ".", "~", "file:"].iter().any(|start| url.starts_with(start));
    if remotes.lines().filter_map(|line| line.split_once(' ')).all(|(_, url)| folder(url)) {
        return true;
    }
    let said = run("sh", &["-c", "gh pr list --limit 1 2>&1 || true"]).unwrap_or_default();
    said.contains("point to a known GitHub host")
}

/// The default branch: the remote's, and the one here of the same name. Without a remote, what the main checkout is on.
fn default_branches() -> Vec<String> {
    let refs = git(&["for-each-ref", "--format=%(refname) %(symref)", "refs/remotes/origin", "refs/heads"]);
    let is = |name: &str| refs.lines().any(|line| line.split(' ').next() == Some(name));
    let set = refs.lines().find_map(|line| line.strip_prefix("refs/remotes/origin/HEAD "));
    let usual = ["refs/remotes/origin/main", "refs/remotes/origin/master"];
    if let Some(remote) = set.into_iter().chain(usual).find(|name| is(name)) {
        let here = remote.replacen("refs/remotes/origin/", "refs/heads/", 1);
        return [remote.to_owned(), here].into_iter().filter(|name| is(name)).collect();
    }
    // The first one listed is the main checkout.
    let trees = worktrees();
    let main = trees.split("\n\n").next().and_then(|main| main.lines().find_map(|line| line.strip_prefix("branch ")));
    main.into_iter().filter(|name| is(name)).map(str::to_owned).collect()
}

/// Whether a workflow in that branch runs for a topic's commits.
fn has_workflow(branch: &str) -> bool {
    // The files one after another. Each begins again at the first column.
    let files = git(&["grep", "-h", "-I", "", branch, "--", ".github/workflows/*.yml", ".github/workflows/*.yaml"]);
    let name = ["refs/remotes/origin/", "refs/heads/"].iter().find_map(|start| branch.strip_prefix(start));
    runs_for_topics(&files, name.unwrap_or(branch))
}

/// Whether an event under `on:` in these workflows is one that a topic brings.
fn runs_for_topics(files: &str, default: &str) -> bool {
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

/// What was merged into these branches last, by its last commit: when, and its title. From the merge commits,
/// and from the log of the branch here, as merging one that is only ahead leaves no commit.
fn merges(default: &[String]) -> Vec<(String, String)> {
    let Some(first) = default.first() else { return vec![] };
    let here = default.last().unwrap_or(first);
    let default: Vec<&str> = default.iter().map(String::as_str).collect();
    let tips = git(&[&["log", "--first-parent", "--merges", "-10", "--format=%H^2"], &default[..], &["--"]].concat());
    let tips: Vec<&str> = tips.lines().collect();
    let mut found = BTreeMap::new();
    if !tips.is_empty() {
        let titles = git(&[&["show", "--no-patch", "--format=%H%x09%cI%x09%s"], &tips[..], &["--"]].concat());
        found.extend(
            titles.lines().filter_map(|line| line.split_once('\t')).map(|(commit, rest)| (commit.to_owned(), rest.to_owned())),
        );
    }
    let log = git(&["reflog", "show", "--format=%gs%x09%H%x09%cI%x09%s", here, "--"]);
    let ahead = log.lines().filter_map(|line| line.strip_prefix("merge ")?.split_once(": Fast-forward\t")?.1.split_once('\t'));
    found.extend(ahead.map(|(commit, rest)| (commit.to_owned(), rest.to_owned())));
    let split = |rest: String| rest.split_once('\t').map(|(at, title)| (at.to_owned(), title.to_owned()));
    let mut found: Vec<(String, String)> = found.into_values().filter_map(split).collect();
    found.sort_by_key(|(at, _)| Reverse(parse(at).map_or(0, |at| at as i64)));
    found.truncate(10);
    found
}

/// The repo's worktrees, as git lists them.
fn worktrees() -> String {
    run("git", &["worktree", "list", "--porcelain"]).unwrap_or_default()
}

/// How a check or a workflow run ended, "" if it hasn't, with its workflow and its run if known.
#[derive(Clone)]
struct End {
    end: String,
    workflow: String,
    run: Option<String>,
}

impl End {
    fn of_run(run: &Value) -> Self {
        let text = |name: &str| run[name].as_str().unwrap_or_default();
        End {
            end: if text("status") == "completed" { text("conclusion").to_uppercase() } else { String::new() },
            workflow: text("workflowName").to_owned(),
            run: run["databaseId"].as_i64().map(|id| id.to_string()),
        }
    }
}

/// A pull request, as gh lists it. Without GitHub, what git knows of a merge.
#[derive(Clone)]
pub struct Pull {
    pub number: Option<i64>,
    /// Its page, for a click.
    pub page: Option<Target>,
    pub title: String,
    pub branch: String,
    /// From a fork, whose branches can have the same names.
    pub fork: bool,
    pub review: String,
    merged_at: String,
    /// Its last commit.
    pub head: String,
    pub checks: Stage,
    ends: Vec<End>,
}

impl Pull {
    fn new(pull: &Value) -> Self {
        let text = |name: &str| pull[name].as_str().unwrap_or_default().to_owned();
        let end = |check: &Value| {
            let set = |name: &str| check[name].as_str().filter(|end| !end.is_empty());
            End {
                end: set("conclusion").or_else(|| set("state")).unwrap_or_default().to_uppercase(),
                workflow: set("workflowName").unwrap_or_default().to_owned(),
                run: run_of(check),
            }
        };
        let ends: Option<Vec<End>> = pull["statusCheckRollup"].as_array().map(|checks| checks.iter().map(end).collect());
        let checks = match pull.get("statusCheckRollup") {
            None => Unknown,
            Some(_) => of_ends(ends.as_deref().unwrap_or_default()),
        };
        let number = pull["number"].as_i64();
        Pull {
            number,
            page: number.and_then(|number| page(&text("url"), number)),
            title: clean(&text("title")),
            branch: text("headRefName"),
            fork: pull["isCrossRepository"].as_bool().unwrap_or_default(),
            review: text("reviewDecision"),
            merged_at: text("mergedAt"),
            head: text("headRefOid"),
            checks,
            ends: ends.unwrap_or_default(),
        }
    }

    pub fn list(found: &Value) -> Vec<Pull> {
        found.as_array().into_iter().flatten().map(Pull::new).collect()
    }

    /// Whether its branch has one of these worktrees.
    fn is_here(&self, trees: &str) -> bool {
        !self.fork && trees.lines().any(|line| line.strip_prefix("branch refs/heads/") == Some(&self.branch))
    }

    /// Those of its last commit's runs that are for its own branch. Another one can have the same commit, and its next
    /// push ends the run that it had there.
    fn own<'a>(&self, runs: &[&'a Value]) -> Vec<&'a Value> {
        runs.iter().copied().filter(|run| run["headBranch"].as_str().is_none_or(|branch| branch == self.branch)).collect()
    }

    /// Its CI, from the workflow runs of its last commit.
    fn take_runs(&mut self, runs: &[&Value]) {
        self.ends = latest(&self.own(runs)).into_iter().map(End::of_run).collect();
        self.checks = if self.ends.iter().any(|end| end.end.is_empty()) { Now } else { of_ends(&self.ends) };
    }

    /// Whether it's known to have checks. Unknown says nothing of it.
    fn has_checks(&self) -> bool {
        !matches!(self.checks, Later | Unknown)
    }

    /// Whether a workflow has several runs here: one may have replaced another, or be for another event.
    fn has_reruns(&self) -> bool {
        let named = |end: &&End| !end.workflow.is_empty() && end.run.is_some();
        self.ends
            .iter()
            .filter(named)
            .any(|a| self.ends.iter().any(|b| a.workflow == b.workflow && b.run.is_some() && a.run != b.run))
    }

    /// Look closer at CI that isn't right: the run may have been replaced by a later one, or cancelled before it began.
    fn settle(&mut self) {
        if self.has_reruns() {
            let runs = list_runs(&["--commit", &self.head]).unwrap_or_default();
            let last: Vec<End> = latest(&self.own(&runs.iter().collect::<Vec<_>>())).into_iter().map(End::of_run).collect();
            let known: Vec<_> = runs.iter().map(|run| End::of_run(run).run).collect();
            // Only what's known to be replaced, or to be another branch's, goes. What replaced it counts as a whole too: a job that waits
            // for another one, or a run that has just begun, has no check yet.
            self.ends.retain(|end| !known.contains(&end.run) || last.iter().any(|last| last.run == end.run));
            self.ends.extend(last);
            self.checks = of_ends(&self.ends);
        }
        let fine = |end: &End| PASSED.contains(&end.end.as_str());
        let mut stopped: Vec<&End> = self.ends.iter().filter(|end| !fine(end)).collect();
        stopped.sort_by_key(|end| &end.run);
        stopped.dedup_by_key(|end| &end.run); // each job of a run is a check
        let never = |end: &&End| end.end == CANCELLED && end.run.as_deref().is_some_and(never_ran);
        if self.checks == Bad && stopped.iter().all(|end| end.end == CANCELLED) && stopped.iter().all(never) {
            self.checks = Unrun;
        }
    }
}

/// Look closer at the pull requests whose CI isn't right. That takes calls of their own, so only at those
/// with a worktree here.
fn settle(pulls: &mut [Pull]) {
    let mut trees = None;
    let unsure = |pull: &&mut Pull| pull.checks == Bad && (pull.has_reruns() || pull.ends.iter().any(|end| end.end == CANCELLED));
    for pull in pulls.iter_mut().filter(unsure) {
        if pull.is_here(trees.get_or_insert_with(worktrees)) {
            pull.settle();
        }
    }
}

/// The CI that these ends make. Cancelled is Bad until Pull::settle() knows better.
fn of_ends(ends: &[End]) -> Stage {
    let all = |some: &[&str]| ends.iter().all(|end| some.contains(&end.end.as_str()));
    if ends.is_empty() {
        Later
    } else if ends.iter().any(|end| FAILED.contains(&end.end.as_str())) {
        Bad
    } else if all(&PASSED) {
        Finished
    } else if ends.iter().all(|end| end.end == CANCELLED || PASSED.contains(&end.end.as_str())) {
        Bad
    } else {
        Now
    }
}

/// The workflow run that a check is a job of, from its page: .../actions/runs/<run>/job/<job>.
fn run_of(check: &Value) -> Option<String> {
    let (_, rest) = check["detailsUrl"].as_str()?.split_once("/actions/runs/")?;
    let run = rest.split('/').next()?;
    (!run.is_empty() && run.bytes().all(|b| b.is_ascii_digit())).then(|| run.to_owned())
}

/// Of a commit's runs, the last one of each workflow and event, as may-merge.sh and watch-ci.sh take them.
fn latest<'a>(runs: &[&'a Value]) -> Vec<&'a Value> {
    let mut last: BTreeMap<(&str, &str), &Value> = BTreeMap::new();
    for &run in runs {
        let kind = (run["workflowName"].as_str().unwrap_or_default(), run["event"].as_str().unwrap_or_default());
        let kept = last.entry(kind).or_insert(run);
        if run["databaseId"].as_i64() > kept["databaseId"].as_i64() {
            *kept = run;
        }
    }
    last.into_values().collect()
}

/// Whether a cancelled run was cancelled before a runner took it: then the jobs that didn't pass have no
/// steps. GitHub also cancels what runs too long, and that has some.
fn never_ran(run: &str) -> bool {
    let fine = |job: &Value| {
        let end = job["conclusion"].as_str().unwrap_or_default().to_uppercase();
        PASSED.contains(&end.as_str()) || end == CANCELLED && job["steps"].as_array().is_none_or(Vec::is_empty)
    };
    let jobs = run_json("gh", &["run", "view", run, "--json", "jobs"]);
    jobs.is_some_and(|jobs| jobs["jobs"].as_array().is_some_and(|jobs| jobs.iter().all(fine)))
}

fn list_runs(more: &[&str]) -> Option<Vec<Value>> {
    let limit = RUNS.to_string();
    let fields = "databaseId,workflowName,event,headBranch,headSha,status,conclusion,createdAt";
    match run_json("gh", &[&["run", "list", "--limit", &limit, "--json", fields], more].concat())? {
        Value::Array(runs) => Some(runs),
        _ => None,
    }
}

/// CI from the workflow runs, for a token that can't read checks. It's one call for all pull requests.
/// Only if there are more runs than that gives, the topics it may lack runs of get a call each:
/// those whose commit is older than the list goes back, as no run is older than its commit.
fn read_runs(pulls: &mut [Pull]) {
    if pulls.is_empty() {
        return;
    }
    let Some(runs) = list_runs(&[]) else { return };
    let cut = runs.len() >= RUNS;
    let back_to = runs.last().and_then(|run| parse(run["createdAt"].as_str()?));
    let trees = if cut { worktrees() } else { String::new() };
    for pull in pulls {
        let its: Vec<&Value> = runs.iter().filter(|run| run["headSha"] == pull.head.as_str()).collect();
        if !cut || its.iter().any(|run| run["status"] != "completed") {
            pull.take_runs(&its);
        } else if pull.is_here(&trees) {
            let made = git(&["show", "-s", "--format=%ct", &pull.head]).parse::<f64>().ok();
            if made.zip(back_to).is_some_and(|(made, back_to)| made > back_to) {
                pull.take_runs(&its);
            } else if let Some(its) = list_runs(&["--commit", &pull.head]) {
                pull.take_runs(&its.iter().collect::<Vec<_>>());
            }
        }
    }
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
