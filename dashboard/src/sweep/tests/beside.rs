//! What a topic's lead and its workers have open beside its branch, which is all merged, with the real git.

use super::git::{merged, with, Topic};
use crate::review::review;
use crate::world::and;
use serde_json::{json, Value};
use std::fs;

/// What is said before the name of the file.
pub const UNREAD: &str =
    "nobody knows whether the user wrote to a worker, nor which pull requests it has open, as its file is missing or can't be read. \
                          Once both are settled, delete that and its marks:";
/// What its conversation names, and only somebody who looks can tell whose it is.
const NAMED: &str = "pull request #8 from feat/y is open, which its lead or a worker has worked with, or only named";
const NOBODY: &str = "all in main, but nobody can tell whether its lead has another pull request open";
const NO_ANSWER: &str = "example/down, gh repo view: HTTP 502: Bad Gateway (https://api.github.com/graphql)";

fn worked_in() -> Topic {
    let its = merged();
    its.in_tab("w1", 1, "feat-x", "idle");
    its
}

/// Its lead has gone on in feat/y, in the same worktree, with pull request #8.
#[test]
fn a_lead_that_goes_on_in_another_branch_keeps_its_worktree() {
    let its = worked_in();
    its.git_there("switch -q -c feat/y");
    its.commit("feat/x");
    its.git_there("push -q origin feat/y");
    its.open("feat/y", 8, json!({}));
    its.is("keep", "feat/y", "pull request #8 is open");
    its.stays();
    // Also when the merged one is checked out again.
    its.git_there("switch -q feat/x");
    its.is("keep", "feat/x", "its lead has pull request #8 open too, from feat/y");
    its.stays();
    // Without one, only whoever reads it can tell whether that is still wanted.
    let more = "all in main, but its lead has feat/y too, with commits in no merged pull request";
    its.list("pulls").clear();
    its.is("read", "feat/x", more);
    its.stays_by_itself();
    its.passes("--check w1").is(&format!("feat-x: done ({more})"));
    // The user decides that, if the lead cleans up its own topic.
    its.fails("--check w1 --but w1:p1", 1).has(&format!("feat-x: not finished ({more})")).state();
    // Only GitHub has it, as when it was pushed from another folder.
    its.git("branch -q -D feat/y");
    its.is("read", "feat/x", more);
    its.with("gh-down");
    its.runs("--remove-done").lacks("removed");
    its.is_there();
    its.without("gh-down");
    // GitHub's "Update branch" put main into it before it was merged as one commit.
    let tip = its.git("rev-parse origin/feat/y");
    its.git(&format!("switch -q --detach {tip}"));
    its.git("commit -q --allow-empty -m updated");
    its.git("push -q origin HEAD:refs/heads/updated");
    its.merged("feat/y", 8, json!({"headRefOid": its.git("rev-parse HEAD")}));
    its.git("switch -q main");
    its.is("done", "feat/x", "all in main");
    // It pushes its screenshots to a branch that never goes into main.
    its.git_there("switch -q --orphan screenshots");
    its.commit("feat/x");
    its.git_there("switch -q feat/x");
    its.is("done", "feat/x", "all in main");
    // Named, it goes too, and what isn't merged stays.
    its.list("pulls").clear();
    its.is("read", "feat/x", more);
    its.passes("--remove w1").has("w1 feat-x: removed");
    assert_eq!(its.at_remote("feat/y"), tip);
}

/// It worked on that one in a clone, so git has no trace of it in the worktree. But its reviewer read it from there.
#[test]
fn a_branch_that_it_only_had_reviewed_is_its_own_too() {
    const OPEN: &str = "its lead has pull request #8 open too, from feat/y";
    let its = worked_in();
    let (tree, root) = (its.tree("feat/x"), its.folder().display().to_string());
    let (elsewhere, second, clone) = (format!("{root}/elsewhere"), its.tree("feat/y"), format!("{root}/clone"));
    its.git("branch -q feat/y");
    its.git(&format!("worktree add -q {elsewhere} feat/y"));
    its.git(&format!("-C {elsewhere} commit -q --allow-empty -m work"));
    its.git(&format!("worktree remove {elsewhere}"));
    its.open("feat/y", 8, json!({}));
    its.is("done", "feat/x", "all in main");
    // `by_file`: the lead's file says whose it is, wherever that runs.
    let has_it_reviewed = |folder: &str, by_file: bool| {
        its.state().folder = Some(folder.to_owned());
        if by_file {
            let file = its.file("feat-x").to_string_lossy().into_owned();
            its.state().sets.insert("TURN_FILE", file);
        }
        assert!(review(&["diff", "feat/y"], &mut |_| {}).is_ok());
        its.state().folder = None;
        its.state().sets.remove("TURN_FILE");
    };
    let forgets = || drop(its.git("config --unset branch.feat/y.coordLead"));
    has_it_reviewed(&tree, false);
    its.is("keep", "feat/x", OPEN);
    its.stays();
    // The same while it has a worktree of its own for that. Not if that is another topic, with a workspace.
    forgets();
    its.git(&format!("worktree add -q {second} feat/y"));
    its.is("done", "feat/x", "all in main");
    has_it_reviewed(&tree, false);
    its.is("keep", "feat/x", OPEN);
    its.stays();
    // Also when the review ran in that one.
    forgets();
    has_it_reviewed(&second, true);
    its.is("keep", "feat/x", OPEN);
    // Or in a clone, which has settings of its own.
    forgets();
    its.git(&format!("clone -q -b feat/y {} {clone}", its.main()));
    has_it_reviewed(&clone, true);
    its.is("keep", "feat/x", OPEN);
    // The coordinator is no topic.
    its.opens("w2", &second, "app-coord");
    its.is("keep", "feat/x", OPEN);
    its.list("workspaces")[1]["label"] = json!("feat-y");
    its.passes("").has("in main").lacks("from feat/y");
    its.passes("--remove-done").has("w1 feat-x: removed");
}

// --- Its conversations ---

/// Its lead had the conversation abc-1, and is through.
fn through() -> Value {
    json!({"version": 1, "session": "abc-1", "turn": {"n": 1, "ended": 5, "how": "done"}})
}

/// feat/x is merged, and feat/y has an open pull request, #8, and no workspace.
pub fn with_a_conversation() -> Topic {
    let its = worked_in();
    its.new_branch("feat/y");
    its.commit("feat/y");
    its.push("feat/y");
    its.open("feat/y", 8, json!({}));
    its.has_notes("feat-x", &through());
    its.notes("feat/x", "feat-x.settings", "{}");
    its
}

/// The conversation is about these pull requests: Claude Code notes each that it has worked with, or that was only named.
pub fn linked(its: &Topic, all: &[(&str, i64)]) {
    its.write(CHAT, &links(all));
}

const CHAT: &str = ".claude/projects/-app/abc-1.jsonl";

fn links(all: &[(&str, i64)]) -> String {
    let link = |(repo, number): &(&str, i64)| {
        let link = json!({"type": "pr-link", "sessionId": "abc-1", "prNumber": number, "prRepository": repo});
        format!("{}\n{link}\n", json!({"type": "user"}))
    };
    all.iter().map(link).collect()
}

/// Without a review, as with Review none.
#[test]
fn a_pull_request_in_its_conversation_is_left_to_the_coordinator() {
    let its = with_a_conversation();
    let more = format!("all in main, but {NAMED}");
    linked(&its, &[("example/app", 8)]);
    its.is("read", "feat/x", &more);
    its.stays_by_itself();
    // A worker's as well, and by the name that the repository had then. Not one of another with that number.
    its.has_no_notes("feat-x");
    its.has_notes("feat-x-tests", &through());
    linked(&its, &[("example/earlier", 8)]);
    its.is("read", "feat/x", &more);
    // Also if nobody knows what became of its last turn.
    its.has_notes("feat-x", &json!({"version": 1, "ordered": 4_000_000_000_i64}));
    let mark = its.file("feat-x-tests").with_extension("json.unknown.a");
    fs::write(&mark, "").unwrap();
    its.is("read", "feat/x", &more);
    its.has_no_notes("feat-x");
    fs::remove_file(mark).unwrap();
    // One that isn't there is none.
    for none in [("example/other", 8), ("example/gone", 8), ("example/app", 99)] {
        linked(&its, &[none]);
        its.is("done", "feat/x", "all in main");
    }
    // Nor one that is another topic's, or closed.
    linked(&its, &[("example/app", 8)]);
    its.opens("w2", &its.tree("feat/y"), "feat-y");
    its.passes("").has("in main").lacks("from feat/y");
    its.list("workspaces").pop();
    its.list("pulls")[0]["state"] = json!("closed");
    its.is("done", "feat/x", "all in main");
    // Named, it goes, and that pull request stays.
    its.list("pulls")[0]["state"] = json!("open");
    its.is("read", "feat/x", &more);
    its.passes("--remove w1").has("w1 feat-x: removed");
    assert_eq!(its.at_remote("feat/y"), its.head("feat/y"));
}

/// Nobody hears of the rest otherwise: whoever reads that line, and then names the topic, goes by it.
#[test]
fn a_named_pull_request_hides_nothing_else() {
    let its = with_a_conversation();
    linked(&its, &[("example/app", 8)]);
    let stays_with = |what: &str| {
        let why = format!("all in main, but {NAMED}. Also, {what}");
        its.passes("").has("keep ").has(&why);
        its.stays();
        let said = its.fails("--check w1", 1);
        said.has(&format!("feat-x: not finished ({why}"));
        said
    };
    let ordered = with(through(), "ordered", json!(1_772_409_600));
    // What the user wrote to a worker is in no file of its lead's, which is all that wait-agent.sh reads.
    its.has_notes("feat-x", &ordered);
    its.has_notes("feat-x-tests", &json!({"version": 1, "role": "worker", "user_wrote": 1_772_409_900}));
    stays_with("the user wrote to feat-x-tests, a worker of feat-x, at ");
    // To the lead as well: then it's both. The user can still drop it.
    its.has_notes("feat-x", &with(ordered, "user_wrote", json!(1_772_409_700)));
    let said = stays_with("the user wrote to feat-x-tests, ");
    said.has(". Also, the user wrote to it at ").has("dropping it would lose:").state();
    // Once the coordinator has written to the lead, it's as before.
    its.has_notes("feat-x", &with(through(), "ordered", json!(1_772_410_000)));
    its.is("read", "feat/x", &format!("all in main, but {NAMED}"));
    its.has_no_notes("feat-x-tests");
    its.has_notes("feat-x", &with(through(), "handover", stuck()));
    stays_with("its lead handed over as stuck at ");
    its.has_notes("feat-x", &with(through(), "turn", json!({"n": 1, "ended": 5, "how": "died"})));
    stays_with("its lead was in the middle of its work, or waits for a job");
    its.has_notes("feat-x", &with(through(), "orders", json!([{"n": 1, "at": 1_772_409_600, "text": "do it"}])));
    stays_with("its lead hasn't read yet what it was told last");
    its.is_broken("feat-x");
    its.has_notes("feat-x-tests", &json!({"version": 1, "session": "abc-1", "ordered": 1_772_409_600}));
    stays_with("nobody knows whether the user wrote to feat-x, ");
    its.has_no_notes("feat-x-tests");
    // Nor does it hide another pull request, or that nobody can tell the rest.
    its.has_notes("feat-x", &through());
    its.git("branch -q feat/z");
    its.push("feat/z");
    its.open("feat/z", 9, json!({}));
    linked(&its, &[("example/app", 8), ("example/app", 9)]);
    let other = NAMED.replace("#8 from feat/y", "#9 from feat/z");
    its.is("read", "feat/x", &format!("all in main, but {NAMED}. Also, {other}"));
    linked(&its, &[("example/down", 8), ("example/app", 8)]);
    its.is("ask", "feat/x", &format!("{NOBODY}: {NO_ANSWER}. Also, {NAMED}"));
    its.passes("--remove w1").has("left alone");
    its.is_there();
}

fn stuck() -> Value {
    json!({"state": "stuck", "at": 1_772_409_600, "turn": 1})
}

/// With no pull request it's for the coordinator to read, but all of it.
#[test]
fn nor_does_another_branch() {
    let its = with_a_conversation();
    linked(&its, &[("example/other", 8)]);
    its.git_there("switch -q -c feat/z");
    its.commit("feat/x");
    its.git_there("switch -q feat/x");
    let wrote = json!({"ordered": 1_772_409_600, "user_wrote": 1_772_409_700, "handover": stuck()});
    its.has_notes("feat-x", &and(through(), wrote));
    let said = its.passes("");
    said.has("read ").has("all in main, but its lead has feat/z too, with commits in no merged pull request. Also, ");
    said.has(". Also, the user wrote to it at ").has(". Also, its lead handed over as stuck at ");
    its.stays_by_itself();
}

/// A worktree is never taken for one with nothing open then, and yet can go: with what the user saw and agreed to.
#[test]
fn what_nobody_can_tell_of_its_conversations_is_left_to_the_user() {
    let its = with_a_conversation();
    let is_asked = |why: &str| {
        its.is("ask", "feat/x", &format!("{NOBODY}: {why}"));
        its.stays_by_itself();
        its.passes("--remove w1").has(&format!("w1 feat-x: ask ({NOBODY}: {why}), left alone"));
        its.is_there();
    };
    // Claude Code deletes them after a while.
    is_asked("the conversation abc-1: Claude Code has no record of it");
    // Not if nobody has told it anything, as a worker's in a tab that was never used.
    its.has_notes("feat-x-spare", &json!({"version": 1, "session": "abc-2"}));
    linked(&its, &[("example/other", 8)]);
    its.is("done", "feat/x", "all in main");
    its.has_no_notes("feat-x-spare");
    its.write(CHAT, &(links(&[("example/other", 8)]) + r#"{"type":"pr-link","prNumber":8,"prRepo"#));
    is_asked("the conversation abc-1: a line of it is broken");
    linked(&its, &[("example/down", 8)]);
    is_asked(NO_ANSWER);
    // The user decides by all that there is.
    its.has_notes("feat-x", &with(through(), "handover", stuck()));
    its.passes("").has("ask ").has("(https://api.github.com/graphql). Also, its lead handed over as stuck at ");
    // The same of a lead's own file, if that lead asks for itself. Of any other the verdict says so anyway.
    linked(&its, &[("example/other", 8)]);
    its.is_broken("feat-x");
    its.passes("").has("read ").has("but nobody knows whether the user wrote to feat-x");
    let said = its.fails("--check w1 --but w1:p1", 1);
    said.has(&format!("feat-x: not finished ({NOBODY}: what the hook of feat-x had to write down is missing or can't be read"));
    its.has_a_mark("feat-x");
    its.has_no_notes("feat-x");
    its.fails("--check w1 --but w1:p1", 1)
        .has(&format!("{NOBODY}: what the hook of feat-x had to write down is missing or can't be read"));
    let seen = said.has("dropping it would lose:").state();
    its.passes(&format!("--drop w1 {seen}")).has("w1 feat-x: removed");
}

/// It had to be emptied, as nothing else could be written there, or there never was one, only a mark that something couldn't be written
/// down: what it has open nobody can tell. Nor what the user wrote to it, and once the file is gone nothing says so any more.
#[test]
fn the_file_of_a_worker_that_cannot_be_read_keeps_it() {
    let its = with_a_conversation();
    linked(&its, &[("example/other", 8)]);
    // It can't be dropped before that, also not as the user has seen it earlier.
    its.commit("feat/x");
    let seen = its.fails("--check feat-x", 1).state();
    its.lands("feat/x");
    its.push("feat/x");
    let file = its.file("feat-x-tests");
    let why = format!("{UNREAD} {}*", file.display());
    let is_kept = || {
        its.passes(&format!("--drop feat-x {seen}")).has(&format!("feat-x: it can't be dropped ({why}), left alone"));
        its.is_there();
    };
    its.is_broken("feat-x-tests");
    for (has_file, marked) in [(true, false), (true, true), (false, true)] {
        if marked {
            its.has_a_mark("feat-x-tests");
        }
        if !has_file {
            its.has_no_notes("feat-x-tests");
            // Nor if the coordinator has written to its lead since, and so has read that.
            its.has_notes("feat-x", &with(through(), "ordered", json!(4_000_000_000_i64)));
        }
        its.is("keep", "feat/x", &why);
        its.stays();
        let said = its.fails("--check feat-x", 1);
        said.has(&format!("not finished ({why})")).has("it can't be dropped before that").lacks("state:");
        is_kept();
    }
    // Also if that isn't why it's not finished.
    its.mark("feat/x", "coordHold", "true");
    let said = its.fails("--check feat-x", 1);
    said.has("not finished (on hold)").has(&format!("it can't be dropped yet: {why}")).lacks("state:");
    is_kept();
    its.git("config --unset branch.feat/x.coordHold");
    // As it says.
    its.has_notes("feat-x", &through());
    its.has_no_marks("feat-x-tests");
    its.is("done", "feat/x", "all in main");
}
