//! What it finds of a topic, in a made-up world. What goes by git's own history, by another name of a branch, or by something that happens
//! while it looks, is in dashboard/tests/real/may_merge.rs.

use super::super::{data, may_merge, takes_back};
use crate::world::{and, World, MAIN};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

/// A topic with nothing in the way: agents have reviewed its last commit, it passed the final check, and its pull request is green.
fn ready() -> World {
    let w = World::new();
    w.settings("- Merge: me");
    w.new_branch("feat/x");
    commits(&w, 1);
    w.reviewed("feat/x");
    w.open("feat/x", 7, json!({}));
    w.passed("feat/x");
    w.list("runs").push(run("checks", "success", 1));
    w
}

/// Its last commit is that one now. Each has those before it. A mark is a file with the name of a commit, so there is no "/" in it.
fn commits(w: &World, n: u32) {
    w.branch("feat/x", |branch| branch.head = format!("x@{n}"));
    w.push("feat/x");
}

/// A run of CI. One that has no conclusion goes on.
fn run(workflow: &str, how: &str, id: u32) -> Value {
    let status = if how.is_empty() { "in_progress" } else { "completed" };
    json!({"workflowName": workflow, "event": "pull_request", "status": status, "conclusion": how, "databaseId": id})
}

/// Whether that commit may be merged, and what is said of it.
fn says(commit: &str) -> (bool, String) {
    let mut said = String::new();
    let may = may_merge("feat/x", commit, &mut |line| said = format!("{said}{line}\n"));
    (may, said)
}

/// Its last commit may be merged.
#[track_caller]
fn may(w: &World) -> String {
    let (may, said) = says(&w.head("feat/x"));
    assert!(may && said.contains("yes  pull request #7,") && !said.contains("no   "), "{said}");
    said
}

/// It may not, for that reason.
#[track_caller]
fn may_not(w: &World, why: &str) -> String {
    let (may, said) = says(&w.head("feat/x"));
    assert!(!may && !said.contains("yes ") && said.contains(&format!("no   {why}")), "not for that: {why}\n{said}");
    said
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(7)]
}

/// A new commit, that passed the final check too.
fn goes_on(w: &World) {
    commits(w, 2);
    w.passed("feat/x");
}

/// As topic.sh writes it down.
fn they_say_merge(w: &World, words: &str) {
    let (head, now) = (w.head("feat/x"), w.state().now.to_string());
    for (name, value) in [("Review", ""), ("ReviewWords", ""), ("MergeWords", words), ("MergeAt", &head), ("MergeWhen", &now)] {
        w.mark("feat/x", &format!("coord{name}"), value);
    }
}

fn unmark(w: &World, name: &str) {
    w.mark("feat/x", name, "");
}

fn is_let_through(commit: &str) -> bool {
    data::marks().join(commit).exists()
}

/// From now on it's as late as it really is, for what goes by when a file was written.
fn is_now(w: &World) {
    w.state().now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as f64 + 60.0;
}

// --- The reviews ---

#[test]
fn yes_when_nothing_is_in_the_way() {
    let w = ready();
    let said = may(&w);
    let lines: Vec<_> = said.lines().collect();
    assert_eq!(
        lines,
        [&crate::settings::line().unwrap(), &format!("yes  pull request #7, with --match-head-commit {}", w.head("feat/x"))]
    );
}

#[test]
fn no_without_a_passed_final_check_of_that_commit() {
    let w = ready();
    let head = w.head("feat/x");
    let none = format!("no final check has passed {}: ", short(&head));
    unmark(&w, "coordChecked");
    assert!(may_not(&w, &none).contains("review.sh check feat/x"));
    w.mark("feat/x", "coordSentBack", &head);
    may_not(&w, &none);
    // Only half of it was written down.
    w.mark("feat/x", "coordChecked", &head);
    may_not(&w, &none);
    unmark(&w, "coordSentBack");
    may(&w);
    w.mark("feat/x", "coordChecked", MAIN);
    may_not(&w, &format!("no final check has passed {}, only {MAIN}: ", short(&head)));
}

#[test]
fn no_without_a_review_unless_the_user_wants_none() {
    let w = ready();
    let head = w.head("feat/x");
    unmark(&w, "coordReviewed");
    may_not(&w, "no review of feat/x is known: ");
    w.settings("- Merge: me\n- Review: none");
    may(&w);
    w.settings("- Merge: me\n- Review: skim");
    may_not(&w, "no review of feat/x is known: ");
    // Of an earlier commit is fine: the final check looks at what came after it. But it has to be in the branch.
    w.mark("feat/x", "coordReviewed", &head);
    goes_on(&w);
    may(&w);
    w.branch("feat/x", |branch| branch.head = "anew@1".to_owned());
    w.passed("feat/x");
    may_not(&w, &format!("no review of feat/x is known, only one of {}", short(&head)));
}

/// What a reviewer has said counts once git has it. Something can keep git's settings locked when it ends.
#[test]
fn no_while_a_verdict_isnt_kept_yet() {
    let w = ready();
    let head = w.head("feat/x");
    let none = format!("no final check has passed {}: ", short(&head));
    let file = |id: &str| format!("heel/state/reviews/{id}.json");
    let waits = |id: &str, branch: &str, said: &str, since: u32| {
        let review = json!({"kind": "check", "repo": w.common(), "branch": branch, "commit": head, "pane": "", "by": "", "at": since * 1000, "said": said});
        w.write(&file(id), &review.to_string());
    };
    std::fs::create_dir_all(w.common()).unwrap();
    waits("1-1", "feat/x", "fix", 0);
    w.with("config-locked");
    may_not(&w, "a review of feat/x has ended, and git can't write its verdict down");
    // That of another topic is no matter here.
    waits("1-1", "feat/y", "fix", 0);
    may(&w);
    // Once git can, it counts at once.
    waits("1-1", "feat/x", "fix", 0);
    w.without("config-locked");
    may_not(&w, &none);
    let kept = std::fs::read_to_string(w.folder().join(file("1-1"))).unwrap_or_default();
    assert!(!kept.contains("\"fix\""), "it still waits: {kept}");
    waits("1-1", "feat/x", "ok", 5);
    may(&w);
    // Two of the same commit: the later one counts, whichever has the first id.
    for (first, second, passes) in [
        (("fix", 7), ("ok", 6), false),
        (("fix", 7), ("ok", 8), true),
        (("ok", 10), ("fix", 9), true),
        (("ok", 11), ("fix", 12), false),
    ] {
        waits("1-2", "feat/x", second.0, second.1);
        waits("1-1", "feat/x", first.0, first.1);
        if passes {
            may(&w);
        } else {
            may_not(&w, &none);
        }
    }
    waits("1-1", "feat/x", "ok", 13);
    may(&w);
}

/// The coordinator's hook lets only a commit through that has this mark: see guard/.
#[test]
fn a_yes_leaves_a_mark_and_a_no_takes_it_off() {
    let w = ready();
    let head = w.head("feat/x");
    let passes = || {
        may(&w);
        assert!(is_let_through(&head), "no mark");
    };
    passes();
    w.mark("feat/x", "coordHold", "true");
    may_not(&w, "on hold");
    assert!(!is_let_through(&head), "it's still there");
    // Also one that comes before it has looked at all.
    unmark(&w, "coordHold");
    passes();
    let pulls = std::mem::take(&mut *w.list("pulls"));
    may_not(&w, "no open pull request");
    assert!(!is_let_through(&head), "it's still there without a pull request");
    // Also that of the commit which would be merged, if another one is asked about.
    *w.list("pulls") = pulls;
    passes();
    let (may, said) = says(MAIN);
    assert!(!may && said.contains(&format!("no   pull request #7 is at {}", short(&head))), "{said}");
    assert!(!is_let_through(&head), "it's still there after a no about another commit");
    // And a reviewer that finds something.
    passes();
    takes_back(&head).unwrap();
    assert!(!is_let_through(&head), "it's still there after a no of a reviewer");
}

// --- What the user said ---

/// What the hook of that agent in its worktree has written down.
fn notes(w: &World, agent: &str, role: &str, more: Value) {
    w.notes("feat/x", agent, &and(json!({"version": 1, "role": role, "agent": agent}), more).to_string());
}

/// It goes by that, whoever still runs a wait, and whether the lead is there or not.
#[test]
fn no_while_the_user_talks_with_its_lead() {
    let w = ready();
    let now = w.state().now;
    let wrote = |user: f64, ordered: f64| {
        notes(
            &w,
            "feat-x",
            "lead",
            json!({"pid": 0, "user_wrote": user, "ordered": ordered, "handover": {"state": "ready", "at": 5}}),
        );
    };
    wrote(now - 50.0, now - 90.0);
    assert!(may_not(&w, "the user wrote to it at ").contains("after it handed over. Ask the lead what came of it"));
    wrote(now - 50.0, now - 40.0);
    assert!(!may(&w).contains("the user wrote"));
    // They've said since that it can be merged. And then something else, to its lead.
    wrote(now - 50.0, now - 90.0);
    they_say_merge(&w, "blue it is, merge it");
    may(&w);
    wrote(now + 50.0, now - 90.0);
    w.state().now += 60.0;
    may_not(&w, "the user wrote to it at ");
}

/// Its lead may not know. It's over once the coordinator has asked that one.
#[test]
fn no_while_the_user_talks_with_its_worker() {
    let w = ready();
    let worker = || notes(&w, "feat-x-tests", "worker", json!({"user_wrote": 90, "ordered": 95}));
    let lead = |ordered: f64| notes(&w, "feat-x", "lead", json!({"ordered": ordered}));
    worker();
    may_not(&w, "the user wrote to feat-x-tests, a worker of feat-x, at ");
    lead(50.0);
    may_not(&w, "the user wrote to feat-x-tests");
    lead(92.0);
    may(&w);
    w.notes("feat/x", "feat-x-tests", "{");
    may_not(&w, "nobody knows whether the user wrote to feat-x-tests");
    is_now(&w);
    let now = w.state().now;
    lead(now);
    may(&w);
    worker();
    lead(50.0);
    they_say_merge(&w, "merge it");
    may(&w);
}

#[test]
fn what_cant_be_read_is_no_yes() {
    let w = ready();
    let odd = r#"{"version": 1, "role": "lead", "user_wrote": "now", "ordered": 5}"#;
    for broken in [r#"{"version": 1, "role": "lead", "user_wro"#, "", odd, r#"{"version": 2}"#, "[]"] {
        unmark(&w, "coordMergeWhen");
        w.notes("feat/x", "feat-x", broken);
        may_not(&w, "nobody knows whether the user wrote to feat-x");
        is_now(&w);
        they_say_merge(&w, "merge it");
        may(&w);
    }
}

/// In its pane, where nobody else reads it.
#[test]
fn what_they_answered_its_question_is_an_if() {
    let w = ready();
    let now = w.state().now;
    let told = json!([{"n": 1, "at": now, "text": "do it"}]);
    let answers = json!([{"at": now, "question": "Which \"color\"?", "answer": "green,\nand wait\u{1b}[2J for me"}]);
    notes(&w, "feat-x", "lead", json!({"ordered": 50, "answers": answers, "orders": told}));
    // What its worker hasn't read is up to the lead.
    notes(&w, "feat-x-tests", "worker", json!({"ordered": 50, "orders": told}));
    let said = may(&w);
    let unread = "if   feat-x needn't read this before the merge: it hasn't read what it was told at ";
    assert!(said.contains(unread) && said.contains(r#": "do it""#) && !said.contains("feat-x-tests"), "{said}");
    let answered = r#"the user answered its question "Which \"color\"?" with "green,\nand wait\u001b[2J for me""#;
    assert!(said.contains("if   this says nothing against merging: at ") && said.contains(answered), "{said}");
    w.state().now += 9.0;
    they_say_merge(&w, "merge it");
    let said = may(&w);
    assert!(!said.contains("answered its question") && said.contains(unread), "{said}");
}

/// As feat/in-general: only the general session itself is never the lead of something.
#[test]
fn a_lead_with_general_in_its_name_is_one_too() {
    let w = World::new();
    w.topic("w1", "feat/in-general", "idle");
    let mut said = String::new();
    may_merge("feat/in-general", MAIN, &mut |line| said = format!("{said}{line}\n"));
    assert!(said.contains("if   the user hasn't written to feat-in-general since you did"), "{said}");
}

#[test]
fn no_while_the_user_reviews_it_with_their_words() {
    let w = ready();
    w.mark("feat/x", "coordReview", "you");
    w.mark("feat/x", "coordReviewWords", "I want to read it first");
    may_not(&w, r#"the user reviews it, as they said: "I want to read it first""#);
    they_say_merge(&w, "go");
    may(&w);
}

/// As a coordinator from before topic.sh sets it, or one that sets it by hand.
#[test]
fn no_for_a_review_without_words_and_how_to_take_it_off() {
    let w = ready();
    w.mark("feat/x", "coordReview", "you");
    assert!(may_not(&w, "it's marked for the user's review, but not with the words").contains("topic.sh feat/x unreview"));
    w.settings("- Merge: you");
    may_not(&w, "the user reviews it: wait for their word");
}

#[test]
fn no_while_on_hold() {
    let w = ready();
    w.mark("feat/x", "coordHold", "true");
    may_not(&w, "on hold: the user is talking with its lead");
    w.mark("feat/x", "coordHoldWhy", "until Friday");
    may_not(&w, "on hold: until Friday");
}

#[test]
fn where_the_user_merges_it_needs_their_word() {
    let w = ready();
    w.settings("- Merge: you");
    may_not(&w, "the project's Merge setting is you, and nobody wrote down");
    they_say_merge(&w, "yes, merge it");
    assert!(may(&w).contains(r#"if   they said to merge this one, not only that they like it: "yes, merge it""#));
}

#[test]
fn a_shared_line_never_lets_the_coordinator_merge() {
    let w = ready();
    w.settings("");
    w.write("heel/settings.md", "- Merge: me\n");
    may_not(&w, "the project's Merge setting is you");
}

#[test]
fn their_word_is_older_than_what_came_after_it() {
    let w = ready();
    let then = w.head("feat/x");
    they_say_merge(&w, "merge it");
    goes_on(&w);
    let older = format!("they said \"merge it\" at {}, and now it's at {}", short(&then), short(&w.head("feat/x")));
    for who in ["me", "you"] {
        w.settings(&format!("- Merge: {who}"));
        assert!(may(&w).contains(&older));
    }
}

#[test]
fn it_prints_the_rules_as_one_can_be_an_exception() {
    let w = ready();
    w.write("heel/settings.md", "- Ask me before payments are merged\n");
    assert!(may(&w).contains("- Ask me before payments are merged"));
}

// --- The pull request ---

#[test]
fn no_as_long_as_its_a_draft() {
    let w = ready();
    w.list("pulls")[0]["isDraft"] = json!(true);
    may_not(&w, "pull request #7 is a draft");
}

/// Anybody can open one from a fork, with a branch of the same name.
#[test]
fn one_from_a_fork_is_the_users_to_merge() {
    let w = ready();
    let fork = json!({"state": "open", "headRefName": "feat/x", "number": 9, "headRefOid": MAIN, "isCrossRepository": true});
    w.list("pulls").insert(0, fork);
    may(&w); // beside its own it's no matter
    w.list("pulls").remove(1);
    assert!(may_not(&w, "pull request #9 is from a fork").contains("the user reviews and merges it, on GitHub"));
}

#[test]
fn no_when_commits_came_after_the_check() {
    let w = ready();
    let checked = w.head("feat/x");
    goes_on(&w);
    w.mark("feat/x", "coordChecked", &checked);
    let (may, said) = says(&checked);
    let why = format!("no   pull request #7 is at {}, not at {}, which you checked", short(&w.head("feat/x")), short(&checked));
    assert!(!may && said.contains(&why) && !said.contains("yes "), "{said}");
}

#[test]
fn no_without_an_open_pull_request() {
    let w = ready();
    w.list("pulls")[0]["state"] = json!("merged");
    may_not(&w, "no open pull request from feat/x");
}

#[test]
fn no_when_github_cant_say() {
    let w = ready();
    w.with("no-runs");
    may_not(&w, "can't read the CI runs");
    w.with("gh-down");
    may_not(&w, "can't read the pull requests");
}

#[test]
fn what_is_no_commit_here_is_refused() {
    let _w = ready();
    let (may, said) = says("1234567");
    assert!(!may && said.starts_with("no   1234567 is no commit here"), "{said}");
}

// --- How CI went ---

#[test]
fn no_unless_every_workflow_is_green() {
    let w = ready();
    for (id, how, why) in [(2, "", "in_progress"), (3, "failure", "failure")] {
        w.list("runs").insert(0, run("docs", how, id));
        may_not(&w, &format!("CI isn't green: docs is {why}"));
    }
    w.list("runs").insert(0, run("docs", "success", 4));
    may(&w);
}

#[test]
fn without_any_ci_only_the_coordinator_knows() {
    let w = ready();
    w.list("runs").clear();
    assert!(may(&w).contains("if   the repo has no CI for this change"));
}

/// A new branch begins at a commit that another one has too, and its next push ends the run on that.
#[test]
fn the_run_of_another_branch_on_the_same_commit_does_not_count() {
    let w = ready();
    w.list("runs").insert(0, and(run("docs", "cancelled", 9), json!({"headBranch": "feat/y"})));
    may(&w);
    w.list("runs")[0]["headBranch"] = json!("feat/x");
    may_not(&w, "CI isn't green: docs is cancelled");
}

/// The checks ran at the push. For the pull request they're skipped, and only perf runs.
#[test]
fn those_of_the_push_count_beside_the_pull_requests() {
    let w = ready();
    *w.list("runs") =
        vec![run("perf", "success", 6), run("checks", "skipped", 5), and(run("checks", "success", 1), json!({"event": "push"}))];
    may(&w);
    w.list("runs").insert(0, and(run("checks", "failure", 7), json!({"event": "push"})));
    may_not(&w, "CI isn't green: checks is failure");
}

/// With [skip ci] in a commit of the push, or when GitHub loses it, only the pull request's runs are there, all skipped.
#[test]
fn no_when_nothing_ran_at_the_push() {
    let w = ready();
    let head = w.head("feat/x");
    let its = || [run("perf", "success", 6), run("checks", "skipped", 5)].map(|run| and(run, json!({"headSha": head})));
    let other = |(event, branch): &(&str, &str)| {
        and(run("checks", "success", 4), json!({"event": event, "headSha": "other", "headBranch": branch}))
    };
    let others = |all: &[(&str, &str)]| *w.list("runs") = its().into_iter().chain(all.iter().map(other)).collect();
    // One that is for main, tags or releases has nothing to do here, also if it runs for pull requests, and skips them.
    others(&[("push", "main"), ("pull_request", "main"), ("push", "v1.0"), ("push", "release/1"), ("pull_request", "feat/y")]);
    may(&w);
    others(&[("pull_request", "feat/y"), ("push", "feat/y")]);
    may_not(
        &w,
        &format!("CI checked nothing in checks: all of it was skipped, and it didn't run at the push of {}", short(&head)),
    );
    // Skipped for the push as well, as one whose jobs are only for main: that's how it is meant.
    let skipped = and(run("checks", "skipped", 8), json!({"event": "push", "headSha": head, "headBranch": "feat/x"}));
    w.list("runs").insert(0, skipped);
    may(&w);
}

/// After a rename, the runs are those of the old name.
#[test]
fn the_runs_of_an_earlier_name_are_found_and_named() {
    let w = ready();
    w.list("runs")[0]["headBranch"] = json!("feat/old");
    let said = may(&w);
    let named = format!("if   feat/old is an earlier name of feat/x: CI ran on {} only there", short(&w.head("feat/x")));
    assert!(said.contains(&named) && !said.contains("the repo has no CI"), "{said}");
    w.list("runs")[0]["conclusion"] = json!("failure");
    may_not(&w, "CI isn't green: checks is failure, on feat/old");
}

/// On a branch under try/ a run ends as a success, whatever has failed in it.
#[test]
fn a_try_of_the_commit_is_no_run_of_its_own() {
    let w = ready();
    let only_tried = format!("CI hasn't run on feat/x at {}, only on a try of it", short(&w.head("feat/x")));
    for name in ["try/1a2b3c4-1766990000", "try/mine"] {
        w.list("runs")[0]["headBranch"] = json!(name);
        assert!(!may_not(&w, &only_tried).contains("earlier name"));
    }
    // Beside those of an earlier name only that counts.
    w.list("runs").push(and(run("checks", "failure", 1), json!({"headBranch": "feat/old"})));
    assert!(!may_not(&w, "CI isn't green: checks is failure, on feat/old").contains("try/"));
    // Not even its own, if it's called that.
    w.branch("feat/x", |branch| branch.name = "try/new-colors".to_owned());
    w.list("pulls")[0]["headRefName"] = json!("try/new-colors");
    for name in ["try/new-colors", "feat/old"] {
        *w.list("runs") = vec![and(run("checks", "success", 1), json!({"headBranch": name}))];
        let mut said = String::new();
        let may = may_merge("try/new-colors", &w.head("try/new-colors"), &mut |line| said = format!("{said}{line}\n"));
        assert!(!may, "yes, with runs of {name}");
        let says = ["CI says nothing on a branch called try/", "Give try/new-colors another name"];
        assert!(says.iter().all(|part| said.contains(part)), "{said}");
    }
    assert!(!is_let_through("x@1"), "a merge gets through");
}
