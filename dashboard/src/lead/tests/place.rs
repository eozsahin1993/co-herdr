//! Whether there's a place for it, and what the queue has of it meanwhile.

use super::{brief, fails, made, path, queued, refused, started, starts, text, world};
use crate::ask::{lock, queue, turns};
use crate::lead::logic::{is_full, keep, Full, Topic};
use crate::lead::view::HAS_BRIEF;
use crate::queue::{brief as kept_brief, list};
use crate::repo::Repo;
use crate::shared::queue::Entry;
use crate::world::{World, BEGIN};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;

/// A limit of 1, and a lead that works. One that is started runs from then on, and works once it has its brief.
fn full() -> World {
    let w = world();
    w.with("lists-new");
    w.with("leads-run");
    w.settings("- Workers: 1");
    w.topic("w1", "feat/a", "working");
    w
}

/// herdr says that of an agent from now on.
fn is(w: &World, name: &str, status: &str) {
    let mut agents = w.list("agents");
    let agent = agents.iter_mut().find(|agent| agent["name"] == name).unwrap_or_else(|| panic!("no {name}"));
    agent["agent_status"] = json!(status);
}

/// The last start has ended, as its process does. Here it's this one, which goes on.
fn ended() {
    queue::change(|all| all.iter_mut().for_each(|entry| entry.by = entry.by.take().map(|_| "1 then".to_owned()))).unwrap();
}

fn gone(w: &World, name: &str) {
    w.list("agents").retain(|agent| agent["name"] != name);
}

fn prompted(w: &World, name: &str) -> usize {
    w.called(&format!("herdr agent prompt {name} "))
}

/// The begin of each line of queue.sh.
fn todo(next: bool) -> Vec<String> {
    let lines = list(&Repo::here().unwrap(), next).unwrap();
    lines.iter().map(|line| line.split_whitespace().take(2).collect::<Vec<_>>().join(" ")).collect()
}

/// Queues them all, each with its brief.
fn queues(w: &World, names: &[&str]) {
    for name in names {
        assert!(starts(&[&format!("fix/{name}"), "--brief", &brief(w, name)])[0].starts_with(&format!("queued fix/{name}, ")));
    }
}

#[test]
fn at_the_limit_a_topic_is_queued_with_all_that_it_needs() {
    let w = full();
    let before = made(&w);
    let words = ["fix/x", "--brief", &brief(&w, "x"), "--setup", "touch ready", "--model", "opus", "--effort", "high"];
    assert_eq!(
        starts(&words),
        ["queued fix/x, with its brief: 1 leads and workers are already busy, and the project allows 1 at once (Busy at once: 1). \
          listen.sh and quiet.sh say when there's a place for it: then run start-lead.sh fix/x"]
    );
    assert_eq!(made(&w), before);
    let file = queue::file().unwrap();
    let all: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let x = json!({"branch": "fix/x", "brief": text("x"), "setup": "touch ready", "model": "opus", "effort": "high", "at": BEGIN as i64});
    assert_eq!(all, json!([x]));
    assert_eq!((kept_brief("fix/x").unwrap(), todo(false), todo(true)), (text("x"), vec!["queue fix/x".to_owned()], vec![]));
    // The brief is the user's words, for nobody else on this computer.
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);

    // A new session knows nothing of it but what the file has, and the file it came from is gone.
    fs::remove_file(w.folder().join("x.md")).unwrap();
    is(&w, "feat-a", "idle");
    assert_eq!(todo(true), ["start fix/x"]);
    let said = starts(&["fix/x"]);
    assert!(said[0].starts_with("lead fix-x: ") && said[0].ends_with("model opus, effort high"), "{said:?}");
    assert_eq!(said[1..], ["it has its brief. Have the heel-watch skill's listen.sh running in the background: that tells when it's done or needs you"]);
    assert!(fs::exists(path(&w, "fix-x") + "/ready").unwrap(), "its setup didn't run");
    assert!(w.calls().join("\n").contains(&format!("herdr agent prompt fix-x {}\n", text("x"))));
    assert_eq!((queued(), file.exists()), (vec![], false));
}

/// Of its own project's leads and workers. Nobody else's, no coordinator's, and not the one whose worktree this runs in.
#[test]
fn only_the_busy_ones_of_its_project_count() {
    let w = full();
    w.settings("- Workers: 2");
    w.topic("w2", "feat/b", "blocked");
    w.topic("w3", "feat/c", "idle");
    w.topic("w4", "feat/d", "done");
    let busy = "2 leads and workers are already busy, and the project allows 2 at once (Busy at once: 2)";
    assert!(refused(&w, &["fix/x"]).starts_with(busy));
    is(&w, "feat-b", "idle");
    starts(&["fix/x"]);
    is(&w, "fix-x", "idle");
    w.settings("- Workers: 1");
    // A coordinator's own worktree, in which this runs, may be called anything.
    "feat/a".clone_into(&mut w.state().on);
    w.topic("w5", "web-coord", "working");
    w.topic("w6", "general", "working");
    w.goes_to("other");
    w.topic("w7", "feat/x", "working");
    w.goes_to("app");
    starts(&["fix/z"]);
    // But a lead whose name only looks like general's does.
    w.topic("w8", "docs/foo-general", "working");
    assert!(refused(&w, &["fix/a"]).starts_with("1 leads and workers are already busy"));
}

#[test]
fn without_its_brief_it_is_queued_all_the_same_and_says_so() {
    let w = full();
    let why = refused(&w, &["fix/x"]);
    let lost = "(Busy at once: 1). fix/x is queued, but its brief isn't, and would be lost with your chat. Keep it now: start-lead.sh fix/x --brief <file>";
    assert!(why.ends_with(lost), "{why}");
    // Given later, it keeps its place, and it isn't lost when the topic is only tried again.
    queues(&w, &["y", "x"]);
    assert!(starts(&["fix/x", "--model", "opus"])[0].starts_with("queued fix/x"));
    assert_eq!((queued(), kept_brief("fix/x").unwrap()), (vec!["fix/x".to_owned(), "fix/y".to_owned()], text("x")));
}

#[test]
fn they_start_in_the_order_they_came() {
    let w = full();
    queues(&w, &["x", "y", "z"]);
    is(&w, "feat-a", "idle");
    assert_eq!(todo(false), ["start fix/x", "queue fix/y", "queue fix/z"]);
    // A later one, or a new one, doesn't get the place of the first.
    let first = |branch: &str| {
        format!(
            "queued {branch}, with its brief: fix/x was queued first, and there's a place for it now: start-lead.sh fix/x. Only if the \
             user wants this one before it: queue.sh first {branch}. listen.sh and quiet.sh say when there's a place for it: then \
             run start-lead.sh {branch}"
        )
    };
    assert_eq!(starts(&["fix/y"]), [first("fix/y")]);
    assert_eq!(starts(&["fix/new", "--brief", &brief(&w, "new")]), [first("fix/new")]);
    assert_eq!(queued(), ["fix/x", "fix/y", "fix/z", "fix/new"]);
    assert!(starts(&["fix/x"])[0].starts_with("lead fix-x"));
    // It works now, so the place is taken again.
    assert!(todo(true).is_empty());
    assert!(starts(&["fix/y"])[0].contains("are already busy"));
    is(&w, "fix-x", "done");
    assert!(starts(&["fix/y"])[0].starts_with("lead fix-y"));
    assert_eq!(queued(), ["fix/z", "fix/new"]);
}

#[test]
fn a_raised_or_lifted_limit_makes_places() {
    let w = full();
    queues(&w, &["x", "y", "z"]);
    w.settings("- Workers: 3");
    assert!(starts(&["fix/y"])[0].starts_with("lead fix-y"), "there are two places, and one of them is for fix/x");
    w.settings("");
    starts(&["fix/z"]);
    assert_eq!(queued(), ["fix/x"]);
}

/// Its workspace is opened again, or it goes on in the pane that is there.
#[test]
fn one_whose_worktree_is_there_goes_on_with_that() {
    let w = full();
    queues(&w, &["x"]);
    is(&w, "feat-a", "idle");
    assert!(fails_at_setup(&["fix/x", "--setup", "touch it; false"]).contains(
        ". The brief wasn't sent. fix/x stays queued: once the setup can work, start-lead.sh fix/x goes on from there"
    ));
    assert_eq!((queued(), todo(true)), (vec!["fix/x".to_owned()], vec!["start fix/x".to_owned()]));
    let created = w.called("herdr worktree create");
    let said = starts(&["fix/x", "--setup", "rm it"]);
    assert!(said[0].contains(", pane pNew, "), "{said:?}");
    assert_eq!((w.called("herdr worktree create"), w.called("herdr worktree open"), queued()), (created, 0, vec![]));

    is(&w, "fix-x", "working");
    queues(&w, &["y"]);
    is(&w, "fix-x", "idle");
    fails_at_setup(&["fix/y", "--setup", "false"]);
    w.list("workspaces").retain(|space| space["label"] != "fix-y");
    starts(&["fix/y", "--setup", "true"]);
    assert_eq!((w.called("herdr worktree create"), w.called("herdr worktree open"), queued()), (created + 1, 1, vec![]));
}

#[track_caller]
fn fails_at_setup(words: &[&str]) -> String {
    let why = fails(words);
    assert!(why.starts_with("the setup failed in "), "{why}");
    ended();
    why
}

#[test]
fn a_worktree_that_herdr_shows_without_a_pane_is_said() {
    let w = full();
    queues(&w, &["x"]);
    is(&w, "feat-a", "idle");
    fails_at_setup(&["fix/x", "--setup", "false"]);
    w.list("panes").clear();
    w.list("panes").push(json!({"pane_id": "p9", "workspace_id": "w1"}));
    let why = "the worktree of fix/x is open in herdr without a pane: close its workspace, and run this again";
    assert_eq!(refused(&w, &["fix/x"]), why);
    assert_eq!(queued(), ["fix/x"]);
}

#[test]
fn one_that_never_waited_and_is_refused_isnt_queued() {
    let w = full();
    w.settings("- Workers: 2");
    fails_at_setup(&["fix/x", "--brief", &brief(&w, "x"), "--setup", "false"]);
    w.says("start-errors", "timed out\n");
    fails(&["fix/y", "--brief", &brief(&w, "y")]);
    assert_eq!(queued(), Vec::<String>::new());
}

#[test]
fn a_queued_one_whose_lead_doesnt_come_up_stays_queued() {
    let w = full();
    queues(&w, &["y"]);
    is(&w, "feat-a", "idle");
    w.says("start-errors", "timed out\n");
    let why = fails(&["fix/y"]);
    let begin = "Claude didn't come up ready in pane pNew (a trust prompt?); check it with: herdr agent read fix-y. ";
    let stays = "fix/y stays queued with its brief, which wasn't sent. Once fix-y is ready: start-lead.sh fix/y";
    assert_eq!(why, format!("{begin}{stays}"));
    assert_eq!((queued(), prompted(&w, "fix-y")), (vec!["fix/y".to_owned()], 0));
    assert_eq!(kept_brief("fix/y").unwrap(), text("y"));
}

/// Its hook runs, and hasn't seen the brief: as when its first prompt got lost.
#[test]
fn a_brief_that_isnt_read_is_known() {
    let w = full();
    queues(&w, &["x"]);
    is(&w, "feat-a", "idle");
    fails_at_setup(&["fix/x", "--setup", "false"]);
    let file = turns::file("fix-x", &path(&w, "fix-x"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, json!({"version": 1, "agent": "fix-x", "role": "lead", "pid": std::process::id()}).to_string()).unwrap();
    let said = starts(&["fix/x", "--setup", "true"]);
    assert_eq!((said.last().unwrap().as_str(), prompted(&w, "fix-x"), queued()), (HAS_BRIEF, 1, vec![]));
    let notes = turns::notes(&file);
    let unread: Vec<_> = notes.record().unwrap().unread().map(|order| (order.text.clone().unwrap(), order.kept)).collect();
    assert_eq!(unread, [(text("x"), false)]);
}

#[test]
fn a_lead_that_didnt_get_its_brief_gets_it_the_next_time() {
    let w = full();
    queues(&w, &["x"]);
    is(&w, "feat-a", "idle");
    w.with("prompt-fails");
    let (said, failed) = super::said(&["fix/x"]);
    assert!(said.len() == 1 && said[0].starts_with("lead fix-x: "), "it runs: {said:?}");
    let stays = "fix/x stays queued with its brief, which wasn't sent. Once fix-x is ready: start-lead.sh fix/x";
    let why = format!("the lead fix-x runs, but didn't take its brief: look at it with herdr agent read fix-x. {stays}");
    assert_eq!((failed, queued()), (Some((why, 1)), vec!["fix/x".to_owned()]));
    ended();
    // A question at its start, such as whether to trust the folder. The brief isn't typed into that, nor into what else it works on.
    w.without("prompt-fails");
    is(&w, "fix-x", "blocked");
    let before = prompted(&w, "fix-x");
    assert_eq!(
        refused(&w, &["fix/x"]),
        format!("the lead fix-x waits for an answer: look at it with herdr agent read fix-x. {stays}")
    );
    is(&w, "fix-x", "working");
    let file = brief(&w, "x");
    let other = format!(
        "the lead fix-x works on something else. {stays} --brief {file}. If it has all it needs by now: queue.sh drop fix/x"
    );
    assert_eq!(refused(&w, &["fix/x", "--brief", &file]), other);
    assert_eq!((prompted(&w, "fix-x"), queued()), (before, vec!["fix/x".to_owned()]));
    is(&w, "fix-x", "idle");
    let started = w.called("herdr agent start");
    let has_it = "it has its brief. Have the heel-watch skill's listen.sh running in the background: that tells when it's done or needs you";
    assert_eq!(starts(&["fix/x"]), ["lead fix-x runs already, as its start was cut off after that", has_it]);
    assert_eq!((prompted(&w, "fix-x"), w.called("herdr agent start"), queued()), (before + 1, started, vec![]));
}

/// Its start was cut off after the brief was sent, but before that was noted.
#[test]
fn a_brief_that_was_sent_isnt_sent_again() {
    let w = full();
    queues(&w, &["x"]);
    let all: Value = serde_json::from_str(&fs::read_to_string(queue::file().unwrap()).unwrap()).unwrap();
    is(&w, "feat-a", "idle");
    starts(&["fix/x"]);
    w.queue(&all);
    let before = made(&w);
    let has_it = "the lead fix-x runs, and has the brief that was queued. fix/x isn't queued any more";
    assert_eq!(starts(&["fix/x"]), [has_it]);
    assert_eq!((made(&w), queued()), (before, vec![]));
    // With a brief of its own, that one wasn't sent.
    w.queue(&all);
    let file = brief(&w, "x");
    let more = format!("This brief wasn't sent. If it needs it, once it's ready: tell-agent.sh fix-x - < {file}");
    assert_eq!(starts(&["fix/x", "--brief", &file]), [format!("{has_it}. {more}")]);
}

#[test]
fn a_lead_of_another_project_with_that_name_isnt_its() {
    let w = full();
    queues(&w, &["x"]);
    is(&w, "feat-a", "idle");
    w.goes_to("other");
    w.topic("w9", "fix/x", "idle");
    w.goes_to("app");
    let why = "a live herdr agent is already named fix-x, in another project. fix/x stays queued: start it once that one is gone";
    assert_eq!(refused(&w, &["fix/x"]), why);
    gone(&w, "fix-x");
    // Nor is a worktree in a folder that is called the same.
    let folder = path(&w, "fix-x");
    w.write(".herdr/worktrees/app/fix-x/.git", "/elsewhere/app/.git\n");
    let theirs = format!("{folder} is another project's, in a folder that is called app too. Nothing was started");
    let then = "pick another slug, or start it once that one is gone";
    assert_eq!(refused(&w, &["fix/x"]), format!("{theirs}, and fix/x stays queued: {then}"));
    assert_eq!(queued(), ["fix/x"]);
    w.write(".herdr/worktrees/app/fix-y/.git", "/elsewhere/app/.git\n");
    let theirs = theirs.replace("fix-x", "fix-y");
    assert_eq!(refused(&w, &["fix/y"]), format!("{theirs}: {then}"));
}

/// By another process: it has the topic, and what it's given.
#[test]
fn one_that_is_being_started_is_left_to_that_start() {
    let w = full();
    let x = json!({"branch": "fix/x", "at": BEGIN, "brief": "do it", "by": lock::me()});
    w.queue(&json!([x]));
    assert_eq!(refused(&w, &["fix/x", "--brief", &brief(&w, "x")]), "fix/x is being started already");
    assert_eq!(kept_brief("fix/x").unwrap(), "do it");
    // It has a place, so there is none for another one.
    is(&w, "feat-a", "idle");
    assert!(starts(&["fix/y", "--brief", &brief(&w, "y")])[0].starts_with("queued fix/y, with its brief: 1 leads and workers"));
    // Unless that one was killed.
    w.queue(&json!([{"branch": "fix/x", "at": BEGIN, "brief": "do it", "by": "1 then"}]));
    assert!(starts(&["fix/x"])[0].starts_with("lead fix-x: "));
}

/// A commit on it is what tells a topic that runs already.
#[test]
fn a_branch_that_is_there_already_isnt_queued() {
    let w = full();
    w.space("w2", "fix/x");
    let why = "1 leads and workers are already busy, and the project allows 1 at once (Busy at once: 1). It can't be queued, as there is a branch fix/x already";
    assert_eq!(refused(&w, &["fix/x", "--brief", &brief(&w, "x")]), why);
    assert_eq!(queued(), Vec::<String>::new());
}

#[test]
fn without_a_limit_nothing_is_kept() {
    let w = full();
    w.settings("- Workers: none");
    assert_eq!(
        starts(&["fix/x", "--brief", &brief(&w, "x")])[1..],
        ["it has its brief. Have the heel-watch skill's listen.sh running in the background: that tells when it's done or needs you"]
    );
    assert_eq!(prompted(&w, "fix-x"), 1);
    assert_eq!(starts(&["fix/y"]).len(), 1);
    assert_eq!((prompted(&w, "fix-y"), queue::file()), (0, None));
    assert!(started(&w).0.starts_with("herdr agent start fix-y "));
}

/// Nothing starts by what isn't known, and nothing is written over what can't be read.
#[test]
fn a_queue_that_cant_be_read_or_written_starts_nothing() {
    let w = full();
    w.with("config-locked");
    assert_eq!(refused(&w, &["fix/x", "--brief", &brief(&w, "x")]), "can't keep fix/x in the queue. Nothing was started");
    w.without("config-locked");
    queues(&w, &["x"]);
    let file = queue::file().unwrap();
    fs::write(&file, "[{\"branch\":").unwrap();
    assert!(refused(&w, &["fix/y", "--brief", &brief(&w, "y")]).starts_with("can't read the queued topics in "));
    assert_eq!(fs::read_to_string(file).unwrap(), "[{\"branch\":");
}

// --- The rules alone ---

#[test]
fn a_place_goes_to_who_was_queued_first() {
    let entry = |branch: &str| Entry { branch: Some(branch.to_owned()), ..Entry::default() };
    let all = ["fix/x", "fix/y", "fix/z"].map(entry);
    let names = ["feat-a", "fix-x", "p7"].map(str::to_owned);
    let is_it = |branch: &str, busy: &[usize], max: usize| {
        is_full(&all, branch, &busy.iter().map(|at| Some(&names[*at])).collect::<BTreeSet<_>>(), max)
    };
    let after = |first: &str| Some(Full::After(first.to_owned()));
    assert_eq!(is_it("fix/x", &[], 1), None);
    assert_eq!(is_it("fix/x", &[], 0), Some(Full::Busy(0, 0)));
    assert_eq!((is_it("fix/y", &[], 1), is_it("fix/y", &[], 2)), (after("fix/x"), None));
    assert_eq!((is_it("fix/new", &[], 3), is_it("fix/new", &[], 4)), (after("fix/x"), None));
    // One that is busy has its place already.
    assert_eq!((is_it("fix/y", &[1], 1), is_it("fix/y", &[1], 2)), (Some(Full::Busy(1, 1)), None));
    assert_eq!(is_it("fix/z", &[0, 1, 2], 4), after("fix/y"));
}

/// What isn't said again stays, with what a newer version has written there.
#[test]
fn what_is_kept_stays() {
    let old = json!({"branch": "fix/x", "brief": "do it", "base": "main", "model": "opus", "at": 5, "by": "1 then", "new": [1]});
    let mut all = vec![Entry::read(&old).unwrap()];
    let topic = Topic { brief: "do that".to_owned(), effort: "high".to_owned(), ..Topic::default() };
    keep(&mut all, "fix/x", &topic, None, BEGIN);
    keep(&mut all, "fix/y", &Topic::default(), Some("2 now".to_owned()), BEGIN + 0.7);
    use crate::shared::kept::One;
    let x = json!({"branch": "fix/x", "brief": "do that", "base": "main", "model": "opus", "effort": "high", "at": 5, "by": null, "new": [1]});
    assert_eq!(
        all.iter().map(One::written).collect::<Vec<_>>(),
        [x, json!({"branch": "fix/y", "at": BEGIN as i64, "by": "2 now"})]
    );
}
