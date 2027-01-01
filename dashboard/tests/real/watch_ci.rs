//! watch-ci.sh with the real git. What it says of which runs is in dashboard/src/watch_ci/tests/.

use crate::check::{until, Check};
use serde_json::json;

fn check() -> Check {
    let c = Check::new();
    c.set("WAIT_FIRST", "0");
    c.set("WAIT_EVERY", "0");
    c
}

fn run_is(c: &Check, status: &str, conclusion: &str) {
    let run = json!({"workflowName": "checks", "status": status, "conclusion": conclusion, "databaseId": 7, "event": "push"});
    c.write("fake/runs", json!([run]).to_string());
}

fn looks(c: &Check) -> usize {
    c.text("fake/calls").lines().filter(|call| call.starts_with("gh run list")).count()
}

#[test]
fn it_waits_and_prints_a_finished_run() {
    let c = check();
    run_is(&c, "in_progress", "");
    let mut waits = c.starts("heel watch-ci main feat/not-pushed");
    until("it looked a few times", || looks(&c) > 2 || !waits.is_running());
    assert!(waits.is_running(), "it didn't wait");
    run_is(&c, "completed", "failure");
    assert_eq!(waits.ends(), 0);
    let (said, head) = (c.out(), c.commit("main"));
    assert_eq!(said, format!("main {} failure 7 checks", &head[..7]));
    c.called("gh run list --limit 100 --json");
    c.called(&format!("-R example/app --branch main --commit {head}"));
}

/// Whatever failed there, GitHub says success.
#[test]
fn a_try_is_no_ci() {
    let c = check();
    run_is(&c, "completed", "success");
    c.exits(1, "heel watch-ci main try/x");
    c.has("CI says nothing on a branch called try/");
    c.lacks("success 7");
}

/// Without CI it must not hang: a lead's wait would make it look busy for good.
#[test]
fn it_gives_up_when_there_is_no_run() {
    let c = check();
    c.exits(1, "WAIT_LOOKS=2 heel watch-ci main feat/x");
    assert_eq!((c.out().as_str(), looks(&c)), ("no CI run for main feat/x", 2));
    c.passes(["git", "remote", "set-url", "origin", &c.at("gone")]);
    c.exits(1, "WAIT_LOOKS=1 heel watch-ci main");
    c.has("watch-ci.sh: git ls-remote origin: ");
    c.has("no CI run for main");
}
