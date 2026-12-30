//! What the project is: whether it's on GitHub and has CI, its open pull requests, and what was merged.
//! From gh, and from git what GitHub can't say.

use crate::ask::github::{self, RUNS};
use crate::ask::{git, Result};
use crate::report::logic::ci::runs_for_topics;
use crate::report::logic::remote::{Remote, Work};
use crate::shared::ci::{never_ran, Checks, Run};
use crate::shared::pull::Pull;
use crate::shared::topic::Branch;
use crate::text::clean;
use crate::time::parse;
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::BTreeMap;

fn git(args: &[&str]) -> String {
    git::run(args).unwrap_or_default().trim().to_owned()
}

/// The repo's worktrees, or "".
fn worktrees() -> String {
    git::worktrees().unwrap_or_default()
}

impl Remote {
    /// What git knows of it without GitHub.
    pub fn ask_git(&mut self) {
        self.default = default_branches();
        self.ci = self.checked || self.default.first().is_some_and(|default| has_workflow(default));
    }

    /// Its pull requests, and whether it's on GitHub at all. Returns whether all of it could be read.
    pub fn ask_github(&mut self) -> bool {
        let fields = "number,url,headRefName,headRefOid,isCrossRepository,reviewDecision";
        let open = |fields: &str| github::pulls(&["--state", "open", "--limit", "100", "--json", fields]);
        // Some tokens can't read checks: then CI is what the workflow runs say.
        let pulls = open(&format!("{fields},statusCheckRollup")).or_else(|_| {
            let mut pulls = open(fields)?;
            read_runs(&mut pulls);
            Ok(pulls)
        });
        if elsewhere(&pulls) {
            self.leave_github();
            return true;
        }
        self.github = true;
        // gh lists by creation. The last updated ones hold those merged last, whenever they were opened.
        let merged = |limit: &str, fields: &str| {
            let search = ["--search", "sort:updated-desc", "--limit", limit, "--json", fields];
            github::pulls(&[&["--state", "merged"], &search[..]].concat())
        };
        let last = merged("50", "number,url,title,headRefName,isCrossRepository,mergedAt");
        let read = pulls.is_ok() && last.is_ok();
        if let Ok(mut pulls) = pulls {
            settle(&mut pulls);
            self.checked |= pulls.iter().any(|pull| pull.checks.are_there());
            self.pulls = pulls;
        }
        if let Ok(last) = last {
            self.merged = last;
            self.merged.sort_by_key(|pull| Reverse(pull.merged_at.clone()));
        }
        // CI of another kind than GitHub's own leaves no file here, only checks. Looked for once.
        if read && !self.ci && !self.checked && !self.looked_back {
            self.looked_back = true;
            let last = merged("5", "statusCheckRollup").unwrap_or_default();
            self.checked = last.iter().any(|pull| pull.checks.are_there());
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
    pub fn work(&self, branch: &Branch, in_default: &[String]) -> Work {
        // One without a commit has nothing to look at either.
        if self.github || branch.name.is_empty() || branch.head.is_empty() {
            Work::Fresh
        } else if !in_default.contains(&branch.name) {
            Work::Open
        } else {
            let branch = format!("refs/heads/{}", branch.name);
            let log = git(&["reflog", "show", "--format=%H %gs", &branch, "--"]);
            let made: Vec<&str> = log.lines().filter_map(made_here).collect();
            // Those that are no longer in it were thrown away.
            let gone = || git::run(&[&["rev-list"], &made[..], &["--not", &branch, "--"]].concat());
            if !made.is_empty() && gone().is_ok_and(|gone| made.iter().any(|made| !gone.lines().any(|line| line == *made))) {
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
fn elsewhere(pulls: &Result<Vec<Pull>>) -> bool {
    let Err(failed) = pulls else { return false };
    let remotes = git(&["config", "--get-regexp", r"^remote\..*\.url$"]);
    let folder = |url: &str| ["/", ".", "~", "file:"].iter().any(|start| url.starts_with(start));
    if remotes.lines().filter_map(|line| line.split_once(' ')).all(|(_, url)| folder(url)) {
        return true;
    }
    failed.says("point to a known GitHub host")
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

/// Whether its branch has one of these worktrees.
fn is_here(pull: &Pull, trees: &str) -> bool {
    !pull.fork && trees.lines().any(|line| line.strip_prefix("branch refs/heads/") == Some(&pull.branch))
}

/// Look closer at the pull requests whose CI isn't right. That takes calls of their own, so only at those
/// with a worktree here.
fn settle(pulls: &mut [Pull]) {
    let mut trees = None;
    for pull in pulls.iter_mut().filter(|pull| pull.checks.are_unsure()) {
        if !is_here(pull, trees.get_or_insert_with(worktrees)) {
            continue;
        }
        if pull.checks.have_reruns() {
            let runs = github::runs(&["--commit", &pull.head]).unwrap_or_default();
            pull.checks.without_replaced(&runs.iter().collect::<Vec<_>>(), &pull.branch);
        }
        let never = |run: i64| github::jobs(run).is_ok_and(|jobs| never_ran(&jobs));
        pull.checks.never_ran = pull.checks.cancelled().is_some_and(|runs| runs.into_iter().all(never));
    }
}

/// CI from the workflow runs, for a token that can't read checks. It's one call for all pull requests.
/// Only if there are more runs than that gives, the topics it may lack runs of get a call each:
/// those whose commit is older than the list goes back, as no run is older than its commit.
fn read_runs(pulls: &mut [Pull]) {
    if pulls.is_empty() {
        return;
    }
    let Ok(runs) = github::runs(&[]) else { return };
    let cut = runs.len() >= RUNS;
    let back_to = runs.last().and_then(|run| run.made);
    let trees = if cut { worktrees() } else { String::new() };
    for pull in pulls {
        let its: Vec<&Run> = runs.iter().filter(|run| run.commit == pull.head).collect();
        if !cut || its.iter().any(|run| run.check.end.is_empty()) {
            pull.checks = Checks::of_runs(&its, &pull.branch);
        } else if is_here(pull, &trees) {
            let made = git(&["show", "-s", "--format=%ct", &pull.head]).parse::<f64>().ok();
            if made.zip(back_to).is_some_and(|(made, back_to)| made > back_to) {
                pull.checks = Checks::of_runs(&its, &pull.branch);
            } else if let Ok(its) = github::runs(&["--commit", &pull.head]) {
                pull.checks = Checks::of_runs(&its.iter().collect::<Vec<_>>(), &pull.branch);
            }
        }
    }
}
