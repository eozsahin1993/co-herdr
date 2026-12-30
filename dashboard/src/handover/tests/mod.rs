//! handover.sh in a made-up world. With the real git, and with wait-agent.sh, which says what was handed over, it's in
//! tests/test-handover.sh.

use super::data::Lead;
use super::logic::{weigh, Fields, Pull, Pushed};
use super::{hands_over, view};
use crate::shared::turn::{Handover, Notes, State};
use crate::world::{and, World, BEGIN, MAIN};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const FIELDS: &str =
    "user: People stay signed in.\nThey can try it on the test site.\ntested: login tests: 14 passed\nreview: two \
                      findings, both fixed\nopen: nothing";

/// The lead of fix/y, which the coordinator has asked for something, and whose branch has a commit.
struct Its {
    w: World,
    lead: Lead,
}

fn lead() -> Its {
    let w = World::new();
    w.topic("w1", "fix/y", "working");
    w.commit("fix/y");
    let its = Its { lead: Lead { file: PathBuf::from(w.common()).join("worktrees/fix-y/turns/fix-y.json") }, w };
    its.asked();
    its
}

/// The same, and that commit is pushed, reviewed and green, as #7.
fn done() -> Its {
    let its = lead();
    its.w.push("fix/y");
    its.w.reviewed("fix/y");
    its.w.open("fix/y", 7, json!({"headRefOid": its.w.head("fix/y")}));
    its.ci("success");
    its
}

fn run(how: &str) -> Value {
    json!({"workflowName": "checks", "workflowDatabaseId": 5, "event": "pull_request", "status": "completed", "conclusion": how, "databaseId": 1})
}

impl Its {
    /// Its hook has written down that a turn began. It has handed over nothing yet.
    fn asked(&self) {
        let pid = std::process::id();
        let new =
            json!({"version": 1, "agent": "fix-y", "pid": pid, "owed": true, "turn": {"n": 3, "by": "coordinator", "began": 1}});
        self.w.notes("fix/y", "fix-y", &new.to_string());
    }

    fn ci(&self, how: &str) {
        self.runs(vec![run(how)]);
    }

    fn runs(&self, runs: Vec<Value>) {
        *self.w.list("runs") = runs;
    }

    /// What was handed over.
    fn kept(&self) -> Option<Handover> {
        let Notes::Some(record) = crate::ask::turns::notes(&self.lead.file) else { panic!("its file can't be read") };
        record.handover
    }

    /// What it says to one that hands that over, which it does.
    #[track_caller]
    fn takes(&self, state: &State, told: &str) -> String {
        self.asked();
        let said = hands_over(&self.lead, state, told).unwrap_or_else(|why| panic!("refused: {why}"));
        assert_eq!(self.kept().unwrap().state.as_ref(), Some(state));
        said.lines().next().unwrap().to_owned()
    }

    #[track_caller]
    fn refuses(&self, state: &State, told: &str) -> String {
        self.asked();
        let why = hands_over(&self.lead, state, told).expect_err("not refused");
        assert!(self.kept().is_none() && why.contains("Nothing was handed over"), "{why}");
        why
    }

    #[track_caller]
    fn is_ready(&self, facts: &str) {
        let x = self.w.head("fix/y");
        assert_eq!(self.takes(&State::Ready, FIELDS), format!("Handed over as ready: {facts} · commit {x} · reviewed at {x}"));
    }

    /// Only that is wrong.
    #[track_caller]
    fn isnt_ready(&self, why: &str) {
        assert_eq!(self.refuses(&State::Ready, FIELDS), format!("Nothing was handed over:\n- {why}"));
    }
}

#[test]
fn ready_has_the_fields_and_looks_up_the_rest() {
    let its = done();
    let x = its.w.head("fix/y");
    its.is_ready("#7 · CI green");
    let told = json!({
        "state": "ready", "at": BEGIN as i64, "turn": 3, "commit": x, "user": "People stay signed in.\nThey can try it on the test site.",
        "tested": "login tests: 14 passed", "review": "two findings, both fixed", "open": "nothing",
        "facts": ["#7", "CI green", format!("commit {x}"), format!("reviewed at {x}")]
    });
    let file: Value = serde_json::from_str(&fs::read_to_string(&its.lead.file).unwrap()).unwrap();
    assert_eq!((&file["handover"], &file["role"], &file["turn"]["n"]), (&told, &json!("lead"), &json!(3)));
    let said = hands_over(&its.lead, &State::Ready, FIELDS).unwrap();
    assert!(said.ends_with("\nNow end your turn with your report in plain words, as your last message: the user reads it here."));
    // A commit after the review, such as main merged in.
    its.w.mark("fix/y", "coordReviewed", MAIN);
    assert!(its.takes(&State::Ready, FIELDS).ends_with(&format!("reviewed at {MAIN}, 1 commits ago")));
    its.w.list("pulls")[0]["isDraft"] = json!(true);
    assert!(its.takes(&State::Ready, FIELDS).starts_with("Handed over as ready: #7, a draft · CI green"));
}

#[test]
fn ready_is_refused_until_all_is_right() {
    let its = done();
    let old = its.w.head("fix/y");
    its.w.says("uncommitted", "?? new\n");
    its.isnt_ready("1 files have changes that aren't committed: git status");
    its.w.says("uncommitted", "");
    its.w.commit("fix/y");
    let new = its.w.head("fix/y");
    its.isnt_ready(&format!("#7 is at {old}, and the branch here at {new}: push it"));
    its.w.branch("fix/y", |branch| branch.head.clone_from(&old));
    its.ci("failure");
    its.isnt_ready("CI isn't green: checks is failure");
    for how in ["queued", "in_progress", "waiting", "pending", "requested"] {
        its.runs(vec![and(run(""), json!({"status": how}))]);
        its.isnt_ready("CI still runs: checks. Wait for it with watch-ci.sh fix/y in the background");
    }
    its.ci("success");
    its.w.mark("fix/y", "coordReviewed", "");
    let review = "have its reviewer read it with the heel-review skill's review.sh diff";
    its.isnt_ready(&format!("no review of fix/y is known: {review}"));
    its.w.mark("fix/y", "coordReviewed", "1a2b3c4d5e");
    its.isnt_ready(&format!("no review of fix/y is known, only one of 1a2b3c4, a commit it no longer has: {review}"));
    its.w.reviewed("fix/y");
    its.w.list("pulls").clear();
    its.isnt_ready("there is no open pull request from fix/y: open one, or hand over answered if this needs none");
    // One from a fork, with the same name, is someone else's.
    its.w.open("fix/y", 8, json!({"headRefOid": its.w.head("fix/y"), "isCrossRepository": true}));
    its.isnt_ready("there is no open pull request from fix/y: open one, or hand over answered if this needs none");
}

/// As may-merge.sh sees it: that one says no if it should have run.
#[test]
fn skipped_checks_are_said() {
    let its = done();
    its.ci("skipped");
    its.is_ready("#7 · all of checks was skipped");
    // By how they went, not by a word in the name of the branch.
    its.runs(vec![and(run("skipped"), json!({"headBranch": "fix/success-toast"}))]);
    its.is_ready("#7 · all of checks was skipped");
    let push = |how: &str, id: i64, branch: &str| {
        and(run(how), json!({"event": "push", "databaseId": id, "headBranch": branch, "headSha": its.w.head("fix/y")}))
    };
    its.runs(vec![run("skipped"), and(run("success"), json!({"event": "push", "databaseId": 2}))]);
    its.is_ready("#7 · CI green");
    let asked = format!("--branch fix/y --commit {}", its.w.head("fix/y"));
    assert!(its.w.calls().iter().any(|call| call.starts_with("gh run list") && call.ends_with(&asked)));
    // Another workflow that has only skipped runs is said beside one that is green.
    let docs = and(run("skipped"), json!({"workflowName": "docs"}));
    its.runs(vec![run("success"), docs.clone()]);
    its.is_ready("#7 · all of docs was skipped · CI green");
    its.runs(vec![run("neutral"), docs]);
    its.is_ready("#7 · all of docs was skipped");
    // The branch had another name when they ran.
    its.runs(vec![push("failure", 3, "feat/old")]);
    its.isnt_ready("CI isn't green: checks is failure");
    // A try before the push is none, however it went.
    its.runs(vec![push("success", 3, "try/1a2b3c4-1766990000")]);
    let x = its.w.head("fix/y");
    its.isnt_ready(&format!(
        "CI hasn't run on fix/y at {x}, only on a try of it, where a run ends as a success, whatever failed in it. Wait for its own \
         with watch-ci.sh fix/y in the background"
    ));
    its.runs(vec![push("success", 3, "try/1a2b3c4-1766990000"), push("success", 2, "feat/old")]);
    its.is_ready("#7 · CI green");
    // Even two others, and the later one is green: may-merge.sh says no as well.
    its.runs(vec![push("failure", 3, "feat/older"), push("success", 9, "feat/old")]);
    its.isnt_ready("CI isn't green: checks is failure");
}

#[test]
fn a_topic_on_a_branch_for_tries_is_never_ready() {
    let w = World::new();
    w.topic("w1", "try/x", "working");
    w.reviewed("try/x");
    w.open("try/x", 7, json!({"headRefOid": MAIN}));
    w.notes("try/x", "try-x", r#"{"version": 1}"#);
    let lead = Lead { file: PathBuf::from(w.common()).join("worktrees/try-x/turns/try-x.json") };
    let why = hands_over(&lead, &State::Ready, FIELDS).unwrap_err();
    assert!(why.ends_with("Give try/x another name with git branch -m, and push that"), "{why}");
    assert_eq!(w.called("gh run list"), 0);
}

#[test]
fn all_that_is_missing_is_said_at_once() {
    let its = done();
    let why = its.refuses(&State::Ready, "hello\n\nopen: x");
    let all = [
        "Nothing was handed over:",
        "- no field starts with: hello. They are user:, tested:, review: and open:",
        "- user: is missing",
        "- tested: is missing",
        "- review: is missing",
    ];
    assert_eq!(why, all.join("\n"));
    let long = |letters: usize| format!("user: {}\ntested: y\nreview: z", "ü".repeat(letters));
    its.takes(&State::Ready, &long(800));
    let why = its.refuses(&State::Ready, &long(801));
    assert!(why.ends_with("- user has 801 characters, and 800 is the most: the pull request can have more"), "{why}");
}

/// They come from someone who types, so a field can begin twice, late in its line, or have nothing in it.
#[test]
fn fields_are_read_as_they_are_typed() {
    let its = lead();
    its.takes(&State::Answered, "\n  open:  a\n\n b: c\nUser: d\nuser:\n\n\nopen: e\n\n");
    let kept = its.kept().unwrap();
    assert_eq!((kept.open.as_deref(), kept.user), (Some("a\n\n b: c\nUser: de"), None));
}

#[test]
fn without_ci_only_an_older_commit_is_ready() {
    let its = done();
    let x = its.w.head("fix/y");
    its.runs(vec![]);
    let made = |ago: i64| its.w.state().made.insert(x.clone(), BEGIN as i64 - ago);
    made(120);
    its.is_ready("#7 · no CI run");
    made(119);
    its.isnt_ready(&format!("CI has no run for {x} yet, which is new: wait for it with watch-ci.sh fix/y in the background"));
    its.w.with("no-runs");
    its.is_ready("#7 · CI couldn't be read");
}

#[test]
fn without_agents_that_review_there_is_no_review_to_name() {
    let its = done();
    its.w.settings("- Review: none");
    its.w.mark("fix/y", "coordReviewed", "");
    its.takes(&State::Ready, "user: x\ntested: y");
    assert_eq!(its.kept().unwrap().review.as_deref(), Some("none by an agent, as the project has it"));
    its.takes(&State::Ready, "user: x\ntested: y\nreview: by hand");
    assert_eq!(its.kept().unwrap().review.as_deref(), Some("by hand"));
    its.takes(&State::Answered, "");
    assert_eq!(its.kept().unwrap().review, None);
}

#[test]
fn a_github_out_of_reach_is_said() {
    let its = done();
    let x = its.w.head("fix/y");
    its.w.with("gh-down");
    its.is_ready("GitHub couldn't be read, so neither pull request nor CI were checked");
    let facts = its.takes(&State::Answered, "");
    assert!(facts.ends_with(&format!("nor CI were checked · commit {x}")), "{facts}");
    its.w.with("remote-down");
    its.is_ready("GitHub couldn't be read, so neither pull request nor CI were checked · nor whether it's pushed");
    its.w.without("remote-down");
    its.w.commit("fix/y");
    its.w.reviewed("fix/y");
    its.isnt_ready("fix/y isn't pushed: it's at fix/y@2 here, and at no commit in the remote");
    // Or at an earlier one.
    let mut topic = its.lead.topic(&State::Ready).ok().flatten().unwrap();
    topic.pull = Pull::Unread(Pushed::At(Some("fix/y@1".to_owned())));
    let (wrong, _) = weigh(&State::Ready, &Fields::read(FIELDS), Some(&topic));
    assert_eq!(
        view::wrong(&wrong),
        "Nothing was handed over:\n- fix/y isn't pushed: it's at fix/y@2 here, and at fix/y@1 in the remote"
    );
}

#[test]
fn one_that_was_set_back_is_reviewed_again() {
    let its = done();
    let old = its.w.head("fix/y");
    its.w.commit("fix/y");
    its.w.reviewed("fix/y");
    let new = its.w.head("fix/y");
    its.w.branch("fix/y", |branch| branch.head.clone_from(&old));
    its.isnt_ready(&format!("the review was of {new}, a later commit that the branch was set back from: have {old} reviewed"));
}

#[test]
fn ready_is_on_a_branch() {
    let its = done();
    its.w.branch("fix/y", |branch| branch.detached = true);
    assert!(its.refuses(&State::Ready, FIELDS).contains("- no branch is checked out here: git switch to yours"));
}

#[test]
fn answered_needs_nothing_and_stuck_says_why() {
    let its = lead();
    let x = its.w.head("fix/y");
    assert_eq!(its.takes(&State::Answered, ""), format!("Handed over as answered: commit {x}"));
    let missing = "Nothing was handed over:\n- user: is missing\n- open: is missing";
    assert_eq!(its.refuses(&State::Stuck, ""), missing);
    its.takes(&State::Stuck, "user: The export is not possible yet.\nopen: no access to the bank");
    assert_eq!(its.kept().unwrap().open.as_deref(), Some("no access to the bank"));
    // Its pull request is named, and nothing else is asked of GitHub.
    its.w.open("fix/y", 7, json!({"headRefOid": "older"}));
    assert_eq!(its.takes(&State::Answered, ""), format!("Handed over as answered: #7 · commit {x}"));
    assert_eq!(its.w.called("gh run list"), 0);
}

/// The last turn that is written down is from before then, and says nothing about this one.
#[test]
fn an_agent_without_the_hook_can_hand_over_too() {
    let its = lead();
    let tree = its.w.folder().join("worktrees/app/fix-y").to_string_lossy().into_owned();
    its.w.agent("w1:p1", json!({"cwd": tree}));
    let who = || Lead::by_pane().map(|lead| lead.file).map_err(|why| view::why_not(&why));
    let no_name = "handover.sh: this isn't the pane of an agent that herdr has a name for. Nothing was handed over";
    assert_eq!(who().unwrap_err(), no_name);
    its.w.state().sets.insert("HERDR_PANE_ID", "w1:p1".to_owned());
    assert_eq!(who().unwrap(), its.lead.file);
    its.w.notes("fix/y", "fix-y", r#"{"version": 1, "turn": {"n": 3}}"#);
    hands_over(&its.lead, &State::Answered, "").unwrap();
    assert_eq!(its.kept().unwrap().turn, None);
    its.w.agent("w1:p1", json!({"name": null}));
    assert_eq!(who().unwrap_err(), no_name);
}

#[test]
fn the_usage_is_what_the_script_says_at_its_top() {
    let script = include_str!("../../../../skills/heel-watch/handover.sh");
    let lines = script.lines().skip(4).take(17).map(|line| line.strip_prefix("# ").or(line.strip_prefix('#')).unwrap());
    assert_eq!(lines.collect::<Vec<_>>().join("\n"), view::USAGE);
}
