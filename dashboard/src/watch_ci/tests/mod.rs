//! watch-ci.sh in a made-up world. With the real git it's in dashboard/tests/real/watch_ci.rs.

use super::data::Wait;
use super::logic::Next;
use super::view;
use crate::ask::github;
use crate::shared::ci::Went;
use crate::world::{and, World, MAIN};
use serde_json::{json, Value};

/// What GitHub has of a commit: each a workflow, how far it is, its number and what it ran for.
fn runs(w: &World, all: &[(&str, &str, i64, &str)]) {
    let run = |(workflow, how, id, event): &(&str, &str, i64, &str)| {
        let how = if *how == "in_progress" { ("in_progress", "") } else { ("completed", *how) };
        json!({"workflowName": workflow, "status": how.0, "conclusion": how.1, "databaseId": id, "event": event})
    };
    *w.list("runs") = all.iter().map(run).collect();
}

/// What it prints after one look, or "" if it goes on.
fn says(wait: &mut Wait) -> String {
    match wait.looks() {
        Next::Again => String::new(),
        Next::Ended(ends) => ends.iter().map(view::line).collect::<Vec<_>>().join("\n"),
        Next::GivesUp => "gives up".to_owned(),
    }
}

fn main() -> Wait {
    Wait::begins(&["main"]).unwrap()
}

#[track_caller]
fn main_says(rest: &str) {
    assert_eq!(says(&mut main()), format!("main {MAIN} {rest}"));
}

#[test]
fn it_waits_for_every_run_of_the_commit() {
    let w = World::new();
    let mut wait = main();
    runs(&w, &[("panes", "success", 8, "push"), ("checks", "in_progress", 7, "push")]);
    assert_eq!(says(&mut wait), "");
    runs(&w, &[("panes", "success", 8, "push"), ("checks", "success", 7, "push")]);
    assert_eq!(says(&mut wait), format!("main {MAIN} success 8"));
}

#[test]
fn one_that_went_wrong_is_named() {
    let w = World::new();
    runs(&w, &[("panes", "success", 9, "push"), ("checks", "failure", 7, "push"), ("docs", "cancelled", 8, "push")]);
    main_says("failure 7 checks");
    // Its runner never came.
    runs(&w, &[("panes", "cancelled", 7, "push"), ("checks", "success", 8, "push")]);
    main_says("cancelled 7 panes");
    runs(&w, &[("checks", "success", 7, "push"), ("checks", "timed_out", 8, "pull_request")]);
    main_says("timed_out 8 checks");
    runs(&w, &[("a", "cancelled", 7, "push"), ("b", "timed_out", 8, "push"), ("c", "startup_failure", 9, "push")]);
    main_says("timed_out 8 b");
}

#[test]
fn skipped_ones_and_earlier_tries_do_not_count() {
    let w = World::new();
    runs(&w, &[("checks", "cancelled", 6, "push"), ("checks", "success", 7, "push"), ("docs", "skipped", 8, "push")]);
    main_says("success 7");
    runs(&w, &[("checks", "neutral", 7, "push"), ("docs", "skipped", 8, "push")]);
    main_says("skipped 8");
}

/// With a pull request, what ran at the push is skipped for that. And a run that the next push ended is the older commit's.
#[test]
fn the_push_counts_beside_the_pull_request() {
    let w = World::new();
    let with =
        |perf| [("checks", "success", 7, "push"), ("checks", "skipped", 8, "pull_request"), ("perf", perf, 9, "pull_request")];
    let mut wait = main();
    runs(&w, &with("in_progress"));
    assert_eq!(says(&mut wait), "");
    runs(&w, &with("success"));
    assert_eq!(says(&mut wait), format!("main {MAIN} success 9"));
    runs(&w, &[("checks", "failure", 7, "push"), ("checks", "skipped", 8, "pull_request")]);
    main_says("failure 7 checks");
    // The older commit's, and that of another branch on this one.
    runs(&w, &[("checks", "cancelled", 6, "push"), ("checks", "cancelled", 9, "push"), ("checks", "success", 8, "push")]);
    let of = [
        json!({"headSha": "older"}),
        json!({"headSha": MAIN, "headBranch": "feat/other"}),
        json!({"headSha": MAIN, "headBranch": "main"}),
    ];
    let all: Vec<Value> = w.list("runs").iter().cloned().zip(of).map(|(run, of)| and(run, of)).collect();
    *w.list("runs") = all;
    main_says("success 8");
}

/// It ends with the first one, and says so of all that have finished by then.
#[test]
fn several_branches_are_waited_for_at_once() {
    let w = World::new();
    for branch in ["feat/a", "feat/b", "feat/c"] {
        w.space("w1", branch);
        w.commit(branch);
        w.push(branch);
    }
    let run = |branch: &str, id: i64, how: &str| {
        let run =
            json!({"workflowName": "checks", "databaseId": id, "event": "push", "headBranch": branch, "headSha": w.head(branch)});
        and(run, if how.is_empty() { json!({"status": "queued"}) } else { json!({"status": "completed", "conclusion": how}) })
    };
    let mut wait = Wait::begins(&["feat/a", "feat/none", "feat/b", "feat/c"]).unwrap();
    *w.list("runs") = vec![run("feat/a", 1, ""), run("feat/b", 2, "")];
    assert_eq!(says(&mut wait), "");
    *w.list("runs") = vec![run("feat/a", 1, "success"), run("feat/b", 2, "failure"), run("feat/c", 3, "")];
    assert_eq!(says(&mut wait), "feat/a feat/a@ success 1\nfeat/b feat/b@ failure 2 checks");
}

/// Without CI it must not hang: a lead's wait would make it look busy for good.
#[test]
fn it_gives_up_when_there_is_no_run() {
    let w = World::new();
    let mut wait = main();
    let five = |wait: &mut Wait| (0..5).map(|_| says(wait)).collect::<Vec<_>>();
    assert_eq!(five(&mut wait), ["", "", "", "", "gives up"]);
    assert_eq!((w.called("gh run list"), &wait.failed), (5, &None));
    // It counts only those one after the other.
    let mut wait = main();
    for _ in 0..3 {
        assert_eq!([says(&mut wait), says(&mut wait)], ["", ""]);
        runs(&w, &[("checks", "in_progress", 7, "push")]);
        assert_eq!(says(&mut wait), "");
        runs(&w, &[]);
    }
    // One that GitHub refuses once is asked again, and in the end it says why.
    let mut wait = main();
    w.with("no-runs");
    assert_eq!(says(&mut wait), "");
    w.without("no-runs");
    runs(&w, &[("checks", "success", 7, "push")]);
    assert_eq!(says(&mut wait), format!("main {MAIN} success 7"));
    w.with("no-runs");
    let mut wait = main();
    assert_eq!(five(&mut wait).last().unwrap(), "gives up");
    assert_eq!(wait.failed.unwrap().to_string(), "gh run list: Resource not accessible by personal access token");
}

#[test]
fn without_github_it_says_so_at_once() {
    let w = World::new();
    w.with("not-github");
    let failed = Wait::begins(&["main"]).err().unwrap();
    assert!(failed.to_string().starts_with("gh repo view: none of the git remotes"), "{failed}");
}

/// What may-merge.sh and handover.sh go by. Each run: its workflow, how far it is or ended, its number, what it ran for, and the branch.
#[test]
fn of_each_workflow_the_last_run_for_each_event_counts() {
    let w = World::new();
    let went = |all: &[(&str, &str, i64, &str, &str)]| {
        *w.list("runs") = all
            .iter()
            .map(|&(workflow, how, id, event, on)| {
                let (status, end) = if ["queued", "in_progress"].contains(&how) { (how, "") } else { ("completed", how) };
                let on = if on.is_empty() { Value::Null } else { json!(on) };
                json!({"workflowName": workflow, "workflowDatabaseId": 5, "event": event, "headBranch": on, "status": status,
                    "conclusion": end, "databaseId": id})
            })
            .collect();
        match github::went("feat/x", MAIN).unwrap() {
            Went::OnlyTried => vec!["tried".to_owned()],
            Went::Runs(runs) => runs.iter().map(|run| format!("{} {:?} {}", run.workflow, run.end, run.branch)).collect(),
        }
    };
    assert!(went(&[]).is_empty());
    // The later one of the same event, in whatever order they come.
    let (failed, passed) = (("checks", "failure", 1, "push", "feat/x"), ("checks", "success", 2, "push", "feat/x"));
    assert_eq!(went(&[failed, passed]), ["checks Passed feat/x"]);
    assert_eq!(went(&[passed, failed]), ["checks Passed feat/x"]);
    let pull = ("checks", "in_progress", 3, "pull_request", "feat/x");
    assert_eq!(went(&[passed, failed, pull]), [r#"checks Runs("in_progress") feat/x"#, "checks Passed feat/x"]);
    let ends = [
        ("cancelled", r#"Wrong("cancelled")"#),
        ("timed_out", r#"Wrong("timed_out")"#),
        ("neutral", "Nothing"),
        ("queued", r#"Runs("queued")"#),
    ];
    for (how, end) in ends {
        assert_eq!(
            went(&[("docs", how, 1, "push", "feat/x"), passed]),
            ["checks Passed feat/x".to_owned(), format!("docs {end} feat/x")]
        );
    }
    // One that was skipped says nothing. If there is no other of that workflow, and none for the push, it may have checked nothing.
    let skipped = |event| ("checks", "skipped", 9, event, "feat/x");
    assert_eq!(went(&[skipped("push")]), ["checks Nothing feat/x"]);
    assert_eq!(went(&[skipped("pull_request"), passed]), ["checks Nothing feat/x", "checks Passed feat/x"]);
    assert_eq!(went(&[skipped("pull_request"), skipped("schedule")]), ["checks Unchecked feat/x"]);
    // Another branch's runs count only if this one has none. Those of a try never do.
    let (other, tried) = (("checks", "cancelled", 5, "push", "feat/other"), ("checks", "success", 8, "push", "try/x"));
    assert_eq!(went(&[passed, other, tried]), ["checks Passed feat/x"]);
    assert_eq!(went(&[other, tried]), [r#"checks Wrong("cancelled") feat/other"#]);
    assert_eq!(went(&[tried]), ["tried"]);
    assert_eq!(went(&[("checks", "success", 4, "push", "")]), ["checks Passed "]);
    assert_eq!(github::went("try/x", MAIN).unwrap(), Went::OnlyTried);
}
