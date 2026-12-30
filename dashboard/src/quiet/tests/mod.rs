//! quiet.sh in a made-up world. With the real git, real processes and the agent's own look at its screen it's in
//! tests/test-quiet.sh.

use super::lines;
use crate::world::{World, BEGIN};
use serde_json::{json, Value};

/// With a lead of that status, in workspace w1.
fn world(status: &str) -> World {
    let w = World::new();
    w.topic("w1", "feat/x", status);
    w
}

/// What it prints, with one blank for many.
fn quiet() -> Vec<String> {
    lines().unwrap().iter().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

/// What the lead's hook wrote down, for a process that runs: this one.
fn notes(w: &World, more: Value) {
    let mut all = json!({"version": 1, "role": "lead", "pid": std::process::id()});
    all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    w.notes("feat/x", "feat-x", &all.to_string());
}

#[test]
fn each_status_says_whether_to_read_or_to_wait() {
    for (status, line) in [
        ("idle", "read feat-x idle"),
        ("done", "read feat-x done"),
        ("blocked", "read feat-x blocked"),
        ("unknown", "read feat-x unknown"),
        ("working", "wait feat-x working"),
    ] {
        let _w = world(status);
        assert_eq!(quiet(), [line]);
    }
}

/// The columns are as wide as they were, as coordinators read them.
#[test]
fn a_line_has_its_open_pull_request() {
    let w = world("done");
    assert_eq!(lines().unwrap(), [format!("read  feat-x{}done     ", " ".repeat(27))]);
    w.open("feat/x", 42, json!({}));
    assert_eq!(lines().unwrap(), [format!("read  feat-x{}done     #42", " ".repeat(27))]);
    w.with("gh-down");
    assert_eq!(quiet(), ["read feat-x done"]);
}

#[test]
fn without_notes_its_screen_says_whether_a_job_runs() {
    let w = world("idle");
    w.says("screen-w1:p1", "⏵⏵ auto mode on · 1 shell · ↓ to manage");
    assert_eq!(quiet(), ["wait feat-x idle"]);
    // Whatever that shows, a question is to be read.
    w.agent("w1:p1", json!({"agent_status": "blocked"}));
    assert_eq!(quiet(), ["read feat-x blocked"]);
}

/// By the kind that herdr says it is. One that it knows and Heel doesn't is read as Claude Code, which can be wrong, so that is said.
#[test]
fn leads_of_all_kinds_are_each_read_their_own_way() {
    let w = World::new();
    for (space, kind, screen) in [
        ("w1", "other", "jobs: 1"),
        ("w2", "other", "auto mode on · 1 shell · ↓ to manage"),
        ("w3", "claude", "auto mode on · 1 shell · ↓ to manage"),
        ("w4", "claude", "jobs: 1"),
        ("w5", "nobody", "auto mode on · 1 shell · ↓ to manage"),
        ("w6", "nobody", "its own way to say that a job runs"),
        ("w7", "", "nothing"),
    ] {
        w.topic(space, &format!("feat/{space}"), "idle");
        w.agent(&format!("{space}:p1"), json!({"agent": kind}));
        w.says(&format!("screen-{space}:p1"), screen);
    }
    let unknown = "idle runs on nobody, which Heel doesn't know: see in its pane whether a job of its own still runs";
    let lines = ["wait feat-w1 idle", "read feat-w2 idle", "wait feat-w3 idle", "read feat-w4 idle"].map(str::to_owned);
    let of_nobody = [format!("wait feat-w5 {unknown}"), format!("read feat-w6 {unknown}"), "read feat-w7 idle".to_owned()];
    assert_eq!(quiet(), [&lines[..], &of_nobody].concat());
    // What herdr says of it needs no screen.
    w.agent("w6:p1", json!({"agent_status": "blocked"}));
    assert_eq!(quiet()[5], "read feat-w6 blocked");
}

#[test]
fn what_the_hook_wrote_counts_and_not_the_screen() {
    let w = world("idle");
    w.says("screen-w1:p1", "⏵⏵ auto mode on · 1 shell · ↓ to manage");
    let turn = |how: &str, waits: Value| json!({"n": 2, "how": how, "ended": 1, "waits": waits});
    let job = || json!([{"type": "shell"}]);
    let ready = json!({"state": "ready", "turn": 2});
    for (more, line) in [
        (json!({"turn": turn("done", json!([]))}), "read feat-x idle"),
        (json!({"turn": turn("done", job())}), "wait feat-x idle"),
        (json!({"turn": turn("failed", job())}), "read feat-x idle"),
        // What comes again and again never ends, but one wake-up does.
        (json!({"turn": turn("done", json!([{"type": "cron"}]))}), "read feat-x idle"),
        (json!({"turn": turn("done", json!([{"type": "cron", "once": true}]))}), "wait feat-x idle"),
        // A kind of job, or an end, that only a newer Heel knows.
        (json!({"turn": turn("done", json!([{"type": "rocket", "to": "the moon"}]))}), "wait feat-x idle"),
        (json!({"turn": turn("paused", job())}), "read feat-x idle"),
        (json!({"turn": turn("done", job()), "handover": ready}), "read feat-x idle handed over: ready"),
        // It was killed before that turn was over.
        (json!({"turn": {"n": 2, "ended": null}, "handover": ready}), "read feat-x idle"),
        // Its next turn, or a commit, is after what it handed over.
        (json!({"turn": {"n": 3, "how": "done", "ended": 1, "waits": job()}, "handover": ready}), "wait feat-x idle"),
        (
            json!({"turn": turn("done", json!([])), "handover": {"state": "ready", "turn": 2, "commit": "1234567"}}),
            "read feat-x idle",
        ),
    ] {
        notes(&w, more.clone());
        assert_eq!(quiet(), [line], "{more}");
    }
    // Its process is gone, so nobody writes there any more.
    notes(&w, json!({"pid": 0, "turn": turn("done", json!([]))}));
    assert_eq!(quiet(), ["wait feat-x idle"]);
}

#[test]
fn one_that_the_user_wrote_to_is_listed_though_its_lead_is_gone() {
    let w = world("idle");
    let turn = json!({"n": 2, "how": "done", "ended": 1, "waits": []});
    notes(&w, json!({"user_wrote": BEGIN - 90.0, "ordered": BEGIN - 200.0, "turn": turn}));
    let line = quiet().remove(0);
    assert!(line.starts_with("read feat-x idle the user wrote to it at ") && line.ends_with(", after the coordinator last did"));
    w.list("agents").clear();
    w.list("workspaces").clear();
    let line = quiet().remove(0);
    assert!(line.starts_with("read feat/x gone the user wrote to it at "), "{line}");
    // Their word that it can be merged ends that, but only a later one.
    w.mark("feat/x", "coordMergeWhen", &(BEGIN - 100.0).to_string());
    assert_eq!(quiet().len(), 1);
    w.mark("feat/x", "coordMergeWhen", &(BEGIN - 80.0).to_string());
    assert_eq!(quiet(), Vec::<String>::new());
    w.mark("feat/x", "coordMergeWhen", "");
    notes(&w, json!({"user_wrote": BEGIN - 90.0, "ordered": BEGIN - 80.0}));
    assert_eq!(quiet(), Vec::<String>::new());
}

/// Such as one whose worktree went on to the next branch, for the next pull request.
#[test]
fn what_the_user_wrote_is_about_each_branch_that_its_lead_has_had() {
    let w = world("idle");
    notes(&w, json!({"user_wrote": BEGIN}));
    w.branch("feat/x", |branch| {
        "feat/two".clone_into(&mut branch.name);
        branch.log = ["commit: work", "checkout: moving from feat/x to feat/two"].map(str::to_owned).to_vec();
    });
    // The worktree is still the one of its first branch, as the folder's name is.
    w.list("agents").clear();
    w.list("workspaces").clear();
    w.space("w9", "feat/x");
    w.list("workspaces").clear();
    assert!(quiet().iter().all(|line| line.starts_with("read feat/x gone the user wrote to it at ")), "{:?}", quiet());
    assert_eq!(quiet().len(), 1);
}

/// With a worker there that the user wrote to later on: it's about the same branches, and one line says it all.
#[test]
fn one_branch_is_enough_to_say_what_the_user_wrote() {
    let w = world("idle");
    notes(&w, json!({"user_wrote": BEGIN - 90.0}));
    let worker = json!({"version": 1, "role": "worker", "user_wrote": BEGIN - 50.0});
    w.notes("feat/x", "feat-x-tests", &worker.to_string());
    w.topic("w2", "feat/two", "idle");
    w.branch("feat/x", |branch| branch.log = vec!["checkout: moving from feat/x to feat/two".to_owned()]);
    w.list("agents").clear();
    w.list("workspaces").clear();
    w.mark("feat/x", "coordMergeWhen", &(BEGIN - 70.0).to_string());
    let lines = quiet();
    assert!(lines.len() == 1 && lines[0].starts_with("read feat/x gone the user wrote to feat-x-tests, "), "{lines:?}");
    // Once all that is about it is cleared, the next one says it.
    w.mark("feat/x", "coordMergeWhen", &BEGIN.to_string());
    let lines = quiet();
    assert!(lines.len() == 1 && lines[0].starts_with("read feat/two gone the user wrote to feat-x-tests, "), "{lines:?}");
    assert!(lines[0].contains(" the user wrote to it at "), "{lines:?}");
}

/// It was removed while its session went on, and a hook wrote there again: git would answer for the main checkout there.
#[test]
fn what_is_left_of_a_removed_worktree_is_about_its_own_branch() {
    let w = world("idle");
    notes(&w, json!({"user_wrote": BEGIN}));
    let git = w.common() + "/worktrees/feat-x";
    std::fs::remove_file(git.clone() + "/HEAD").unwrap();
    std::fs::remove_file(git + "/gitdir").unwrap();
    w.list("agents").clear();
    w.list("workspaces").clear();
    let lines = quiet();
    assert!(lines.len() == 1 && lines[0].starts_with("read feat/x gone the user wrote to it at "), "{lines:?}");
}

#[test]
fn notes_that_cant_be_read_say_so() {
    let w = world("idle");
    for odd in ["", "{", "[]", r#"{"version": 2}"#, r#"{"version": 1, "user_wrote": "today"}"#] {
        w.notes("feat/x", "feat-x", odd);
        let line = quiet().remove(0);
        let says = "read feat-x idle nobody knows whether the user wrote to feat-x, as what its hook wrote down can't be read: /";
        assert!(line.starts_with(says) && line.ends_with("/turns/feat-x.json"), "{odd}: {line}");
    }
}

/// What the user told a worker is for the coordinator to ask its lead about.
#[test]
fn one_whose_worker_the_user_wrote_to_says_so() {
    let w = world("idle");
    let worker = json!({"version": 1, "role": "worker", "user_wrote": BEGIN - 50.0, "ordered": BEGIN - 60.0}).to_string();
    w.notes("feat/x", "feat-x-docs", &worker);
    let line = quiet().remove(0);
    assert!(line.contains(" the user wrote to feat-x-docs, a worker of feat-x, at "), "{line}");
    notes(&w, json!({"ordered": BEGIN - 40.0}));
    assert_eq!(quiet(), ["read feat-x idle"]);
}

#[test]
fn only_this_repos_leads_are_listed() {
    let w = World::new();
    w.goes_to("other");
    w.topic("w2", "theirs", "blocked");
    w.goes_to("app");
    for (space, label) in [("w3", "app-coord"), ("w4", "coordinator"), ("w5", "general")] {
        w.topic(space, label, "blocked");
    }
    // The one that this runs in, and the main checkout.
    let (main, here) = (w.common(), w.common().replace("/.git", ""));
    for (space, linked) in [("w6", true), ("w7", false)] {
        let tree = json!({"is_linked_worktree": linked, "repo_key": main, "checkout_path": here});
        w.list("workspaces").push(json!({"workspace_id": space, "label": "own", "worktree": tree}));
        w.in_tab(space, 1, "own", "blocked");
    }
    assert_eq!(quiet(), Vec::<String>::new());
    w.topic("w8", "docs/foo-general", "blocked");
    assert_eq!(quiet(), ["read docs-foo-general blocked"]);
}

#[test]
fn workers_are_listed_only_without_their_lead() {
    let w = world("blocked");
    w.in_tab("w1", 2, "feat-x-tests", "done");
    assert_eq!(quiet(), ["read feat-x blocked"]);
    w.list("agents").remove(0);
    w.in_tab("w1", 3, "feat-x-docs", "working");
    assert_eq!(quiet(), ["read feat-x-tests done", "wait feat-x-docs working"]);
}

#[test]
fn what_the_user_said_of_a_topic_is_there() {
    let w = world("idle");
    w.mark("feat/x", "coordHold", "true");
    w.mark("feat/x", "coordReview", "you");
    let end = "on hold: the user talks with its lead the user reviews it, but nobody wrote down where they asked for that";
    assert_eq!(quiet(), [format!("read feat-x idle {end}")]);
    w.mark("feat/x", "coordHoldWhy", "until Friday");
    w.mark("feat/x", "coordReviewWords", "I want to read it");
    w.mark("feat/x", "coordMergeWords", "merge it once CI is green");
    w.mark("feat/x", "coordWaits", "feat/y");
    let end = "on hold: until Friday the user reviews it, as they said: \"I want to read it\" \
               the user says it can be merged: \"merge it once CI is green\" waits for feat/y: see below";
    assert_eq!(quiet(), [format!("read feat-x idle {end}")]);
}

#[test]
fn a_branch_without_a_commit_has_its_marks_too() {
    let w = world("idle");
    w.branch("feat/x", |branch| branch.head.clear());
    w.mark("feat/x", "coordHold", "true");
    assert_eq!(quiet(), ["read feat-x idle on hold: the user talks with its lead"]);
}

#[test]
fn a_held_topic_without_a_lead_is_still_listed() {
    let w = world("idle");
    w.list("agents").clear();
    w.list("workspaces").clear();
    w.mark("feat/x", "coordReview", "claude");
    assert_eq!(quiet(), Vec::<String>::new());
    w.mark("feat/x", "coordHold", "true");
    assert_eq!(quiet(), ["read feat/x gone on hold: the user talks with its lead"]);
    assert_eq!(lines().unwrap()[0].find(" on hold"), Some(47));
}

#[test]
fn without_herdr_it_says_so() {
    let w = world("idle");
    w.with("herdr-down");
    assert_eq!(lines().unwrap_err().to_string(), "herdr workspace list: it ended with status 1, without a word");
}
