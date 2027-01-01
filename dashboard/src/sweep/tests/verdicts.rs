//! What the list says of a topic, with the real git.

use super::git::{merged, repo, topic, Topic};
use serde_json::json;

const JOB: &str = "its lead or a worker has a background job running";
const NO_PULL: &str = "commits in no merged pull request";

#[test]
fn one_that_somebody_works_in_is_kept() {
    let its = merged();
    its.is_now("w1", "working");
    its.is("keep", "feat/x", "its lead or a worker is working");
    its.is_now("w1", "blocked");
    its.is("keep", "feat/x", "its lead or a worker is blocked: it waits on an answer");
    its.is_now("w1", "idle");
    its.shows("w1", "⏺ Tests run in the background.", "⏵⏵ auto mode on · 1 shell · ↓ to manage");
    its.is("keep", "feat/x", JOB);
    its.shows("w1", "⏺ Reviewing.", "\n  ⏵⏵ auto mode on · 4 background tasks · /tasks to see subagents");
    its.is("keep", "feat/x", JOB);
    its.stays();
}

/// A topic that shows a test, a diff or an old turn's line about shells isn't busy.
#[test]
fn text_about_shells_on_the_screen_is_no_background_job() {
    let its = merged();
    let text = "  ⎿  +  screen w1 \"1 shell still running\"\n· 2 shells · ↓ to manage\n✻ Worked for 26s · done 12:24 PM · 1 shell still running";
    its.shows("w1", text, "⏵⏵ auto mode on (shift+tab to cycle) · PR #7");
    its.is("done", "feat/x", "all in main");
}

fn dark(pane: &str) -> String {
    format!(
        "nobody can tell whether {JOB}, as the pane {pane} shows nothing or can't be read. Look at it, and close it if nothing runs there"
    )
}

/// An agent always shows something, unlike a shell.
#[test]
fn one_whose_agent_shows_nothing_is_kept() {
    let its = merged();
    its.fails_when(|call| call.starts_with("herdr pane read"));
    its.is("keep", "feat/x", &dark("w1"));
    its.stays();
    its.fails_when(|_| false);
    let pane = |id: &str, agent: bool| {
        let agent = agent.then_some("claude");
        its.list("panes").push(json!({"workspace_id": "w1", "pane_id": id, "agent": agent}));
    };
    pane("p1", true);
    for nothing in ["", "\n  \n"] {
        its.says("screen-p1", nothing);
        its.is("keep", "feat/x", &dark("p1"));
        its.stays();
    }
    // A job that another one shows is a job.
    pane("p3", true);
    its.shows("p3", "x", "⏵⏵ auto mode on · 1 shell");
    its.is("keep", "feat/x", JOB);
    its.shows("p3", "x", "⏵⏵ auto mode on");
    its.shows("p1", "x", "⏵⏵ auto mode on");
    its.is("done", "feat/x", "all in main");
    pane("p2", false);
    its.says("screen-p2", "");
    its.is("done", "feat/x", "all in main");
}

#[test]
fn one_on_hold_is_kept() {
    let its = merged();
    its.mark("feat/x", "coordHold", "true");
    its.is("keep", "feat/x", "on hold");
    its.stays();
}

#[test]
fn one_with_uncommitted_files_is_kept() {
    let its = merged();
    its.puts("new", "");
    its.is("keep", "feat/x", "uncommitted files");
    its.stays();
}

#[test]
fn one_with_an_open_pull_request_is_kept() {
    let its = topic();
    its.commit("feat/x");
    its.open("feat/x", 7, json!({}));
    its.is("keep", "feat/x", "pull request #7 is open");
    its.stays();
}

#[test]
fn one_with_nothing_committed_is_kept() {
    let its = topic();
    its.is("keep", "feat/x", "nothing committed yet");
    its.stays();
}

/// The other reasons to keep it come before the detached HEAD's own.
#[test]
fn a_detached_worktree_shows_every_reason_in_its_column() {
    let its = topic();
    its.git_there("checkout -q --detach");
    its.is("keep", "(detached)", "detached HEAD: look at it yourself");
    its.stays();
    its.is_now("w1", "working");
    its.is("keep", "(detached)", "its lead or a worker is working");
    its.is_now("w1", "idle");
    its.shows("w1", "", "⏵⏵ auto mode on · 2 shells");
    its.is("keep", "(detached)", JOB);
    its.without("screen-w1");
    its.puts("new", "");
    its.is("keep", "(detached)", "uncommitted files");
    its.passes("--remove w1").has("w1 feat-x: keep (uncommitted files), left alone");
    assert!(!its.was_called("gh pr list"), "without a branch there is nothing to ask for");
}

/// A squash merge: the branch's commits aren't in main.
#[test]
fn one_is_done_once_all_of_it_is_merged() {
    merged().is("done", "feat/x", "all in main");
    let its = topic();
    its.commit("feat/x");
    its.is("ask", "feat/x", NO_PULL);
    its.stays();
    its.merged("feat/x", 7, json!({"headRefOid": its.head("feat/x")}));
    its.is("done", "feat/x", "pull request #7 is merged");
    // Commits that came after the merge.
    its.commit("feat/x");
    its.is("ask", "feat/x", NO_PULL);
    its.stays();
}

#[test]
fn commits_that_only_github_has_are_for_the_user() {
    let its = merged();
    let other = its.elsewhere();
    its.git(&format!("-C {other} push -q origin feat/x"));
    its.is("ask", "feat/x", "commits on GitHub that are neither here nor in main");
    its.stays();
    its.fails("--check w1", 1).has("from-elsewhere");
}

#[test]
fn one_that_others_build_on_is_kept() {
    let its = merged();
    its.open("feat/y", 8, json!({"baseRefName": "feat/x"}));
    its.is("keep", "feat/x", "pull request #8 is based on it");
    its.stays();
    its.passes("--drop w1 123456789abc").has("w1 feat-x: keep (pull request #8 is based on it), left alone");
    its.is_there();
}

#[test]
fn one_is_never_done_when_github_cannot_say() {
    let its = topic();
    its.commit("feat/x");
    its.merged("feat/x", 7, json!({"headRefOid": its.head("feat/x")}));
    its.open("feat/x", 8, json!({}));
    // It answers the first question, about the repository, and then no more.
    its.fails_when(|call| call.starts_with("gh ") && !call.starts_with("gh repo"));
    its.passes("").has("can't tell what's open in it");
    its.passes("--remove w1").has("can't tell what's open in it, left alone");
    its.runs("--remove-done").lacks("removed");
    its.is_there();
}

// --- Which are listed ---

#[test]
fn only_the_other_topics_of_this_repository_are_listed() {
    let its = repo();
    its.begins("w1", "own/tree");
    let theirs = json!({"is_linked_worktree": true, "repo_key": "/code/other/.git", "checkout_path": "/elsewhere"});
    its.list("workspaces").push(json!({"workspace_id": "w2", "label": "theirs", "agent_status": "idle", "worktree": theirs}));
    its.state().on = "own/tree".to_owned();
    its.passes("").is("");
}

#[test]
fn coordinators_and_the_general_session_are_no_topics() {
    let its = repo();
    for label in ["coordinator", "general", "web-coord"] {
        its.opens(&format!("ws-{label}"), &its.tree(label), label);
    }
    its.passes("").is("");
    its.passes("--remove ws-general").has("ws-general: not a topic's worktree of this repo, left alone");
    its.begins("w1", "docs/foo-general");
    its.passes("").has("docs-foo-general");
}

// --- One by one, before it's dropped ---

#[test]
fn a_check_says_what_dropping_it_would_lose() {
    let its = merged();
    its.passes("--check w1").is("feat-x: done (all in main)");
    its.commit("feat/x");
    its.puts("new", "");
    let said = its.fails("--check feat-x", 1);
    said.has("not finished (uncommitted files)").has("?? new").has("commits that are not in main, 1:");
    its.is_there();
}

#[test]
fn a_drop_names_the_ignored_files() {
    let its = topic();
    its.commit("feat/x");
    for (name, text) in [(".gitignore", ".env\nbuilt/\n"), ("built/a", ""), ("built/b", ""), (".env", "")] {
        its.puts(name, text);
    }
    let said = its.fails("--check w1", 1);
    said.has("files and folders that git ignores, 2:").has("  .env").has("  built/").lacks("built/a");
}

/// What the user wrote to its lead, at that time, after the coordinator's last word.
fn wrote(its: &Topic, at: f64) {
    its.has_notes("feat-x", &json!({"version": 1, "ordered": 1_772_409_600, "user_wrote": at}));
}

/// Whatever else is open. Not once the coordinator wrote to it, nor to a lead that asks for itself. The state doesn't change with it, as
/// the user's yes to a drop can go to that lead.
#[test]
fn a_check_says_that_the_user_wrote_to_its_lead() {
    let its = topic();
    its.commit("feat/x");
    let before = its.fails("--check w1", 1).lacks("the user wrote").state();
    let mut notes = json!({"version": 1, "ordered": 1_772_409_000, "user_wrote": 1_772_409_900,
        "handover": {"state": "ready", "at": 1_772_409_600, "turn": 1}, "turn": {"n": 2, "ended": 1_772_409_950, "how": "done"}});
    its.has_notes("feat-x", &notes);
    let said = its.fails("--check w1", 1);
    said.has("commits that are not in main, 1:").has("the user wrote to it at ").has(", after it handed over");
    assert_eq!(said.state(), before);
    assert_eq!(its.fails("--check w1 --but w1:p1", 1).lacks("the user wrote").state(), before);
    notes["ordered"] = json!(1_772_410_000);
    its.has_notes("feat-x", &notes);
    its.fails("--check w1", 1).lacks("the user wrote");
}

/// A lead that cleans up its own topic may not know what they told its worker.
#[test]
fn and_to_a_worker_also_if_the_lead_asks() {
    let its = merged();
    wrote(&its, 1_772_409_900.0);
    its.passes("--check w1 --but w1:p1").is("feat-x: done (all in main)");
    its.has_notes("feat-x-tests", &json!({"version": 1, "role": "worker", "user_wrote": 1_772_409_700}));
    let said = its.fails("--check w1 --but w1:p1", 1);
    said.has("feat-x: not finished (all in main, but the user wrote to feat-x-tests, a worker of feat-x, at ");
    said.lacks("the user wrote to it").state();
    // Between that look and the end of its turn, too. What they wrote to the lead itself was to clean up.
    let said = its.passes_after("w1:p1 gone", "--remove w1");
    said.has("w1 feat-x: read (the user wrote to feat-x-tests, ").has("left alone, as that came after the last look at it");
    its.is_there();
    assert_eq!(its.marked("feat/x", "coordTold"), None, "the coordinator doesn't know yet");
    its.has_no_notes("feat-x-tests");
    its.passes_after("w1:p1 gone", "--remove w1").has("w1 feat-x: removed");
}

/// Whoever names a topic goes by an earlier look.
#[test]
fn one_that_the_user_wrote_to_since_the_last_look_stays() {
    let its = merged();
    its.has_notes("feat-x", &json!({"version": 1, "ordered": 1_772_409_600}));
    its.passes("").has("done ");
    let stays_once = || {
        let said = its.passes("--remove w1");
        said.has("w1 feat-x: read (the user wrote to it at ");
        said.has("), left alone, as that came after the last look at it. Once it's settled, it can go");
        its.is_there();
    };
    wrote(&its, 1_772_409_700.0);
    stays_once();
    // The list and a check are such looks, but not what comes after them.
    let now = its.state().now;
    for look in ["", "--check w1"] {
        wrote(&its, now + 5.0);
        stays_once();
        its.passes(look).has("the user wrote to it at ");
        stays_once();
    }
    // Nor one that couldn't say it.
    wrote(&its, now - 5.0);
    its.git("config --unset branch.feat/x.coordTold");
    its.fails_when(|call| call.starts_with("git ") && call.contains(" --ignored "));
    its.fails("--check w1", 1).lacks("the user wrote to it");
    its.fails_when(|_| false);
    stays_once();
}

/// Who has just read it, in the list or in a check.
#[test]
fn and_goes_once_that_was_read() {
    for look in ["", "--check w1"] {
        let its = merged();
        let now = its.state().now;
        wrote(&its, now - 5.0);
        its.passes(look).has("the user wrote to it at ");
        its.passes("--remove w1").has("w1 feat-x: removed");
    }
}

/// The hourly round leaves one whose lead isn't through, and whoever has read why can name it. That its hook writes this down is in
/// hook/tests/.
#[test]
fn one_whose_lead_is_not_through_is_left_to_the_coordinator() {
    let its = merged();
    its.in_tab("w1", 1, "feat-x", "idle");
    let now = its.state().now;
    let left = |why: &str| {
        its.passes("").has("read ").has(&format!("all in main, but {why}"));
        its.stays_by_itself();
    };
    let ended = json!({"n": 2, "by": "coordinator", "began": now - 90.0, "ended": now - 60.0, "how": "done"});
    let mut notes = json!({"version": 1, "ordered": now - 100.0, "owed": true, "turn": {"n": 1, "began": now - 100.0}});
    its.has_notes("feat-x", &notes);
    left("its lead was in the middle of its work, or waits for a job or a wake-up of its own");
    notes["turn"] = ended;
    its.has_notes("feat-x", &notes);
    left("its lead has yet to hand over what the coordinator last asked it for");
    notes["owed"] = json!(false);
    notes["handover"] = json!({"state": "answered", "at": now - 61.0, "turn": 2, "commit": its.head("feat/x")});
    its.has_notes("feat-x", &notes);
    left("its lead handed over as answered at ");
    its.passes("").has(", and waits for the coordinator");
    // The same for one that is gone.
    its.list("agents").clear();
    left("its lead handed over as answered at ");
    its.in_tab("w1", 1, "feat-x", "idle");
    // As ready it waits for the merge, and that is done. Also once its branch has moved on, as all of that is merged.
    notes["handover"]["state"] = json!("ready");
    its.has_notes("feat-x", &notes);
    its.is("done", "feat/x", "all in main");
    notes["handover"]["commit"] = json!("0000000");
    its.has_notes("feat-x", &notes);
    its.is("done", "feat/x", "all in main");
    // What the user wrote to a worker counts as well, until the coordinator writes to its lead.
    its.has_notes("tests", &json!({"version": 1, "role": "worker", "user_wrote": now - 91.0}));
    left("the user wrote to tests, a worker of feat-x, at ");
    its.has_no_notes("tests");
    // Nobody knows, if it can't be read.
    for broken in
        ["", r#"{"version": 1, "turn":"#, r#"{"version": 2}"#, r#"{"version": 1, "handover": 7}"#, r#"{"version": 1, "turn": 7}"#]
    {
        its.notes("feat/x", "feat-x", broken);
        left("nobody knows whether ");
    }
    its.passes("").has("nobody knows whether its lead is through");
    notes["user_wrote"] = json!(now - 30.0);
    its.has_notes("feat-x", &notes);
    left("the user wrote to it at ");
    // Not if the lead asks about its own topic, as the user has just told it to, nor once they said that it can be merged.
    its.passes("--check w1 --but w1:p1").is("feat-x: done (all in main)");
    its.mark("feat/x", "coordMergeWhen", &format!("{:.0}", now + 5.0));
    its.is("done", "feat/x", "all in main");
    its.git("config --unset branch.feat/x.coordMergeWhen");
    its.passes("--check w1").has("feat-x: done (all in main, but the user wrote to it at ");
    its.passes("--remove w1").has("w1 feat-x: removed");
}
