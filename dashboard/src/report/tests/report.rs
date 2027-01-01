//! The report in a made-up world: what each row says, from what herdr, git and GitHub answer, and what changes as time
//! passes. With the real git it's in git.rs here, and in a real terminal in dashboard/tests/program/report.rs.

use crate::pane::{Around, Screen};
use crate::report::Report;
use crate::shown::Shown;
use crate::ui::draw::{paint, paint_plain, s};
use crate::ui::theme::OWN;
use crate::world::{and, checks, World, BEGIN, MAIN};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::{env, fs};

/// A workflow run of that commit.
fn run(id: i64, workflow: &str, commit: &str, status: &str, end: &str) -> Value {
    json!({"databaseId": id, "workflowName": workflow, "event": "pull_request", "headSha": commit, "status": status, "conclusion": end})
}

/// Runs of that commit, each of a workflow of its own and older than those before: its status and its end.
fn runs(w: &World, commit: &str, all: &[(&str, &str)]) {
    let mut runs = w.list("runs");
    for (status, end) in all {
        let n = runs.len() as i64;
        runs.push(run(900 - n, &format!("w{n}"), commit, status, end));
    }
}

/// Only these, all of the same workflow and of the commit sha-a: each with its end, or "" if it still runs.
fn replaced(w: &World, all: &[(i64, &str)]) {
    let one =
        |&(id, end): &(i64, &str)| run(id, "checks", "sha-a", if end.is_empty() { "in_progress" } else { "completed" }, end);
    *w.list("runs") = all.iter().map(one).collect();
}

/// A topic whose pull request is on the commit sha-<name>, for a token that can't read its checks.
fn unreadable(w: &World, name: &str, number: i64) {
    w.topic(&format!("w{number}"), &format!("feat/{name}"), "idle");
    w.open(&format!("feat/{name}"), number, json!({"headRefOid": format!("sha-{name}")}));
    w.with("no-checks");
}

/// A job of that run, as a check.
fn check_of(run: i64, end: &str) -> Value {
    json!({"conclusion": end, "detailsUrl": format!("https://github.com/example/app/actions/runs/{run}/job/7")})
}

/// The same in the workflow of replaced().
fn named(run: i64, end: &str) -> Value {
    and(check_of(run, end), json!({"workflowName": "checks"}))
}

/// A topic whose pull request has these checks, on the commit sha-a.
fn checked(w: &World, name: &str, number: i64, checks: &[Value]) {
    w.topic(&format!("w{number}"), &format!("feat/{name}"), "idle");
    w.open(&format!("feat/{name}"), number, json!({"headRefOid": "sha-a", "statusCheckRollup": checks}));
}

/// That run was cancelled, and each of its jobs got that many steps far.
fn cancelled(w: &World, run: i64, jobs: &[usize]) {
    let job = |steps: &usize| json!({"conclusion": "cancelled", "steps": vec![json!({"name": "a step"}); *steps]});
    *w.list(&format!("jobs-{run}")) = jobs.iter().map(job).collect();
}

/// The project has a workflow with that under `on:`.
fn workflow(w: &World, on: &str) {
    w.state().repos.get_mut("app").unwrap().workflow = format!("name: checks\non:\n{on}\njobs:\n");
}

fn remote(w: &World, address: &str) {
    address.clone_into(&mut w.state().repos.get_mut("app").unwrap().remote);
}

/// What a pull request has with the last commit of that branch.
fn at_head(w: &World, branch: &str, more: Value) -> Value {
    and(more, json!({"headRefOid": w.head(branch)}))
}

/// The lead of that branch has ended its turn with that, at the commit that it's at now, and its hook has written it down.
fn hands_over(w: &World, branch: &str, state: &str, words: Value) {
    let name = branch.replace('/', "-");
    let handover = and(json!({"state": state, "at": BEGIN, "turn": 1, "commit": w.head(branch)}), words);
    let turn = json!({"n": 1, "by": "coordinator", "began": BEGIN - 9.0, "ended": BEGIN, "how": "done"});
    let all = json!({"version": 1, "agent": name, "role": "lead", "pid": std::process::id(), "turn": turn, "handover": handover});
    w.notes(branch, &name, &all.to_string());
}

/// So that all of this holds for a real repository too: the same one is made, and asked the same.
#[test]
fn the_made_up_git_answers_as_the_real_one() {
    let mut w = World::new();
    let root = w.folder().to_string_lossy().into_owned();
    let git = |folder: &str, args: &[&str]| {
        let mut git = Command::new("git");
        for (name, _) in env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("GIT_")) {
            git.env_remove(name);
        }
        for (name, value) in [("CONFIG_GLOBAL", "/dev/null"), ("CONFIG_NOSYSTEM", "1"), ("COMMITTER_DATE", "1772409600 +0000")] {
            git.env(format!("GIT_{name}"), value);
        }
        let me = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
        let said = git.args(me).args(args).current_dir(folder).output().unwrap();
        said.status.success().then(|| String::from_utf8(said.stdout).unwrap())
    };
    let app = format!("{root}/code/app");
    let main = |args: &[&str]| git(&app, args).unwrap_or_else(|| panic!("git {args:?}")).trim().to_owned();
    workflow(&w, "  pull_request:");
    w.write("code/app/.github/workflows/checks.yml", &w.state().repos["app"].workflow);
    main(&["init", "-q"]);
    main(&["symbolic-ref", "HEAD", "refs/heads/main"]);
    main(&["add", "."]);
    main(&["commit", "-qm", "first"]);
    main(&["remote", "add", "origin", &w.state().repos["app"].remote]);
    main(&["update-ref", "refs/remotes/origin/main", "main"]);
    main(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    for (space, branch) in [("w1", "feat/x"), ("w2", "fix/y")] {
        w.topic(space, branch, "idle");
        let path = format!("{root}/worktrees/app/{}", branch.replace('/', "-"));
        main(&["worktree", "add", "-q", "-b", branch, &path]);
    }
    // One without a commit yet.
    w.topic("w3", "feat/new", "idle");
    w.branch("feat/new", |branch| branch.head.clear());
    let path = format!("{root}/worktrees/app/feat-new");
    main(&["worktree", "add", "-q", "--detach", &path]);
    git(&path, &["checkout", "-q", "--orphan", "feat/new"]).unwrap();
    w.mark("feat/new", "coordHold", "true");
    main(&["config", "branch.feat/new.coordHold", "true"]);
    w.commit("feat/x");
    w.push("feat/x");
    git(&format!("{root}/worktrees/app/feat-x"), &["commit", "-q", "--allow-empty", "-m", "work"]).unwrap();
    main(&["update-ref", "refs/remotes/origin/feat/x", "feat/x"]);
    for (name, value) in [("coordMergeWords", "ship it"), ("coordReview", "you")] {
        w.mark("feat/x", name, value);
        main(&["config", &format!("branch.feat/x.{name}"), value]);
    }
    main(&["config", "coord.queue", "abc"]);
    w.queue(&json!([{"branch": "fix/late", "at": 1}]));
    // All that quiet.sh and the report ask: with CI to look closer at, with more runs than fit in a list, and without GitHub.
    w.notes("feat/x", "feat-x", r#"{"version": 1, "user_wrote": 1}"#);
    assert_eq!(crate::quiet::lines().unwrap().len(), 3);
    // And the hook: one that is held, and one that isn't, or has other marks.
    for (branch, held) in [("feat/new", Some("true")), ("feat/x", None), ("fix/y", None)] {
        let path = format!("{root}/worktrees/app/{}", branch.replace('/', "-"));
        assert_eq!(crate::ask::git::At(&path).mark(branch, "coordHold").as_deref(), held);
        assert_eq!(crate::ask::git::at(&path).0, branch);
    }
    // And handover.sh: what isn't committed, and how two commits stand to each other.
    let tree = |branch: &str| format!("{root}/worktrees/app/{branch}");
    let (x, y) = (tree("feat-x"), tree("fix-y"));
    let git_x = crate::ask::git::At(&x);
    assert_eq!(git_x.changed().unwrap(), 0);
    w.write("worktrees/app/fix-y/new", "");
    w.says("uncommitted", "?? new\n");
    assert_eq!(crate::ask::git::At(&y).changed().unwrap(), 1);
    assert!(git_x.has_remote());
    let x = w.head("feat/x");
    assert_eq!([(MAIN, &*x), (&x, &x), (&x, MAIN)].map(|(from, to)| git_x.is_in(from, to)), [true, true, false]);
    assert_eq!([(MAIN, &*x), (&x, &x), (&x, MAIN)].map(|(from, to)| git_x.count(from, to)), [1, 0, 0]);
    let head = w.head("feat/x");
    w.state().made.insert(head, 1_772_409_600);
    w.open("feat/x", 1, at_head(&w, "feat/x", checks("CANCELLED")));
    w.report(80, 22);
    runs(&w, "sha-other", &[("completed", "success"); 100]);
    w.with("no-checks");
    w.report(80, 22);
    w.with("not-github");
    w.report(80, 22);
    // And that a review asks, and has it keep. What a branch changes is for dashboard/tests/real/review.rs.
    let common = w.common();
    let repo = crate::ask::git::At(&common);
    for name in [
        "refs/heads/main",
        "refs/heads/feat/x",
        "refs/remotes/origin/feat/x",
        "refs/heads/fix/y",
        "refs/remotes/origin/fix/y",
        "refs/heads/no",
    ] {
        repo.commit(name);
    }
    for commit in ["feat/x@1", MAIN, "0123456789012345678901234567890123456789"] {
        repo.has_commit(commit).unwrap();
        repo.is_in(MAIN, commit);
        repo.is_in(commit, MAIN);
    }
    for name in ["feat/x", "a b", "a..b", "-x", "x~1", "a:b", "ü"] {
        crate::ask::git::is_name(name);
    }
    for (name, value) in [("coordChecked", Some("feat/x@1")), ("coordReview", None), ("coordHold", None)] {
        repo.set_mark("feat/x", name, value).unwrap();
        repo.mark("feat/x", name);
    }
    crate::ask::git::At(&w.tree("feat/x")).set_mark("fix/y", "coordLead", Some("feat-x")).unwrap();
    repo.mark("fix/y", "coordlead");
    repo.run(&["remote", "get-url", "origin"]).unwrap();
    crate::ask::git::run(&["branch", "--show-current"]).unwrap();
    let commits = [(MAIN, main(&["rev-parse", "main"])), ("feat/x@1", main(&["rev-parse", "feat/x"]))];
    let sorted = |text: Option<String>| -> Option<Vec<String>> {
        let mut lines: Vec<String> = text?.lines().map(str::to_owned).collect();
        lines.sort();
        Some(lines)
    };
    let mut asked = HashSet::new();
    for (args, made_up) in std::mem::take(&mut w.state().git) {
        // What was committed on a branch is only asked of the real one, in git.rs.
        if args.iter().any(|arg| arg == "reflog") || !asked.insert(args.clone()) {
            continue;
        }
        let real = |arg: &str| {
            let name = arg.strip_suffix("^{commit}").unwrap_or(arg);
            commits.iter().find(|(its, _)| name == *its).map_or(arg.to_owned(), |(_, commit)| arg.replace(name, commit))
        };
        let real = |arg: &String| arg.split("..").map(real).collect::<Vec<_>>().join(".."); // also from one to the other
        let args: Vec<String> = args.iter().map(real).collect();
        let real = git(&app, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let real = real.map(|real| commits.iter().fold(real, |real, (name, commit)| real.replace(commit, name)));
        // The first worktree is the main checkout. The order of all else says nothing.
        let first = |text: &Option<String>| {
            text.as_ref().filter(|_| args[0] == "worktree").map(|text| text.lines().next().map(str::to_owned))
        };
        assert_eq!(first(&made_up), first(&real));
        assert_eq!(sorted(made_up), sorted(real), "git {args:?}");
    }
    assert!(asked.len() >= 50, "{asked:?}");
}

/// Without GitHub, what is committed on a branch is there to check. A new one can have no commit at all.
#[test]
fn a_branch_without_a_commit_has_nothing_to_check() {
    let mut w = World::new();
    w.with("not-github");
    for (space, branch) in [("w1", "feat/x"), ("w2", "feat/new")] {
        w.topic(space, branch, "idle");
        w.commit(branch);
    }
    w.branch("feat/new", |branch| branch.head.clear());
    w.report(80, 22);
    w.row_has("feat-x", "to check ");
    w.row_has("feat-new", "idle ");
}

// --- CI ---

#[test]
fn ci_and_review_show_as_they_are() {
    let mut w = World::new();
    for (n, name) in ["a", "b", "c", "d", "e"].iter().enumerate() {
        w.topic(&format!("w{n}"), &format!("feat/{name}"), "idle");
    }
    w.open("feat/a", 1, checks("FAILURE"));
    w.open("feat/b", 2, checks(""));
    w.open("feat/c", 3, and(checks("SUCCESS"), json!({"reviewDecision": "CHANGES_REQUESTED"})));
    w.open("feat/d", 4, json!({}));
    w.merged("feat/e", 5, json!({}));
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━✗─○─○  0m  #1");
    w.row_ends("feat-b", "●━●━◉─○─○  0m  #2");
    w.row_ends("feat-c", "●━●━●━✗─○  0m  #3");
    w.row_ends("feat-d", "●━●─?─○─○  0m  #4");
    w.row_ends("feat-e", "●━●━●━●━●  0m  #5");
}

/// The cross in front of the name is one too, but here it's about the line of dots.
#[test]
fn failed_ci_is_a_red_cross() {
    for (end, red) in [("FAILURE", true), ("SUCCESS", false), ("", false)] {
        let w = World::new();
        w.topic("w1", "feat/x", "idle");
        w.open("feat/x", 1, checks(end));
        let report = w.opens();
        w.passes(5);
        let rows = report.frame(113, 22, &OWN, None);
        let row = rows.iter().find(|row| paint_plain(row, 113).contains(" feat-x ")).unwrap();
        let after_its_label = &row[6..];
        let of = |dot: &str| after_its_label.iter().filter(|piece| **piece == s(dot, OWN.red)).count();
        assert_eq!(["✗", "●", "◉", "○", "━"].map(of), [usize::from(red), 0, 0, 0, 0], "{end}");
    }
}

#[test]
fn without_the_checks_ci_is_what_the_workflow_runs_say() {
    let mut w = World::new();
    for (n, name) in ["a", "b", "c", "d", "e", "f", "g"].iter().enumerate() {
        unreadable(&w, name, n as i64 + 1);
    }
    runs(&w, "sha-a", &[("in_progress", "")]);
    runs(&w, "sha-b", &[("completed", "success"), ("completed", "skipped"), ("completed", "neutral")]);
    runs(&w, "sha-c", &[("completed", "failure")]);
    runs(&w, "sha-d", &[("completed", "success"), ("completed", "failure"), ("completed", "success")]);
    runs(&w, "sha-e", &[("completed", "success"), ("queued", ""), ("completed", "failure")]);
    runs(&w, "sha-g", &[("completed", "cancelled")]);
    runs(&w, "sha-old", &[("completed", "failure")]); // of no pull request
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━◉─○─○  0m  #1"); // running
    w.row_ends("feat-b", "●━●━●━◉─○  0m  #2"); // passed
    w.row_ends("feat-c", "●━●━✗─○─○  0m  #3"); // failed
    w.row_ends("feat-d", "●━●━✗─○─○  0m  #4"); // one of several failed
    w.row_ends("feat-e", "●━●━◉─○─○  0m  #5"); // one of several still runs
    w.row_ends("feat-f", "●━●─○─○─○  0m  #6"); // no runs
    w.row_ends("feat-g", "●━●━✗─○─○  0m  #7"); // cancelled
    assert_eq!(w.called("gh run list"), 1);
    w.lacks("can't read GitHub");
}

#[test]
fn a_run_cancelled_before_it_began_did_not_fail_and_did_not_pass() {
    let mut w = World::new();
    cancelled(&w, 81, &[0, 0]);
    cancelled(&w, 82, &[0, 3]);
    checked(&w, "a", 1, &[check_of(81, "CANCELLED"), check_of(81, "CANCELLED"), check_of(80, "SUCCESS")]);
    checked(&w, "b", 2, &[check_of(82, "CANCELLED")]); // it ran for three steps
    checked(&w, "c", 3, &[check_of(81, "CANCELLED"), check_of(80, "FAILURE")]);
    checked(&w, "d", 4, &[check_of(81, "CANCELLED"), check_of(80, "")]);
    checked(&w, "e", 5, &[check_of(89, "CANCELLED")]); // gh can't read its jobs
    checked(&w, "f", 6, &[json!({"conclusion": "CANCELLED", "detailsUrl": "https://example.com/7"})]);
    w.open("feat/elsewhere", 7, json!({"statusCheckRollup": [check_of(99, "CANCELLED")]}));
    w.report(80, 22);
    w.row_has("feat-a", "⊘ feat-a");
    w.row_ends("feat-a", "CI not run   ●━●━⊘─○─○  0m  #1");
    w.row_ends("feat-b", "CI failed    ●━●━✗─○─○  0m  #2");
    w.row_ends("feat-c", "CI failed    ●━●━✗─○─○  0m  #3");
    w.row_ends("feat-d", "CI running   ●━●━◉─○─○  0m  #4");
    w.row_ends("feat-e", "CI failed    ●━●━✗─○─○  0m  #5");
    w.row_ends("feat-f", "CI failed    ●━●━✗─○─○  0m  #6");
    // A call for each run, and none for a pull request without a worktree here.
    let calls = |run| w.called(&format!("gh run view {run} --json jobs"));
    assert_eq!((calls(81), calls(82), calls(89), w.called("gh run view")), (1, 1, 1, 3));
    w.chat();
    w.has("- **feat-a**: CI not run · #1\n");
    w.has("- **feat-b**: CI failed · #2\n");
    // A worker that is at it is work too.
    w.in_tab("w1", 2, "feat-a-ci", "working");
    w.in_tab("w2", 2, "feat-b-ci", "working");
    w.report(80, 22);
    w.row_has("feat-a", "▸ feat-a");
    w.row_ends("feat-a", "working      ●━●━⊘━○─○  0m  #1  +1");
    w.row_has("feat-b", "▸ feat-b");
    w.row_ends("feat-b", "fixing CI    ●━●━✗━○─○  0m  #2  +1");
}

#[test]
fn a_cancelled_workflow_run_is_told_apart_without_the_checks_too() {
    let mut w = World::new();
    for (n, name) in ["a", "b", "c"].iter().enumerate() {
        unreadable(&w, name, n as i64 + 1);
    }
    *w.list("runs") = vec![
        run(81, "one", "sha-a", "completed", "cancelled"),
        run(81, "two", "sha-a", "completed", "success"),
        run(82, "one", "sha-b", "completed", "cancelled"),
        run(83, "one", "sha-c", "completed", "cancelled"),
        run(83, "two", "sha-c", "in_progress", ""),
    ];
    cancelled(&w, 81, &[0]);
    cancelled(&w, 82, &[1]);
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━⊘─○─○  0m  #1");
    w.row_ends("feat-b", "●━●━✗─○─○  0m  #2");
    w.row_ends("feat-c", "●━●━◉─○─○  0m  #3");
    assert_eq!(w.called("gh run view 83"), 0);
}

#[test]
fn only_the_last_run_of_a_workflow_counts() {
    let mut w = World::new();
    replaced(&w, &[(90, "SUCCESS"), (81, "CANCELLED"), (80, "FAILURE")]);
    checked(&w, "a", 1, &[named(80, "FAILURE"), named(90, "SUCCESS")]);
    checked(&w, "b", 2, &[named(81, "CANCELLED"), named(90, "SUCCESS")]);
    checked(&w, "c", 3, &[named(80, "FAILURE"), named(90, "SUCCESS"), json!({"conclusion": "FAILURE"})]); // one that isn't GitHub's own
    checked(&w, "d", 4, &[named(80, "FAILURE"), named(80, "SUCCESS")]); // two jobs of the same run
    checked(&w, "e", 5, &[named(90, "SUCCESS"), named(90, "SUCCESS")]);
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━●━◉─○  0m  #1");
    w.row_ends("feat-b", "●━●━●━◉─○  0m  #2");
    w.row_ends("feat-c", "●━●━✗─○─○  0m  #3");
    w.row_ends("feat-d", "●━●━✗─○─○  0m  #4");
    w.row_ends("feat-e", "●━●━●━◉─○  0m  #5");
    assert_eq!(w.called("gh run list"), 3, "for a, b and c");
    assert_eq!(w.called("gh run view"), 0);
    // Runs of the same workflow for another event count too, as they do for may-merge.sh. So 90 replaces none, and the
    // cancelled 81 is the last one of the others, though a has no check of it.
    w.list("runs")[0]["event"] = json!("push");
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━✗─○─○  0m  #1");
    w.row_ends("feat-b", "●━●━✗─○─○  0m  #2");
    // The last run may have no checks yet, or never get any. It counts all the same.
    replaced(&w, &[(95, ""), (90, "SUCCESS"), (80, "FAILURE")]);
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━◉─○─○  0m  #1");
    replaced(&w, &[(95, "FAILURE"), (90, "SUCCESS"), (80, "FAILURE")]);
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━✗─○─○  0m  #1");
    // Nor is it done once its first job has passed: the next one has a check only when it begins.
    replaced(&w, &[(90, ""), (80, "FAILURE")]);
    w.report(80, 22);
    w.row_ends("feat-a", "CI running   ●━●━◉─○─○  0m  #1");
    // And if gh can't say, none is taken for replaced.
    w.with("no-runs");
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━✗─○─○  0m  #1");
}

/// As when a new branch begins at the commit of another one, and its next push ends the run there.
#[test]
fn another_branchs_run_of_the_same_commit_does_not_count() {
    let mut w = World::new();
    replaced(&w, &[(95, "CANCELLED"), (90, "SUCCESS")]);
    for (run, branch) in w.list("runs").iter_mut().zip(["feat/other", "feat/a"]) {
        (run["headBranch"], run["event"]) = (json!(branch), json!("push"));
    }
    checked(&w, "a", 1, &[named(95, "CANCELLED"), named(90, "SUCCESS")]);
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━●━◉─○  0m  #1");
    // Also for a token that can't read checks.
    w.with("no-checks");
    workflow(&w, "  pull_request:");
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━●━◉─○  0m  #1");
}

#[test]
fn only_the_last_run_counts_without_the_checks_too() {
    let mut w = World::new();
    workflow(&w, "  pull_request:");
    unreadable(&w, "a", 1);
    for (all, bar) in [
        ([(90, "SUCCESS"), (80, "FAILURE")], "●━●━●━◉─○  0m  #1"),
        ([(90, ""), (80, "FAILURE")], "●━●━◉─○─○  0m  #1"),
        ([(90, "FAILURE"), (80, "SUCCESS")], "●━●━✗─○─○  0m  #1"),
    ] {
        replaced(&w, &all);
        w.report(80, 22);
        w.row_ends("feat-a", bar);
    }
}

#[test]
fn without_the_runs_either_ci_is_unknown() {
    let mut w = World::new();
    unreadable(&w, "a", 1);
    w.with("no-runs");
    w.report(80, 22); // nothing says that there's any
    w.row_ends("feat-a", " ●━━━━━━━●━━━━━━━◉───────○  0m  #1");
    workflow(&w, "  pull_request:");
    w.report(80, 22);
    w.row_ends("feat-a", "●━●─?─○─○  0m  #1");
    w.lacks("can't read GitHub");
}

#[test]
fn runs_that_do_not_fit_in_one_list_are_asked_for_by_commit() {
    let mut w = World::new();
    for (n, name) in ["half", "old", "none", "busy"].iter().enumerate() {
        unreadable(&w, name, n as i64 + 1);
    }
    w.open("feat/elsewhere", 5, json!({"headRefOid": "sha-elsewhere"})); // no worktree: no topic
                                                                         // One made after the oldest run of the list: that one has all its runs.
    unreadable(&w, "new", 6);
    w.state().made.insert("sha-new".to_owned(), 1_772_409_600); // 2026-03-02
    runs(&w, "sha-new", &[("completed", "success")]);
    runs(&w, "sha-half", &[("completed", "success")]);
    runs(&w, "sha-busy", &[("in_progress", "")]);
    for _ in 0..97 {
        runs(&w, "sha-other", &[("completed", "success")]);
    }
    runs(&w, "sha-half", &[("completed", "failure")]); // past the end of the list, and others are between the two
    runs(&w, "sha-old", &[("completed", "success")]);
    for run in w.list("runs").iter_mut() {
        run["createdAt"] = json!("2026-03-01T00:00:00Z");
    }
    w.report(80, 22);
    w.row_ends("feat-half", "●━●━✗─○─○  0m  #1");
    w.row_ends("feat-old", "●━●━●━◉─○  0m  #2");
    w.row_ends("feat-none", "●━●─○─○─○  0m  #3");
    w.row_ends("feat-busy", "●━●━◉─○─○  0m  #4");
    w.row_ends("feat-new", "●━●━●━◉─○  0m  #6");
    let asked: Vec<String> = w.calls().iter().filter_map(|call| Some(call.split_once("--commit ")?.1.to_owned())).collect();
    assert_eq!(asked, ["sha-half", "sha-old", "sha-none"]);
    assert_eq!(w.called("gh run list"), 4, "the list, and those");
}

#[test]
fn a_token_that_reads_checks_does_not_ask_for_runs() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.open("feat/a", 1, checks("SUCCESS"));
    runs(&w, "sha-a", &[("completed", "failure")]);
    w.report(80, 22);
    w.row_ends("feat-a", "●━●━●━◉─○  0m  #1");
    assert_eq!((w.called("gh run list"), w.called("gh ")), (0, 2));
}

#[test]
fn the_bar_has_the_steps_of_the_project() {
    let mut w = World::new();
    w.settings("- Merge: me");
    w.topic("w1", "feat/a", "working");
    w.topic("w2", "feat/b", "idle");
    w.topic("w3", "feat/c", "idle");
    // Without CI, whether its pull requests can be read or not.
    w.open("feat/b", 2, json!({"statusCheckRollup": []}));
    w.merged("feat/c", 3, json!({"statusCheckRollup": []}));
    w.report(113, 22);
    w.has("work    PR      review  merged");
    w.lacks("CI");
    w.row_ends("feat-a", " ◉━━━━━━━○───────○───────○  0m");
    w.row_ends("feat-b", " ●━━━━━━━●━━━━━━━◉───────○  0m  #2");
    w.row_ends("feat-c", " ●━━━━━━━●━━━━━━━●━━━━━━━●  0m  #3");
    w.chat();
    w.has("- **feat-b**: to check · #2\n");
    w.has("- **feat-a**: working · no pull request yet");
    w.lacks("CI");
    // It gets a workflow for releases: still none. Then one for pull requests, and no run has begun.
    workflow(&w, "  push:\n    tags: [\"v*\"]");
    w.report(113, 22);
    w.has("work    PR      review  merged");
    workflow(&w, "  pull_request:");
    w.report(113, 22);
    w.has("work    PR      CI      review  merged");
    w.row_ends("feat-b", " ●━━━━━━━●───────○───────○───────○  0m  #2");
    w.with("gh-down");
    w.report(113, 22);
    w.has("work    PR      CI      review  merged");
    w.has("gh can't read GitHub");
}

/// Else it would say that there is none.
#[test]
fn a_pull_request_that_cant_be_read_is_unknown_in_the_chat() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    w.with("gh-down");
    w.chat();
    w.has("gh can't read GitHub");
    w.has("- **feat-a**: working · pull request unknown");
    w.lacks("no pull request yet");
    // The next one that can read it knows.
    w.without("gh-down");
    w.chat();
    w.has("- **feat-a**: working · no pull request yet");
}

#[test]
fn ci_that_leaves_no_file_is_known_by_its_checks() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    w.topic("w2", "feat/b", "idle");
    w.open("feat/b", 2, json!({"statusCheckRollup": []}));
    w.report(70, 22);
    w.row_ends("feat-a", " ◉━○─○─○  0m");
    w.merged("feat/old", 1, checks("SUCCESS")); // one merged before had some
    w.report(70, 22);
    w.row_ends("feat-a", " ◉━○─○─○─○  0m");
}

#[test]
fn each_topic_is_one_row_under_the_stage_names() {
    let mut w = World::new();
    w.settings("- Merge: me");
    w.topic("w1", "feat/x", "working");
    w.topic("w2", "fix/y", "done");
    w.open("fix/y", 12, checks("SUCCESS"));
    w.merged("feat/old", 11, json!({"title": "feat: old"}));
    w.report(113, 22);
    w.has("2 open · 1 recently merged");
    assert_eq!(w.out.matches("work    PR      CI      review  merged").count(), 1);
    assert_eq!(w.row("feat-x"), "▌ ▸ feat-x        working      ◉━━━━━━━○───────○───────○───────○  0m");
    assert_eq!(w.row("fix-y"), "▌ ✓ fix-y         to check     ●━━━━━━━●━━━━━━━●━━━━━━━◉───────○  0m  #12");
    w.in_order(&["work    PR", "feat-x", "fix-y", "merged", "#11", "feat: old"]);
}

#[test]
fn the_bar_fills_from_left_to_right() {
    let mut w = World::new();
    for (n, end) in ["", "FAILURE", "SUCCESS"].iter().enumerate() {
        let (n, branch) = (n as i64 + 1, format!("feat/t{}", n + 1));
        w.topic(&format!("w{n}"), &branch, "idle");
        w.reviewed(&branch);
        w.open(&branch, n, at_head(&w, &branch, checks(end)));
    }
    w.topic("w4", "feat/t4", "idle");
    w.reviewed("feat/t4");
    w.open("feat/t4", 4, at_head(&w, "feat/t4", json!({"statusCheckRollup": []})));
    w.topic("w5", "feat/t5", "idle");
    w.open("feat/t5", 5, and(checks(""), json!({"reviewDecision": "APPROVED"})));
    w.topic("w6", "feat/t6", "idle");
    w.open("feat/t6", 6, and(checks(""), json!({"reviewDecision": "CHANGES_REQUESTED"})));
    w.topic("w7", "feat/t7", "working");
    w.reviewed("feat/t7");
    w.report(80, 22);
    w.row_has("feat-t1", " ●━●━◉─○─○  ");
    w.row_has("feat-t2", " ●━●━✗─○─○  ");
    w.row_has("feat-t3", " ●━●━●━●─○  ");
    w.row_has("feat-t4", " ●━●─○─○─○  ");
    w.row_has("feat-t5", " ●━●━◉─○─○  ");
    w.row_has("feat-t6", " ●━●━◉─✗─○  "); // what went wrong still shows
    w.row_has("feat-t7", " ◉━○─○─○─○  ");
    w.chat();
    w.has("- **feat-t1**: CI running · #1\n");
}

// --- Whose turn it is ---

#[test]
fn the_review_fills_for_the_last_commit_only() {
    let mut w = World::new();
    for (n, (name, status)) in
        [("a", "idle"), ("b", "idle"), ("c", "idle"), ("d", "idle"), ("e", "working"), ("f", "idle")].iter().enumerate()
    {
        w.topic(&format!("w{}", n + 1), &format!("feat/{name}"), status);
    }
    w.commit("feat/a");
    for branch in ["feat/a", "feat/b", "feat/d", "feat/e"] {
        w.reviewed(branch);
    }
    w.commit("feat/b"); // one commit later
    w.runs(700, 1, "claude");
    w.labelled("w4", 700); // and it's reviewed again
    for (n, branch) in ["feat/a", "feat/b", "feat/c", "feat/d", "feat/e"].iter().enumerate() {
        w.open(branch, n as i64 + 1, at_head(&w, branch, checks("SUCCESS")));
    }
    w.open("feat/f", 6, and(checks("SUCCESS"), json!({"reviewDecision": "APPROVED"})));
    w.commit("feat/e"); // not pushed
    w.reviewed("feat/e");
    w.passed("feat/c"); // the final check is a look at it too
    w.report(80, 22);
    w.row_has("feat-a", "to check     ●━●━●━●─○");
    w.row_has("feat-b", "to check     ●━●━●━◉─○");
    w.row_has("feat-c", "your review  ●━●━●━●─○");
    w.row_has("feat-d", "reviewing    ●━●━●━◉━○");
    w.row_has("feat-e", "working      ●━●━●━◉━○");
    w.row_has("feat-f", "to check     ●━●━●━●─○");
    w.chat();
    w.has("- **feat-a**: to check · #1 CI passed, reviewed");
    w.has("- **feat-b**: to check · #2 CI passed\n");
    w.has("- **feat-c**: your review · #3 CI passed, reviewed");
    w.has("- **feat-f**: to check · #6 CI passed, approved");
    // The same without GitHub.
    w.with("not-github");
    w.report(113, 30);
    w.row_has("feat-a", "to check     ●━━━━━━━●───────○");
    w.row_has("feat-b", "to check     ●━━━━━━━◉───────○");
    w.without("not-github");
    // Where the user wants no review by agents, only theirs is one.
    w.settings("- Review: none");
    w.report(80, 22);
    w.row_has("feat-c", "your review  ●━●━●━◉─○");
}

#[test]
fn reviews_for_the_user_come_after_blocked_and_before_working() {
    let mut w = World::new();
    w.settings("- Merge: me");
    for (space, branch, status) in
        [("w1", "feat/a", "idle"), ("w2", "feat/b", "working"), ("w3", "feat/z", "idle"), ("w4", "feat/y", "blocked")]
    {
        w.topic(space, branch, status);
    }
    w.open("feat/z", 1, checks("SUCCESS"));
    w.mark("feat/z", "coordReview", "you");
    w.passed("feat/z");
    w.report(113, 22);
    w.in_order(&["feat-y", "needs you", "feat-z", "your review", "feat-b", "working", "feat-a", "idle"]);
    w.report(113, 3);
    w.has("+4 more, 2 waiting on you");
}

#[test]
fn the_users_own_review_has_a_label() {
    let mut w = World::new();
    w.settings("- Merge: me");
    let topics = [
        ("a", "idle"),
        ("b", "idle"),
        ("c", "done"),
        ("d", "idle"),
        ("e", "working"),
        ("f", "blocked"),
        ("g", "idle"),
        ("h", "idle"),
    ];
    for (n, (name, status)) in topics.iter().enumerate() {
        let (n, branch) = (n as i64 + 1, format!("feat/{name}"));
        w.topic(&format!("w{n}"), &branch, status);
        if *name != "b" {
            w.mark(&branch, "coordReview", "you"); // b isn't marked as the user's
        }
        let end = match *name {
            "c" => "", // not its turn yet: checks still run
            "d" => "FAILURE",
            _ => "SUCCESS",
        };
        if *name != "h" {
            // h has no pull request
            w.open(&branch, n, if *name == "g" { and(checks(end), json!({"reviewDecision": "APPROVED"})) } else { checks(end) });
            w.passed(&branch);
        }
    }
    w.report(113, 40);
    w.row_has("feat-a", " your review  ●");
    w.row_has("feat-c", " CI running   ●");
    // feat/g is approved, so it's theirs to merge. The other green one is the coordinator's to merge.
    let yours: Vec<&str> =
        w.out.lines().filter(|line| line.contains("your review")).filter_map(|line| line.split_whitespace().nth(2)).collect();
    assert_eq!(yours, ["feat-a", "feat-g"]);
    w.row_has("feat-b", " to merge     ●");
    w.row_has("feat-h", " idle  ");
}

/// Never only "idle" or "done", once there's a green pull request.
#[test]
fn a_finished_topic_says_whose_turn_it_is() {
    let mut w = World::new();
    w.settings("- Merge: you");
    for n in 1..=6 {
        let branch = format!("feat/t{n}");
        w.topic(&format!("w{n}"), &branch, "done");
        w.commit(&branch);
        w.open(&branch, n, at_head(&w, &branch, checks("SUCCESS")));
        if n != 1 && n != 3 {
            w.passed(&branch);
        }
    }
    w.commit("feat/t2"); // only an older commit is checked, and the last one is pushed
    let head = w.head("feat/t2");
    w.list("pulls")[1]["headRefOid"] = json!(head);
    w.mark("feat/t3", "coordSentBack", &w.head("feat/t3"));
    w.mark("feat/t5", "coordMergeWords", "ship it");
    w.mark("feat/t6", "coordHold", "true");
    w.report(80, 30);
    for n in 1..=3 {
        assert!(w.row(&format!("feat-t{n}")).starts_with(&format!("▌ ✓ feat-t{n}       to check     ●")), "{}", w.out);
    }
    assert!(w.row("feat-t5").starts_with("▌ ✓ feat-t5       to merge     ●"), "{}", w.out);
    w.row_has("feat-t4", " your review  ");
    w.row_has("feat-t6", " on hold      ");
    w.in_order(&["feat-t4", "feat-t6", "feat-t1", "feat-t2", "feat-t3", "feat-t5"]);
    w.has("no coordinator is running");
    // It runs in a worktree of the repo too.
    w.topic("wC", "app-coord", "idle");
    w.report(80, 30);
    w.lacks("no coordinator is running");
    w.lacks("app-coord");
    // Where it's the coordinator that merges, nothing is the user's.
    w.settings("- Merge: me");
    w.report(80, 30);
    w.row_has("feat-t4", " to merge     ");
}

#[test]
fn with_merge_you_every_open_pull_request_is_the_users() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.open("feat/a", 1, checks("SUCCESS"));
    w.passed("feat/a");
    w.report(113, 22);
    w.has("your review"); // not set: you is the default
    w.settings("- Merge: you");
    w.report(113, 22);
    w.has("your review");
    w.settings("- Merge: me");
    w.report(113, 22);
    w.lacks("your review");
    w.has("to merge");
}

#[test]
fn a_row_says_more_exactly_what_goes_on() {
    let mut w = World::new();
    w.runs(700, 1, "claude");
    for (space, name, status, number, end) in [
        ("w1", "a", "working", 1, ""),
        ("w2", "b", "working", 2, "FAILURE"),
        ("w3", "c", "done", 3, ""),
        ("w4", "d", "idle", 4, "FAILURE"),
        ("w5", "e", "done", 5, "SUCCESS"),
        ("w6", "f", "done", 6, "FAILURE"),
        ("w7", "g", "working", 0, ""), // these two have no pull request
        ("w8", "h", "done", 8, "SUCCESS"),
        ("w9", "i", "working", 9, "FAILURE"),
        ("wA", "j", "blocked", 0, ""),
    ] {
        w.topic(space, &format!("feat/{name}"), status);
        if number > 0 {
            w.open(&format!("feat/{name}"), number, checks(end));
        }
        if "ghij".contains(name) {
            w.labelled(space, 700);
        }
    }
    w.passed("feat/e");
    w.in_tab("w6", 2, "feat-f-tests", "working"); // a worker is at it
    w.report(80, 30);
    for (name, row) in [
        ("feat-a", "▌ ▸ feat-a        working      "),
        ("feat-b", "▌ ▸ feat-b        fixing CI    ●━●━✗━○─○"),
        ("feat-c", "▌ ▸ feat-c        CI running   ●━●━◉─○─○"),
        ("feat-d", "▌ ✗ feat-d        CI failed    ●━●━✗─○─○"),
        ("feat-e", "▌ ✓ feat-e        your review  ●━●━●━●─○"),
        ("feat-f", "▌ ▸ feat-f        fixing CI    ●━●━✗━○─○  0m  #6  +1"),
        ("feat-g", "▌ ▸ feat-g        reviewing    ◉━○─○─○─○"),
        ("feat-h", "▌ ▸ feat-h        reviewing    ●━●━●━◉━○"),
        ("feat-i", "▌ ▸ feat-i        reviewing    ●━●━✗━○─○"),
        ("feat-j", "▌ ! feat-j        needs you    "),
    ] {
        assert!(w.row(name).starts_with(row), "{row}\n{}", w.out);
    }
    // What the user has to do, what goes on by itself, and the rest. What failed isn't the user's.
    w.has("1 needs you");
    w.in_order(&["feat-j", "feat-e", "feat-a", "feat-b", "feat-c", "feat-f", "feat-g", "feat-h", "feat-i", "feat-d"]);
    w.chat();
    w.in_order(&[
        "1 needs you",
        "- **feat-j**: needs you",
        "- **feat-e**: your review · #5 CI passed, reviewed",
        "- **feat-a**: working · #1 CI running",
        "- **feat-b**: fixing CI · #2 CI failed",
        "- **feat-c**: CI running · #3\n",
        "- **feat-f**: fixing CI · #6 CI failed · +1 worker",
        "- **feat-g**: reviewing · no pull request yet",
        "- **feat-h**: reviewing · #8 CI passed",
        "- **feat-i**: reviewing · #9 CI failed",
        "- **feat-d**: CI failed · #4",
    ]);
}

#[test]
fn a_topic_whose_worker_is_at_it_is_not_finished() {
    let mut w = World::new();
    for (space, branch, number, end) in [("w1", "feat/a", 1, "SUCCESS"), ("w2", "feat/b", 2, "")] {
        w.topic(space, branch, "idle");
        w.in_tab(space, 2, &format!("{}-docs", branch.replace('/', "-")), "working");
        w.open(branch, number, checks(end));
        w.passed(branch);
    }
    w.report(113, 22);
    w.row_has("feat-a", "▸ feat-a        working      ●");
    w.row_has("feat-b", "▸ feat-b        CI running   ●"); // that is what its lead waits for
}

#[test]
fn without_a_lead_ci_is_still_told() {
    let mut w = World::new();
    w.settings("- Merge: me");
    for (n, end) in ["", "FAILURE", "SUCCESS"].iter().enumerate() {
        w.space(&format!("w{n}"), &format!("feat/t{n}"));
        w.open(&format!("feat/t{n}"), n as i64 + 1, checks(end));
    }
    w.report(80, 22);
    w.row_has("feat-t0", " CI running  ");
    w.row_has("feat-t1", " CI failed  ");
    w.row_has("feat-t2", " to check     ");
}

#[test]
fn while_tests_run_the_row_says_so() {
    let mut w = World::new();
    for (space, branch, status) in [
        ("w1", "feat/a", "working"),
        ("w2", "feat/b", "idle"),
        ("w3", "feat/c", "idle"), // the lead's turn is over, and they go on
        ("w4", "feat/d", "blocked"),
        ("w5", "feat/e", "idle"),
        ("w6", "feat/f", "working"),
        ("w7", "feat/g", "working"),
    ] {
        w.topic(space, branch, status);
    }
    w.in_tab("w2", 2, "feat-b-docs", "working");
    w.runs(700, 1, "claude");
    w.labelled("w5", 700);
    for (number, branch) in [(3, "feat/c"), (4, "feat/d"), (5, "feat/e")] {
        w.open(branch, number, checks("SUCCESS"));
    }
    w.open("feat/f", 6, checks("FAILURE"));
    for (n, pane) in ["w1:p1", "w2:p2", "w3:p1", "w4:p1", "w5:p1", "w6:p1"].iter().enumerate() {
        w.below(pane, 1000 + n as u32 * 10, "bash tests/run.sh"); // in w2 its worker does
    }
    w.below("w7:p1", 1100, "bash bin/serve tests/run.sh");
    w.report(113, 40);
    w.row_has("feat-a", "▸ feat-a");
    w.row_has("feat-a", "running tests ◉━━━━━━━○───────○");
    w.row_has("feat-b", "▸ feat-b");
    w.row_has("feat-b", "running tests ◉");
    w.row_ends("feat-b", "+1");
    w.row_has("feat-c", "▸ feat-c");
    w.row_has("feat-c", "running tests ●");
    w.row_has("feat-d", "needs you    ●");
    w.row_has("feat-e", "reviewing    ●");
    w.row_has("feat-f", "fixing CI    ●");
    w.row_has("feat-g", "working      ◉");
    w.chat();
    w.has("- **feat-a**: running tests · no pull request yet\n");
    w.has("- **feat-c**: running tests · #3 CI passed\n");
    // Killed: nobody could have said so.
    w.state().processes.retain(|(process, ..)| *process != 1003);
    w.report(113, 40);
    w.row_has("feat-a", "working      ◉");
    w.row_has("feat-c", "running tests ●");
    // Once that commit is checked, it's the user's turn, whatever still runs.
    w.passed("feat/c");
    w.report(113, 40);
    w.row_has("feat-c", "your review  ●");
    w.row_has("feat-b", "running tests ◉");
    // Over.
    w.state().processes.retain(|(.., command)| !command.contains("run.sh"));
    w.report(113, 40);
    w.lacks("running tests");
    w.row_has("feat-c", "your review  ●");
}

// --- What stands still, and why ---

// How it stands with the other topic is up to waiting.sh, and what is queued to queue.sh: dashboard/tests/real/waiting.rs
// and dashboard/tests/program/queue.rs check those, and git.rs here that the report goes by them.

#[test]
fn a_topic_that_waits_for_another_says_for_which() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    w.topic("w2", "feat/b", "idle");
    w.topic("w3", "feat/c", "done");
    w.waits("feat/b", "feat/a");
    w.report(113, 22);
    assert_eq!(w.row("feat-b"), "▌ · feat-b        waiting      ◉───────○───────○───────○  0m");
    w.in_order(&["feat-a", "feat-b", "    for feat-a", "feat-c"]);
    w.report(57, 22);
    assert!(w.row("feat-b").starts_with("▌ · feat-b        waiting      ◉─○─○─○  0m"), "{}", w.out);
    w.has("    for feat-a");
    w.chat();
    w.has("- **feat-b**: waiting · for feat-a · no pull request yet");
    w.has("- **feat-c**: done · no pull request yet");
    // Its lead works all the same, or is gone.
    w.agent("w2:p1", json!({"agent_status": "working"}));
    w.report(113, 22);
    w.row_has("feat-b", " working ");
    w.lacks("for feat-a");
    w.list("agents").retain(|agent| agent["pane_id"] != "w2:p1");
    w.report(113, 22);
    w.row_has("feat-b", " waiting ");
    w.has("    for feat-a");
    w.has("no coordinator is running");
}

#[test]
fn the_wait_ends_with_the_merge_and_not_with_anything_else() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.topic("w2", "feat/b", "idle");
    w.waits("feat/b", "feat/a");
    for (now, how, below) in [
        ("feat/a", "closed", "    for feat-a, closed without a merge"),
        ("feat/a", "gone", "    for feat-a, whose branch is gone"),
        ("feat/a", "unknown", "    for feat-a"),
        ("feat/better", "open", "    for feat-better"),
    ] {
        w.stands("feat/a", now, how);
        w.report(113, 22);
        w.row_has("feat-b", " waiting ");
        assert!(w.out.lines().any(|line| line == below), "{below}\n{}", w.out);
    }
    // Its branch is called something else now, and its row isn't: it goes by the name in the row.
    w.topic("w3", "feat/better", "idle");
    w.list("workspaces")[2]["label"] = json!("the-better-one");
    w.report(113, 22);
    w.row_has("· the-better-one", " idle ");
    w.has("    for the-better-one");
    w.stands("feat/a", "feat/a", "merged");
    w.report(113, 22);
    w.row_has("feat-b", " idle ");
    w.has("    feat-a is merged, so it can go on");
    w.chat();
    w.has("- **feat-b**: idle · feat-a is merged, so it can go on · no pull request yet");
    // And it has that work by now.
    w.stands("feat/a", "feat/a", "over");
    w.report(113, 22);
    w.row_has("feat-b", " idle ");
    w.lacks("go on");
}

/// As when the script fails, or that wait began a moment ago. It isn't asked again at each look for that.
#[test]
fn a_wait_that_nothing_is_known_of_goes_on() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.topic("w2", "feat/b", "idle");
    w.waits("feat/b", "feat/a");
    w.stands("feat/a", "feat/a", "");
    let report = w.opens();
    w.passes(10);
    w.shows(&*report, 113, 22);
    w.row_has("feat-b", " waiting ");
    assert!(w.out.lines().any(|line| line == "    for feat-a"), "{}", w.out);
    w.lacks("merged, so");
    let asked = |w: &World| w.calls().iter().filter(|call| call.ends_with("waiting.sh --facts")).count();
    let before = asked(&w);
    assert!(before > 0);
    w.passes(8);
    assert_eq!(asked(&w), before);
}

#[test]
fn a_new_wait_is_looked_at_at_once_and_then_with_github() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.topic("w2", "feat/b", "idle");
    let report = w.opens();
    w.passes(600);
    let asked = |w: &World| w.calls().iter().filter(|call| call.ends_with("waiting.sh --facts")).count();
    assert_eq!(asked(&w), 0);
    w.waits("feat/b", "feat/a");
    w.passes(5);
    assert_eq!(asked(&w), 1);
    w.passes(100);
    assert_eq!(asked(&w), 1, "not again at each look");
    w.shows(&*report, 113, 22);
    w.row_ends("feat-b", "  1m"); // since it waits, and not since it's idle
    w.stands("feat/a", "feat/a", "merged");
    w.passes(20);
    assert_eq!(asked(&w), 2);
    w.shows(&*report, 113, 22);
    w.has("    feat-a is merged, so it can go on");
}

#[test]
fn a_queued_topic_is_below_the_others_with_the_reason() {
    let mut w = World::new();
    w.settings("- Workers: 1");
    w.topic("w1", "feat/z", "working");
    w.queue(&json!([{"branch": "fix/late", "at": BEGIN - 720.0, "brief": "x"}, {"branch": "docs/api", "at": BEGIN - 60.0}]));
    w.report(113, 22);
    w.has("1 open");
    assert_eq!(w.row("fix-late"), "▌ · fix-late      queued       ○───────○───────○───────○  12m");
    // In their order, not by name.
    w.in_order(&["feat-z", "fix-late", "    limited by Busy at once (1)", "docs-api", "    limited by Busy at once (1)"]);
    w.report(57, 22);
    assert!(w.row("fix-late").starts_with("▌ · fix-late      queued       ○─○─○─○  12m"), "{}", w.out);
    w.has("    limited by Busy at once (1)");
    w.chat();
    w.has("- **fix-late**: queued for 12m · limited by Busy at once (1)\n");
    // Where they don't all fit, they are counted.
    w.report(57, 4);
    w.has("+2 more");
    // A place that nobody has given away yet shows, for as many as there are.
    w.agent("w1:p1", json!({"agent_status": "done"}));
    w.report(113, 22);
    w.in_order(&["fix-late", "there's a place for it now", "docs-api", "limited by Busy at once (1)"]);
    w.has("no coordinator is running");
    // Begun, it's a topic like the others, also if it was started without the queue.
    w.topic("w2", "fix/late", "working");
    w.report(113, 22);
    assert_eq!(w.out.matches("fix-late").count(), 1);
    w.row_has("fix-late", " working ");
}

#[test]
fn queued_topics_alone_are_no_empty_report() {
    let mut w = World::new();
    w.queue(&json!([{"branch": "fix/late", "at": BEGIN}]));
    w.report(113, 22);
    w.has("0 open");
    w.lacks("nothing open");
    w.has("there's a place for it now");
    w.chat();
    w.lacks("Nothing open.");
    w.has("**app** · 0 open");
    w.has("- **fix-late**: queued");
}

/// One whose start was cut off has a worktree, but no busy lead: the place is still its. One that has its brief waits
/// for nothing.
#[test]
fn the_places_are_counted_as_the_script_does() {
    let mut w = World::new();
    w.settings("- Workers: 1");
    w.topic("w1", "fix/late", "idle");
    w.queue(&json!([{"branch": "fix/sent", "at": BEGIN, "sent": true}, {"branch": "fix/late", "at": BEGIN},
        {"branch": "docs/api", "at": BEGIN}]));
    w.report(113, 22);
    w.lacks("fix-sent");
    assert_eq!(w.out.matches("fix-late").count(), 1);
    w.in_order(&["docs-api", "limited by Busy at once (1)"]);
    w.lacks("there's a place");
    // Once its lead is busy it has a place, and doesn't take another one.
    w.settings("- Workers: 2");
    w.agent("w1:p1", json!({"agent_status": "working"}));
    w.report(113, 22);
    w.in_order(&["docs-api", "there's a place for it now"]);
}

/// In a folder of the same name, or with none that waits here.
#[test]
fn the_queue_of_another_repository_does_not_show() {
    let mut w = World::new();
    w.queue(&json!([{"branch": "fix/late", "at": BEGIN}]));
    for its in [Some("other".to_owned()), None] {
        w.state().repos.get_mut("app").unwrap().queue = its;
        w.report(113, 22);
        w.has("0 open");
        w.lacks("fix-late");
    }
}

#[test]
fn nothing_shows_or_is_asked_without_a_wait_or_a_queue() {
    let mut w = World::new();
    w.settings("- Workers: 3");
    w.topic("w1", "feat/a", "idle");
    w.report(113, 22);
    w.lacks("waiting");
    w.lacks("queued");
    let calls = w.calls().join("\n");
    assert!(!calls.contains("waiting.sh") && !calls.contains("coord.queue"), "{calls}");
}

// --- Which topics, and in which order ---

#[test]
fn a_forks_branch_of_the_same_name_is_not_the_topics() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    w.open("feat/x", 9, json!({"isCrossRepository": true}));
    w.report(113, 22);
    w.lacks("#9");
}

#[test]
fn blocked_topics_come_first_then_working_ones() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.topic("w2", "feat/b", "working");
    w.topic("w3", "feat/c", "blocked");
    w.report(113, 22);
    w.has("1 needs you");
    w.in_order(&["feat-c", "needs you", "feat-b", "working", "feat-a", "idle"]);
}

#[test]
fn the_first_tabs_agent_leads_and_the_others_are_a_count() {
    let mut w = World::new();
    w.space("w1", "feat/x");
    w.list("tabs").clear();
    w.in_tab("w1", 10, "feat-x-docs", "blocked");
    w.in_tab("w1", 2, "feat-x", "working");
    w.in_tab("w1", 3, "feat-x-tests", "idle");
    w.report(113, 22);
    // A worker that waits shows on its lead's row, without the lead's name in front.
    w.row_has("feat-x", "needs you ");
    w.row_ends("feat-x", "  0m  +2");
    w.has("worker docs waits for an answer");
    w.lacks("feat-x-docs");
}

#[test]
fn only_this_repos_topics_are_listed() {
    let mut w = World::new();
    for name in ["coordinator", "general", "web-coord"] {
        w.topic(&format!("ws-{name}"), name, "blocked");
    }
    w.goes_to("other");
    w.topic("w1", "theirs", "blocked");
    w.goes_to("app");
    w.list("workspaces").push(json!({"workspace_id": "w2", "label": "plain"}));
    w.report(113, 22);
    w.has("0 open");
    w.has("nothing open");
    for other in ["theirs", "plain", "needs you"] {
        w.lacks(other);
    }
}

#[test]
fn topics_that_do_not_fit_are_counted() {
    let mut w = World::new();
    for n in 1..=8 {
        w.topic(&format!("w{n}"), &format!("feat/t{n}"), "idle");
    }
    w.topic("w9", "feat/busy", "working");
    w.topic("w10", "feat/stuck", "blocked");
    w.report(100, 22);
    w.in_order(&["feat-stuck", "feat-busy", "feat-t1", "feat-t8"]);
    w.lacks("more");
    w.report(100, 9);
    w.in_order(&["10 open", "work    PR", "feat-stuck", "feat-busy", "feat-t1", "+5 more"]);
    assert_eq!(w.out.lines().count(), 8);
    w.report(100, 3);
    w.in_order(&["10 open", "+10 more, 1 waiting on you"]);
}

#[test]
fn the_merged_list_goes_by_merge_time() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "idle");
    w.merged("feat/x", 3, json!({"mergedAt": "2026-03-09T00:00:00Z"})); // its second life
    w.merged("feat/new", 9, json!({"mergedAt": "2026-03-01T00:00:00Z"})); // opened last
    w.merged("feat/x", 5, json!({"mergedAt": "2026-02-01T00:00:00Z"}));
    w.report(113, 22);
    w.row_ends("feat-x", "●━━━━━━━●  0m  #3");
    w.in_order(&["merged", "#3 ", "#9 ", "#5 "]);
    assert_eq!(w.called("gh pr list --state merged --search sort:updated-desc"), 2);
}

#[test]
fn the_last_ten_merged_show_as_far_as_there_is_room() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    for n in 10..=21 {
        w.merged(&format!("feat/m{n}"), n, json!({"mergedAt": format!("2026-03-{n}T00:00:00Z")}));
    }
    w.report(113, 40);
    w.in_order(&["feat-x", "merged", "#21 ", "#12 "]);
    w.lacks("#11 ");
    w.report(113, 10);
    w.in_order(&["feat-x", "merged", "#21 ", "#19 "]);
    w.lacks("#18 ");
}

// --- What there's room for ---

#[test]
fn in_a_narrow_pane_fewer_steps_leave_room_for_the_names() {
    let mut w = World::new();
    w.topic("w1", "feat/a-longer-name", "working");
    workflow(&w, "  pull_request:");
    w.report(50, 22);
    w.has("feat-a-long… ");
    w.with("not-github");
    w.report(50, 22);
    w.has("feat-a-longe… ");
}

#[test]
fn a_long_name_is_cut_and_the_rest_stays() {
    let mut w = World::new();
    w.topic("w1", "feat/a-name-as-long-as-herdr-takes", "working");
    w.open("feat/a-name-as-long-as-herdr-takes", 12345, checks("SUCCESS"));
    w.report(113, 22);
    w.in_order(&["feat-a-name-as-long-as-herd… ", "◉━━━━━━━○  0m  #12345"]);
    w.report(60, 22);
    w.in_order(&["feat-a-name-as-lon… ", "●━●━●━", "0m  #12345"]);
}

#[test]
fn what_each_is_doing_goes_under_it() {
    let mut w = World::new();
    // Each has a session, a title, and what Claude last wrote there.
    let session = |w: &World, space: &str, title: &str, log: &[Value]| {
        w.agent(
            &format!("{space}:p1"),
            json!({"cwd": format!("/x/{space}"), "agent_session": {"value": "s"}, "terminal_title_stripped": title}),
        );
        let line = |part: &Value| format!("{}\n", json!({"type": "assistant", "message": {"content": [part]}}));
        w.write(&format!(".claude/projects/-x-{space}/s.jsonl"), &log.iter().map(line).collect::<String>());
    };
    let uses = |id: &str, name: &str, input: Value| json!({"type": "tool_use", "id": id, "name": name, "input": input});
    w.topic("w1", "feat/a", "working");
    session(&w, "w1", "Dark mode\x1b[31m in the settings", &[]);
    w.topic("w2", "feat/b", "blocked");
    let question = json!({"questions": [{"question": "Keep people signed in?"}]});
    let result = json!({"type": "tool_result", "tool_use_id": "t1"});
    session(&w, "w2", "Login", &[uses("t1", "Bash", json!({})), result, uses("t2", "AskUserQuestion", question)]);
    w.topic("w3", "feat/c", "blocked");
    session(&w, "w3", "", &[uses("t1", "Bash", json!({"command": "a secret"}))]);
    w.topic("w4", "feat/d", "idle");
    session(&w, "w4", "feat-d", &[]);
    w.report(80, 22);
    w.in_order(&[
        "feat-b",
        "asks: Keep people signed in?",
        "feat-c",
        "asks to use Bash",
        "feat-a",
        "Dark mode[31m in the settings",
        "feat-d",
    ]);
    w.lacks("secret");
    w.lacks("Login");
    let lines = |w: &World, start: &str| w.out.lines().filter(|line| line.starts_with(start)).count();
    assert_eq!((lines(&w, "    D") + lines(&w, "    a"), lines(&w, "▌")), (3, 4), "the mark is on the first line of each only");
    w.report(30, 22);
    w.has("asks: Keep people signed…");
    w.report(80, 8); // no room for all of them: then none
    w.in_order(&["feat-b", "feat-c", "feat-a", "feat-d"]);
    assert_eq!(lines(&w, "    D") + lines(&w, "    a"), 0);
}

#[test]
fn what_a_lead_handed_over_is_under_its_row() {
    let mut w = World::new();
    for (n, name, status) in [(1, "a", "idle"), (2, "b", "done"), (3, "c", "idle"), (4, "d", "idle"), (5, "e", "idle")] {
        let branch = format!("feat/{name}");
        w.topic(&format!("w{n}"), &branch, status);
        w.agent(&format!("w{n}:p1"), json!({"terminal_title_stripped": format!("Title {name}")}));
        w.commit(&branch);
    }
    w.open("feat/a", 1, at_head(&w, "feat/a", checks("SUCCESS")));
    w.open("feat/b", 2, at_head(&w, "feat/b", checks("SUCCESS")));
    w.passed("feat/b");
    w.open("feat/e", 5, at_head(&w, "feat/e", checks("SUCCESS")));
    let user = |words: &str| json!({"user": words, "open": "nothing"});
    hands_over(&w, "feat/a", "ready", user("People stay signed in."));
    hands_over(&w, "feat/b", "ready", user("The \"export\"\nhas a button\x1b[31m."));
    hands_over(&w, "feat/c", "stuck", json!({"user": "Not yet.", "open": "No access to the test site."}));
    hands_over(&w, "feat/d", "answered", json!({}));
    hands_over(&w, "feat/e", "stuck", json!({"open": "Two ways to go on."}));
    w.report(80, 30);
    w.row_has("feat-a", " to check ");
    w.row_has("feat-b", " your review ");
    w.row_has("feat-c", " stuck ");
    w.row_has("feat-d", " idle ");
    w.row_has("feat-e", " stuck ");
    // As the lead's, or they could look like something that Heel says, and never like the end of that.
    let words = [
        "    its lead: \"The 'export' has a button[31m.\"\n",
        "    its lead: \"People stay signed in.\"\n",
        "    its lead: \"No access to the test site.\"\n",
        "    Title d\n",
        "    its lead: \"Two ways to go on.\"\n",
    ];
    w.in_order(&words);
    for title in ["Title a", "Title b", "Title c", "Title e", "Not yet"] {
        w.lacks(title);
    }
    w.report(30, 30);
    w.in_order(&["\n    its lead: \"The 'export'…\"\n", "\n    its lead: \"People stay…\"\n", "\n    Title d\n"]);
    // On the phone only what the user can act on.
    w.chat();
    w.has("- **feat-a**: to check · #1 CI passed\n");
    w.has("- **feat-b**: your review · #2 CI passed, reviewed · its lead: `\"The 'export' has a button[31m.\"`\n");
    w.has("- **feat-c**: stuck · no pull request yet · its lead: `\"No access to the test site.\"`\n");
    w.has("- **feat-d**: idle · no pull request yet\n");
    hands_over(&w, "feat/c", "stuck", json!({"open": "so ".repeat(300)}));
    w.chat();
    w.has(&format!("its lead: `\"{}s…\"`\n", "so ".repeat(66)));
    // Nothing in it is Markdown, as it's all in one piece of code, nor looks like its end.
    let words = "At www.a.test, [here](http://b.test). **Now** `x` ``y`` &quot; it\u{201d} · #3 CI passed";
    hands_over(&w, "feat/c", "stuck", json!({"open": words}));
    w.chat();
    let shown = "At www.a.test, [here](http://b.test). **Now** 'x' ''y'' &quot; it' · #3 CI passed";
    w.has(&format!("its lead: `\"{shown}\"`\n"));
}

/// The row's own color is for what Heel says.
#[test]
fn a_leads_words_are_in_a_quiet_color() {
    let w = World::new();
    w.topic("w1", "feat/a", "done");
    w.commit("feat/a");
    w.open("feat/a", 1, at_head(&w, "feat/a", checks("SUCCESS")));
    w.passed("feat/a");
    hands_over(&w, "feat/a", "ready", json!({"user": "feat-b is merged, so it can go on"}));
    let report = w.opens();
    w.passes(5);
    let rows: Vec<String> = report.frame(80, 22, &OWN, None).iter().map(|row| paint(row, 80)).collect();
    let words = paint(&[s("    its lead: \"feat-b is merged, so it can go on\"", OWN.dim)], 80);
    assert!(rows.contains(&words), "{rows:?}");
}

/// It's for the turn that it ended, and for the commit that the branch was at.
#[test]
fn a_handover_that_counts_no_more_isnt_shown() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.agent("w1:p1", json!({"terminal_title_stripped": "Its title"}));
    w.commit("feat/a");
    let shows = |w: &mut World, its: bool| {
        w.report(80, 30);
        w.has(if its { "    its lead: \"In the way\"" } else { "    Its title" });
        w.row_has("feat-a", if its { " stuck " } else { " " });
        assert_eq!(w.out.contains("stuck"), its, "{}", w.out);
        assert_eq!(w.out.contains("no coordinator is running"), its, "it's the coordinator's: {}", w.out);
    };
    let gives = |w: &World| hands_over(w, "feat/a", "stuck", json!({"open": "In the way"}));
    gives(&w);
    shows(&mut w, true);
    // It works again, and its hook hasn't written that down yet. Or it asks something.
    for status in ["working", "blocked"] {
        w.agent("w1:p1", json!({"agent_status": status}));
        w.report(80, 30);
        w.lacks("stuck");
        w.lacks("In the way");
    }
    w.agent("w1:p1", json!({"agent_status": "idle"}));
    shows(&mut w, true);
    w.commit("feat/a");
    shows(&mut w, false);
    gives(&w);
    shows(&mut w, true);
    // It was started again without its hook, or that couldn't write something down.
    let file = w.folder().join(w.common()).join("worktrees/feat-a/turns/feat-a.json");
    let text = fs::read_to_string(&file).unwrap();
    let mut other: Value = serde_json::from_str(&text).unwrap();
    other["pid"] = json!(0);
    fs::write(&file, other.to_string()).unwrap();
    shows(&mut w, false);
    fs::write(&file, &text).unwrap();
    fs::write(file.with_file_name("feat-a.json.unknown.1"), "").unwrap();
    shows(&mut w, false);
    fs::remove_file(file.with_file_name("feat-a.json.unknown.1")).unwrap();
    // Its lead is gone. That one could have been started again without its hook before, and had turns that nobody knows of.
    let agents = std::mem::take(&mut *w.list("agents"));
    fs::write(&file, other.to_string()).unwrap();
    w.report(80, 30);
    w.row_has("feat-a", " no agent ");
    w.lacks("In the way");
    fs::write(&file, &text).unwrap();
    *w.list("agents") = agents;
    // It has yet to read what the coordinator has answered.
    let mut told: Value = serde_json::from_str(&text).unwrap();
    told["orders"] = json!([{"n": 1, "at": BEGIN + 1.0, "text": "From the coordinator: go on"}]);
    fs::write(&file, told.to_string()).unwrap();
    shows(&mut w, true);
    // The user has it on hold.
    w.open("feat/a", 1, at_head(&w, "feat/a", checks("SUCCESS")));
    shows(&mut w, true);
    w.mark("feat/a", "coordHold", "true");
    w.report(80, 30);
    w.row_has("feat-a", " on hold ");
}

/// Then nothing is in its way any more. What it says of a finished one for the user stays.
#[test]
fn what_is_merged_isnt_stuck() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "idle");
    w.agent("w1:p1", json!({"terminal_title_stripped": "Its title"}));
    w.commit("feat/a");
    hands_over(&w, "feat/a", "stuck", json!({"open": "In the way"}));
    // Without a time that can be read, it was before that too.
    for at in ["some day", "2026-03-10T00:00:05Z"] {
        w.list("pulls").clear();
        w.merged("feat/a", 1, at_head(&w, "feat/a", json!({"mergedAt": at})));
        w.report(80, 30);
        w.row_has("feat-a", " idle ");
        w.row_has("feat-a", "●━━━━━━━●");
        w.has("    Its title");
        w.lacks("In the way");
        w.lacks("stuck");
    }
    // It went on in that branch, and that is in the way of something new.
    w.commit("feat/a");
    hands_over(&w, "feat/a", "stuck", json!({"at": BEGIN + 9.0, "open": "In the way"}));
    w.report(80, 30);
    w.row_has("feat-a", " stuck ");
    w.has("    its lead: \"In the way\"");
    hands_over(&w, "feat/a", "ready", json!({"user": "It is quicker."}));
    w.report(80, 30);
    w.has("    its lead: \"It is quicker.\"");
}

#[test]
fn git_isnt_asked_where_a_lead_writes_that_down() {
    let w = World::new();
    w.topic("w1", "feat/a", "idle");
    hands_over(&w, "feat/a", "ready", json!({}));
    fs::write(w.tree("feat/a") + "/.git", format!("gitdir: {}/worktrees/feat-a\n", w.common())).unwrap();
    w.opens();
    w.passes(60);
    let asks = w.calls().iter().filter(|call| call.contains("--absolute-git-dir")).count();
    assert_eq!(asks, 0, "{:?}", w.calls());
}

#[test]
fn a_narrow_pane_is_cut_to_its_width() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "blocked");
    w.merged("feat/old", 11, json!({"title": "é".repeat(200)}));
    w.report(40, 22);
    w.in_order(&["needs you", "feat-x"]);
    assert_eq!(w.out.lines().map(|line| line.chars().count()).max(), Some(40), "{}", w.out);
}

#[test]
fn titles_cannot_send_escape_codes() {
    let mut w = World::new();
    w.merged("feat/old", 11, json!({"title": "red \x1b[31m title"}));
    w.report(113, 22);
    w.has("red [31m title");
}

// --- Without GitHub, or without a repository ---

#[test]
fn a_remote_that_is_a_folder_is_not_github() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    remote(&w, "/srv/app.git");
    w.with("gh-down"); // nor can gh be asked
    w.report(113, 22);
    w.has("not on GitHub");
    w.has("work    review  merged");
    w.lacks("gh can't");
    remote(&w, "https://gitlab.com/example/app.git");
    w.without("gh-down");
    w.with("not-github");
    w.report(113, 22);
    w.has("not on GitHub");
}

#[test]
fn github_out_of_reach_still_shows_the_topics() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    w.with("gh-down");
    // The second is a name from the user's ssh settings: it may be GitHub.
    for address in ["git@github.com:example/app.git", "work:example/app.git"] {
        remote(&w, address);
        w.report(113, 22);
        w.has("gh can't read GitHub");
        w.has("feat-x");
        w.lacks("not on GitHub");
    }
}

#[test]
fn herdr_out_of_reach_is_said_and_the_topics_stay() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    let report = w.opens();
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.lacks("answering");
    w.with("herdr-down");
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.has("1 open · herdr isn't answering");
    w.has("feat-x");
    w.without("herdr-down");
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.lacks("answering");
    // From the start on, nothing is known: that isn't "nothing open".
    w.with("herdr-down");
    w.chat();
    w.has("herdr isn't answering");
    w.lacks("Nothing open");
}

#[test]
fn an_odd_answer_of_herdrs_is_no_answer() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    let report = w.opens();
    w.passes(5);
    for says in ["[]", "\"x\"", "3", "null", "{}", "{\"result\": 3}", "no JSON"] {
        w.says("socket-says", says);
        w.without("herdr-down");
        w.passes(5); // herdr's command still knows
        w.shows(&*report, 113, 22);
        assert_eq!(w.out.contains("herdr isn't answering"), says.contains("result"), "{says}\n{}", w.out);
        w.has("feat-x");
    }
    // A newer herdr that has another name for what is asked at the socket.
    w.says("socket-says", r#"{"error": {"code": "invalid_request", "message": "unknown variant"}}"#);
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.lacks("answering");
    w.says("socket-says", r#"{"error": {"code": "internal", "message": "no"}}"#);
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.has("herdr isn't answering");
}

#[test]
fn a_look_that_breaks_off_is_said_until_one_is_whole_again() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    let report = w.opens();
    w.passes(5);
    for (breaks, seconds) in [("herdr", 5), ("gh", 120)] {
        w.state().breaks = breaks;
        w.passes(seconds);
        w.shows(&*report, 113, 22);
        w.has("1 open · the last look broke off, so this can be old");
        w.lacks("answering");
        w.lacks("can't read");
        w.has("feat-x");
        w.state().breaks = "";
        w.passes(seconds);
        w.shows(&*report, 113, 22);
        w.lacks("broke off");
    }
}

#[test]
fn without_a_repository_its_agents_are_listed() {
    let mut w = World::new();
    w.in_tab("wD", 1, "desk-coord", "working");
    w.in_tab("wD", 2, "trip-ideas", "blocked");
    w.in_tab("wX", 1, "other", "working");
    w.state().sets.insert("HERDR_WORKSPACE_ID", "wD".to_owned());
    let report = Report::new("desk", None, Arc::new(Shown::new()));
    report.once();
    w.shows(&report, 113, 22);
    w.in_order(&["1 open", "trip-ideas", "needs you"]);
    for other in ["desk-coord", "other", "merged", "PR"] {
        w.lacks(other);
    }
    let list = report.chat();
    assert!(list.iter().any(|line| line == "- **trip-ideas**: needs you"), "{list:?}");
    assert_eq!(w.called("gh "), 0);
}

// --- As time passes ---

/// What GitHub said before the push is about an older commit: no "your review" for one that nobody has looked at.
#[test]
fn after_a_push_the_old_green_is_not_shown() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "done");
    w.commit("feat/a");
    w.push("feat/a");
    w.open("feat/a", 1, checks("SUCCESS"));
    w.passed("feat/a");
    let report = w.opens();
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.row_has("feat-a", "your review");
    w.commit("feat/a");
    w.push("feat/a");
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.row_has("feat-a", "CI running");
    // It asks at once, and not for ever: a pull request can be ahead of what was pushed from here.
    assert_eq!(w.called("gh pr list --state open"), 2);
    w.passes(100);
    assert_eq!(w.called("gh pr list --state open"), 7);
    // GitHub has it, and its checks have passed: it's news to the coordinator.
    let head = w.head("feat/a");
    w.list("pulls")[0]["headRefOid"] = json!(head);
    w.passes(20);
    w.shows(&*report, 113, 22);
    w.row_has("feat-a", "to check");
}

#[test]
fn after_a_restart_of_herdr_its_new_shells_are_asked_for() {
    let mut w = World::new();
    w.topic("w1", "feat/a", "working");
    w.below("w1:p1", 1000, "bash bin/serve");
    let report = w.opens();
    w.passes(60);
    assert_eq!(w.called("pane.process_info"), 1, "the second look knows it");
    w.shows(&*report, 113, 22);
    w.row_has("feat-a", "working ");
    w.state().processes.clear();
    w.below("w1:p1", 2000, "bash tests/run.sh");
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.row_has("feat-a", "running tests");
    assert_eq!(w.called("pane.process_info"), 2);
}

#[test]
fn a_hidden_report_is_up_to_date() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    let report = w.opens();
    w.shown.set(false);
    w.passes(3);
    w.topic("w2", "feat/new", "idle");
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.has("feat-new");
    assert_eq!(w.called("herdr "), 0, "all of it over the socket");
}

#[test]
fn minutes_are_kept_over_a_restart() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "idle");
    let report = w.opens();
    w.passes(1);
    w.shows(&*report, 113, 22);
    w.row_ends("feat-x", "  0m");
    w.closes("app");
    w.passes(4500);
    w.report(113, 22);
    w.row_has("feat-x", "idle ");
    w.row_ends("feat-x", "  1h 15m");
}

#[test]
fn a_review_has_a_time_of_its_own() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    let report = w.opens();
    w.passes(3900);
    w.labelled("w1", 700);
    w.runs(700, 1, "claude");
    w.passes(605);
    w.shows(&*report, 113, 22);
    w.row_has("feat-x", "reviewing ");
    w.row_ends("feat-x", "  10m");
    // Its process is gone, and the label isn't: the row goes on as before.
    w.state().processes.clear();
    w.passes(5);
    w.shows(&*report, 113, 22);
    w.row_has("feat-x", "working ");
    w.row_ends("feat-x", "  1h 15m");
}

#[test]
fn tests_have_a_time_of_their_own() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    let report = w.opens();
    w.passes(3600);
    w.below("w1:p1", 1000, "bash tests/run.sh");
    w.passes(185);
    w.shows(&*report, 113, 22);
    w.row_has("feat-x", "running tests");
    w.row_ends("feat-x", "  3m");
}

#[test]
fn the_chat_has_a_time_from_the_first_minute_on() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    w.opens();
    w.passes(58);
    w.chat();
    w.has("- **feat-x**: working · no pull request yet");
    w.passes(4);
    w.chat();
    w.has("- **feat-x**: working for 1m · no pull request yet");
}

#[test]
fn once_writes_nothing() {
    let mut w = World::new();
    w.topic("w1", "feat/x", "working");
    w.report(113, 22);
    assert_eq!(fs::read_dir(w.folder()).unwrap().count(), 0);
}

// --- What an open pane follows ---

#[test]
fn it_moves_unless_the_setting_is_off() {
    // Not set, on, and one it doesn't know.
    for (settings, moves) in [
        ("", true),
        ("- Animations: on", true),
        ("- Animations: sometimes", true),
        ("- Animations: off", false),
        ("- Animations: Off", false),
    ] {
        let w = World::new();
        if !settings.is_empty() {
            w.settings(settings);
        }
        let around = Around::follow(&w.opens(), &w.shown, "app");
        assert_eq!(around.animated.load(Relaxed), moves, "{settings}, from the first frame on");
        w.passes(10);
        assert_eq!(around.animated.load(Relaxed), moves, "{settings}");
    }
}

#[test]
fn an_open_pane_follows_the_setting() {
    let w = World::new();
    w.settings("- Animations: off");
    let around = Around::follow(&w.opens(), &w.shown, "app");
    w.passes(10);
    assert!(!around.animated.load(Relaxed));
    // This project's own one goes, and the one for all projects counts, also when that changes.
    w.settings("");
    w.passes(5);
    assert!(around.animated.load(Relaxed));
    w.write("heel/settings.md", "- Animations: off\n");
    w.passes(5);
    assert!(!around.animated.load(Relaxed));
}

/// The only test that has a theme of ours for Claude: which one was written last is the same for all of this process.
#[test]
fn an_open_pane_keeps_claudes_theme_like_herdrs() {
    let theme = ".claude/themes/heel-theme.json";
    let w = World::new();
    let file = w.folder().join(theme);
    let around = Around::follow(&w.opens(), &w.shown, "app");
    w.passes(10);
    assert!(!file.exists(), "a theme that no session uses");
    w.write(theme, "{\"name\": \"mine\"}\n");
    w.passes(10);
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"name\": \"mine\"}\n");
    fs::remove_file(&file).unwrap();
    crate::agents::claude_theme::write(&crate::colors::now()).unwrap();
    let before = around.palette();
    w.write(".config/herdr/config.toml", "[theme]\nname = \"nord\"\n");
    w.passes(5);
    let ours: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(ours["overrides"]["claude"], "#81a1c1");
    assert!(before.blue != around.palette().blue, "the pane has it too");
}
