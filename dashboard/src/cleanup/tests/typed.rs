//! What /heel cleanup says where it's typed, and why a topic stays. None of these starts what waits for the end of the turn: that
//! would fail the test, as it isn't in its folder.

use crate::cleanup::typed;
use crate::start::Stop;
use crate::sweep::tests::git::{merged, topic, Said, Topic};
use serde_json::{json, Value};

/// In the workspace w1 the lead of feat/x, in the middle of its turn.
fn lead(its: Topic) -> Topic {
    its.in_tab("w1", 1, "feat-x", "working");
    its.is_now("w1", "working");
    its
}

/// It's typed in the first pane of that workspace: `cleanup.sh <topic>`, or `cleanup.sh --drop <state>`.
#[track_caller]
fn says(its: &Topic, space: &str, topic: &str, state: &str, status: i32) -> Said {
    for (name, value) in
        [("HERDR_ENV", "1".to_owned()), ("HERDR_WORKSPACE_ID", space.to_owned()), ("HERDR_PANE_ID", format!("{space}:p1"))]
    {
        its.state().sets.entry(name).or_insert(value);
    }
    its.state().warned.clear();
    let mut lines = vec![];
    let done = typed(topic, state, &mut |line| lines.push(line.to_owned()));
    lines.append(&mut its.state().warned);
    let (why, ended) = done.map_or_else(|Stop(why, status)| (why, status), |()| (String::new(), 0));
    lines.extend(Some(why).filter(|why| !why.is_empty()));
    for name in ["HERDR_WORKSPACE_ID", "HERDR_PANE_ID"] {
        its.state().sets.remove(name);
    }
    assert_eq!(ended, status, "{lines:?}");
    Said::of(&lines)
}

/// And it all stays.
#[track_caller]
fn refuses(its: &Topic, topic: &str, state: &str) -> Said {
    let said = says(its, "w1", topic, state, 1);
    its.is_there();
    said
}

#[test]
fn a_busy_worker_keeps_it_whatever_the_user_says() {
    for status in ["working", "blocked", "unknown"] {
        let its = lead(merged());
        its.in_tab("w1", 2, "feat-x-tests", status);
        let said = refuses(&its, "", "");
        said.has("Nothing was removed").has("another agent in it").has("it can't be dropped while that is so").lacks("state:");
        refuses(&its, "", "123456789abc").has("another agent in it").lacks("state:");
    }
    let its = lead(merged());
    its.shows("w1", "", "⏵⏵ auto mode on · 1 shell");
    refuses(&its, "", "").has("a background job").lacks("state:");
}

#[test]
fn one_that_others_build_on_stays() {
    let its = lead(merged());
    its.open("feat/y", 8, json!({"baseRefName": "feat/x"}));
    refuses(&its, "", "").has("pull request #8 is based on it").lacks("state:");
}

#[test]
fn an_unfinished_one_says_what_would_be_lost() {
    let its = lead(topic());
    its.git_there("commit -q --allow-empty -m half-of-it");
    its.push("feat/x");
    its.open("feat/x", 7, json!({}));
    its.puts("draft.md", "");
    its.mark("feat/x", "coordHold", "true");
    let said = refuses(&its, "", "");
    said.has("Nothing was removed.\n").has("not finished (uncommitted files)").has("?? draft.md").has("half-of-it");
    said.has("pull request #7: GitHub closes it").has("on hold");
    said.state();
}

#[test]
fn a_state_counts_only_as_the_user_saw_it() {
    let its = lead(topic());
    its.commit("feat/x");
    its.puts("a", "a");
    its.git_there("add a");
    let seen = refuses(&its, "", "").state();
    its.puts("a", "b");
    let said = refuses(&its, "", &seen);
    said.has("Nothing was removed: it isn't as the user saw it any more.");
    assert_ne!(said.state(), seen);
}

#[test]
fn a_lead_cleans_up_only_its_own() {
    let its = lead(merged());
    refuses(&its, "feat-y", "").has("type /heel cleanup feat-y in the coordinator's chat");
}

#[test]
fn the_coordinator_gets_the_list_or_the_one_it_names() {
    let its = merged();
    its.begins("w2", "feat/y");
    its.commit("feat/y");
    its.begins("w3", "app-coord");
    its.in_tab("w3", 1, "app-coord", "working");
    let in_coordinator = |topic: &str, state: &str, status: i32| says(&its, "w3", topic, state, status);
    in_coordinator("", "", 0).has("This is the coordinator.\n").has("done  w1").has("ask   w2").lacks("w3");
    in_coordinator("feat-x", "", 0).has("feat-x: done (all in main)");
    in_coordinator("feat/y", "", 1).has("commits in no merged pull request").state();
    in_coordinator("nonsense", "", 1).has("not a topic's worktree");
    in_coordinator("", "123456789abc", 1).has("to drop a topic from here, use the heel-cleanup skill's sweep.sh --drop");
    its.is_there();
}

#[test]
fn without_a_topic_the_coordinator_says_so() {
    let its = crate::sweep::tests::git::repo();
    its.begins("w3", "app-coord");
    says(&its, "w3", "", "", 0).is("This is the coordinator.\nNo topic has a worktree.");
}

#[test]
fn anywhere_else_it_says_what_to_do() {
    let its = lead(merged());
    its.state().sets.insert("HEEL_WORKER", "1".to_owned());
    refuses(&its, "", "").has("a worker's tab").has("first tab, lead");
    its.state().sets.remove("HEEL_WORKER");
    its.state().sets.insert("HERDR_ENV", String::new());
    refuses(&its, "", "").has("isn't in herdr").has("coordinator's chat");
    its.state().sets.remove("HERDR_ENV");
    its.begins("w4", "general");
    let main = its.main();
    its.list("workspaces").extend([
        json!({"workspace_id": "w5", "label": "app", "worktree": {"is_linked_worktree": false, "checkout_path": main}}),
        json!({"workspace_id": "w6", "label": "desk-coord", "worktree": Value::Null}),
    ]);
    for (space, why) in [
        ("w4", "this is the general session, which has no topic. To clean up one topic, type /heel cleanup in its lead's chat."),
        ("w5", "this session isn't in a topic's worktree. To clean up one topic"),
        ("w6", "this project has no repository"),
        ("w7", "herdr doesn't know this workspace."),
    ] {
        says(&its, space, "", "", 1).has(&format!("Nothing was removed: {why}"));
    }
    its.is_there();
}

#[test]
fn without_github_or_herdr_nothing_goes() {
    for down in ["gh-down", "herdr-down"] {
        let its = lead(merged());
        its.with(down);
        refuses(&its, "", "").has("Nothing was removed");
    }
}
