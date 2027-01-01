//! listen.sh in a made-up world. With the real git, real processes and the lock it's in dashboard/tests/real/listen.rs.

use super::data::Place;
use super::{kept, listens, look, view, Before};
use crate::ask::{Failed, Why};
use crate::world::{and, World, BEGIN, MAIN};
use serde_json::{json, Value};

const IDLE: &str = "⏵⏵ auto mode on (shift+tab to cycle)";
const JOB: &str = "⏵⏵ auto mode on · 1 shell · ↓ to manage";

/// The lead of feat/x, and its coordinator in the main checkout.
fn lead(status: &str) -> World {
    let w = World::new();
    std::fs::create_dir_all(w.common()).unwrap();
    w.topic("w1", "feat/x", status);
    w.agent("w1:p1", json!({"cwd": w.tree("feat/x"), "agent": "claude"}));
    w
}

/// It has that status from now on.
fn is_now(w: &World, status: &str) {
    w.passes(1);
    let now = w.state().now;
    w.agent("w1:p1", json!({"agent_status": status, "state_change_seq": now}));
}

/// Its hook has written down that, and with it a process that lives.
fn notes(w: &World, turn: Value, more: Value) {
    let all = json!({"version": 1, "agent": "feat-x", "role": "lead", "pid": std::process::id(), "turn": turn});
    w.notes("feat/x", "feat-x", &and(all, more).to_string());
}

fn runs(n: i64) -> Value {
    json!({"n": n, "by": "coordinator", "began": BEGIN + n as f64})
}
fn over(n: i64) -> Value {
    and(runs(n), json!({"ended": BEGIN + n as f64 + 0.5, "how": "done", "said": "It is green."}))
}
fn unread() -> Value {
    json!({"orders": [{"n": 3, "at": BEGIN, "text": "From the coordinator: do it"}]})
}

/// What a new one prints that listens for so long, and nothing if there is no news until then.
fn hears(w: &World, seconds: u64) -> Vec<String> {
    let place = Place::find().unwrap();
    let (mut before, mut lines) = (Before::default(), vec![]);
    for _ in 0..=seconds / 5 {
        if look(&place, &mut before, &mut |line| lines.push(line.to_owned())).unwrap() {
            return lines;
        }
        w.passes(5);
    }
    assert_eq!(lines, [""; 0]);
    lines
}

#[track_caller]
fn first(w: &World, seconds: u64, line: &str) -> Vec<String> {
    let lines = hears(w, seconds);
    assert!(lines.first().is_some_and(|first| first.starts_with(line)), "{lines:?}");
    lines
}

#[track_caller]
fn nothing(w: &World) {
    assert_eq!(hears(w, 60), [""; 0]);
}

/// The same with all that is said before it begins.
fn all(w: &World) -> Vec<String> {
    let mut lines = vec![];
    listens(&[], &mut |line| lines.push(line.to_owned())).unwrap();
    assert!(w.state().now - BEGIN < 60.0);
    lines
}

#[test]
fn a_handover_is_told_at_once_and_once() {
    let w = lead("working");
    notes(&w, runs(1), json!({}));
    nothing(&w);
    is_now(&w, "idle");
    notes(&w, over(1), json!({"handover": {"state": "ready", "at": BEGIN, "turn": 1, "commit": "", "user": "Look."}}));
    let lines = first(&w, 0, "feat-x ready");
    assert!(lines.contains(&"> for the user: Look.".to_owned()), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("in force now: ")), "{lines:?}");
    nothing(&w);
    // Nobody listened in its next turn.
    notes(&w, over(2), json!({}));
    first(&w, 0, "feat-x settled");
    nothing(&w);
}

/// By that mark alone: the listener's own is there as well.
#[test]
fn what_wait_agent_told_is_told() {
    let w = lead("idle");
    notes(&w, over(1), json!({"told": BEGIN + 1.5}));
    nothing(&w);
    notes(&w, over(2), json!({"told": BEGIN + 1.5}));
    first(&w, 0, "feat-x settled");
    // As with the lock of its file held for too long.
    notes(&w, over(2), json!({"told": BEGIN + 1.5}));
    nothing(&w);
}

#[test]
fn each_question_is_told_once() {
    let w = lead("blocked");
    notes(&w, runs(1), json!({}));
    let lines = first(&w, 0, "feat-x blocked");
    assert_eq!(lines.len(), 1, "{lines:?}");
    nothing(&w);
    is_now(&w, "working");
    nothing(&w);
    is_now(&w, "blocked");
    first(&w, 0, "feat-x blocked");
}

#[test]
fn the_first_word_of_the_user_is_told_until_the_coordinator_writes_again() {
    let w = lead("working");
    notes(&w, runs(1), json!({"ordered": BEGIN - 9.0, "user_wrote": BEGIN - 5.0}));
    let lines = first(&w, 0, "feat-x: the user wrote to it at ");
    assert_eq!(lines.len(), 1, "{lines:?}");
    notes(&w, runs(2), json!({"ordered": BEGIN - 9.0, "user_wrote": BEGIN - 4.0}));
    nothing(&w);
    notes(&w, runs(2), json!({"ordered": BEGIN - 3.0, "user_wrote": BEGIN - 4.0}));
    nothing(&w);
    notes(&w, runs(2), json!({"ordered": BEGIN - 3.0, "user_wrote": BEGIN - 2.0}));
    first(&w, 0, "feat-x: the user wrote to it at ");
    // It comes along with the end of its turn, and not once more after that.
    is_now(&w, "idle");
    notes(&w, over(3), json!({"ordered": BEGIN - 1.0, "user_wrote": BEGIN}));
    let lines = first(&w, 0, "feat-x settled");
    assert!(lines.iter().any(|line| line.starts_with("the user wrote to it at ")), "{lines:?}");
    nothing(&w);
}

/// One that works or is blocked still gets to it.
#[test]
fn an_order_that_isnt_read_is_told() {
    let w = lead("working");
    notes(&w, runs(1), unread());
    nothing(&w);
    is_now(&w, "blocked");
    first(&w, 0, "feat-x blocked");
    nothing(&w);
    is_now(&w, "idle");
    notes(&w, over(1), and(unread(), json!({"told": BEGIN + 1.5})));
    assert_eq!(hears(&w, 25), [""; 0]);
    let lines = first(&w, 30, "feat-x: it hasn't read what it was told at ");
    assert_eq!(lines.len(), 1, "{lines:?}");
    nothing(&w);
}

/// It's about to begin its next turn with that. If it doesn't, both is told, in one go.
#[test]
fn an_end_waits_for_what_was_just_typed() {
    let w = lead("idle");
    notes(&w, over(1), unread());
    assert_eq!(hears(&w, 25), [""; 0]);
    let lines = first(&w, 30, "feat-x settled");
    assert!(lines.iter().any(|line| line.starts_with("it hasn't read what it was told at ")), "{lines:?}");
    nothing(&w);
}

#[test]
fn a_job_of_its_own_goes_on() {
    let w = lead("idle");
    notes(&w, and(over(1), json!({"waits": [{"type": "shell", "what": "npm test"}]})), json!({}));
    nothing(&w);
    // What it handed over before counts no more, as it has committed since.
    notes(
        &w,
        and(over(1), json!({"waits": [{"type": "shell", "what": "npm test"}]})),
        json!({"handover": {"state": "ready", "at": BEGIN, "turn": 1, "commit": MAIN}}),
    );
    w.commit("feat/x");
    nothing(&w);
    // Also then an order can get lost.
    notes(&w, and(over(1), json!({"waits": [{"type": "shell", "what": "npm test"}]})), unread());
    first(&w, 30, "feat-x: it hasn't read what it was told at ");
}

#[test]
fn what_only_looks_so_has_to_last() {
    // Its hook is late.
    let w = lead("idle");
    notes(&w, runs(1), json!({}));
    assert_eq!(hears(&w, 25), [""; 0]);
    first(&w, 30, "feat-x settled. Its hook didn't say how its turn ended");
    nothing(&w);
    notes(&w, over(1), json!({}));
    first(&w, 0, "feat-x settled");
    // It goes on by itself after a restart.
    notes(&w, and(over(2), json!({"how": "cut"})), json!({"cut": BEGIN + 2.5}));
    assert_eq!(hears(&w, 25), [""; 0]);
    first(&w, 30, "feat-x cut off");
    // It has just started.
    let w = lead("idle");
    notes(&w, Value::Null, json!({}));
    assert_eq!(hears(&w, 25), [""; 0]);
    first(&w, 30, "feat-x idle: it has never begun a turn");
    nothing(&w);
}

/// It's counted from the look in which that began, and not across another state.
#[test]
fn a_while_begins_anew_after_a_change() {
    let w = lead("idle");
    notes(&w, runs(1), json!({}));
    w.agent("w1:p1", json!({"agent_status": "idle"}));
    let place = Place::find().unwrap();
    let mut before = Before::default();
    let mut told = |w: &World, seconds: u64| {
        w.passes(seconds);
        look(&place, &mut before, &mut |_| {}).unwrap()
    };
    assert!(!told(&w, 0) && !told(&w, 20));
    is_now(&w, "working");
    assert!(!told(&w, 5));
    is_now(&w, "idle");
    assert!(!told(&w, 5) && !told(&w, 25));
    assert!(told(&w, 5));
}

/// As when a computer that was off for long gets the time again: nothing may wait until the old one comes.
#[test]
fn a_clock_that_was_set_back_holds_nothing_up() {
    let w = lead("idle");
    notes(&w, runs(1), json!({}));
    let place = Place::find().unwrap();
    let mut before = Before::default();
    let mut lines = vec![];
    let mut hears = |w: &World, seconds: u64| {
        w.passes(seconds);
        look(&place, &mut before, &mut |line| lines.push(line.to_owned())).unwrap()
    };
    assert!(!hears(&w, 20));
    w.state().now -= 7200.0;
    assert!(!hears(&w, 0) && !hears(&w, 25));
    assert!(hears(&w, 5));
    ci(&w, "success");
    asks("main");
    assert!(!hears(&w, 5));
    w.state().now -= 7200.0;
    assert!(!hears(&w, 0) && !hears(&w, 25));
    assert!(hears(&w, 5));
    assert!(lines[0].starts_with("feat-x settled") && lines.last().unwrap().ends_with("success 7"), "{lines:?}");
}

/// herdr says that of one that works too, for as long as it can't tell.
#[test]
fn while_herdr_doesnt_know_its_hook_does() {
    let w = lead("unknown");
    notes(&w, runs(1), unread());
    nothing(&w);
    notes(&w, over(1), json!({}));
    first(&w, 0, "feat-x settled");
    nothing(&w);
    notes(&w, runs(2), json!({"pid": 0}));
    first(&w, 30, "feat-x died: ");
    // Without a hook there is nobody else to ask.
    let w = lead("unknown");
    first(&w, 30, "feat-x settled. Nobody knows how its turn ended");
}

/// It looks every five seconds, for as long as there are leads.
#[test]
fn git_is_only_started_if_something_is_new() {
    let w = lead("idle");
    notes(&w, over(1), json!({}));
    std::fs::write(w.tree("feat/x") + "/.git", format!("gitdir: {}/worktrees/feat-x\n", w.common())).unwrap();
    first(&w, 0, "feat-x settled");
    let place = Place::find().unwrap();
    let mut before = Before::default();
    let mut looks = |times: usize| {
        let begun = w.called("git ");
        (0..times).for_each(|_| assert!(!look(&place, &mut before, &mut |line| panic!("{line}")).unwrap()));
        w.called("git ") - begun
    };
    assert_eq!(looks(20), 0);
    is_now(&w, "working");
    assert_eq!(looks(20), 0);
}

#[test]
fn without_a_hook_its_screen_counts() {
    let w = lead("idle");
    w.says("screen-w1:p1", JOB);
    nothing(&w);
    w.says("screen-w1:p1", IDLE);
    first(&w, 30, "feat-x settled. Nobody knows how its turn ended");
    nothing(&w);
    is_now(&w, "working");
    nothing(&w);
    is_now(&w, "idle");
    first(&w, 30, "feat-x settled. Nobody knows how its turn ended");
    // Nor does anybody if its file can't be read.
    w.notes("feat/x", "feat-x", "{");
    nothing(&w);
    is_now(&w, "done");
    w.passes(1);
    is_now(&w, "idle");
    let lines = first(&w, 30, "feat-x settled. Nobody knows how its turn ended");
    assert!(lines[1].starts_with("nobody knows whether the user wrote to it"), "{lines:?}");
}

#[test]
fn a_dead_one_is_told_once() {
    let w = lead("idle");
    notes(&w, runs(1), json!({"pid": 0}));
    first(&w, 30, "feat-x died: its process ended in the middle of its work");
    nothing(&w);
    // Someone has started it again there, without the hook.
    is_now(&w, "working");
    nothing(&w);
    is_now(&w, "idle");
    first(&w, 30, "feat-x settled. Nobody knows how its turn ended");
}

#[test]
fn one_that_herdr_has_no_more() {
    for (turn, more, line) in [
        (runs(1), json!({"pid": 0}), "feat-x died: "),
        (over(1), json!({"pid": 0}), "feat-x gone. Written down last, at "),
        (over(1), json!({}), "feat-x gone: herdr has no agent of that name now, but its process goes on"),
    ] {
        let w = lead("working");
        notes(&w, turn, more);
        nothing(&w);
        let agents = std::mem::take(&mut *w.list("agents"));
        assert_eq!(hears(&w, 25), [""; 0]);
        first(&w, 30, line);
        nothing(&w);
        // It's there again, with its next turn.
        *w.list("agents") = agents;
        is_now(&w, "idle");
        notes(&w, over(2), json!({}));
        first(&w, 0, "feat-x settled");
        w.list("agents").clear();
        first(&w, 30, "feat-x gone");
        nothing(&w);
    }
}

/// Its workers are its own to watch, also while herdr doesn't have it for a moment, as after a restart.
#[test]
fn the_workers_of_a_lead_are_not_told() {
    let w = lead("working");
    notes(&w, runs(1), json!({}));
    let worker = json!({"workspace_id": "w1", "pane_id": "w1:p2", "name": "feat-x-tests", "agent_status": "blocked", "cwd": w.tree("feat/x")});
    w.list("agents").push(worker);
    nothing(&w);
    let all = w.list("agents").clone();
    w.list("agents").retain(|agent| agent["name"] != "feat-x");
    assert_eq!(hears(&w, 20), [""; 0]);
    first(&w, 30, "feat-x gone");
    nothing(&w);
    // One that was seen before its lead was isn't told any more once that is there.
    let place = Place::find().unwrap();
    place.change(|heard| heard.leads.clear()).unwrap();
    first(&w, 0, "feat-x-tests blocked");
    *w.list("agents") = all;
    w.list("agents").iter_mut().for_each(|agent| agent["state_change_seq"] = json!(99));
    nothing(&w);
    assert_eq!(place.heard().leads.len(), 1);
}

/// A coordinator in a worktree of its own.
#[test]
fn whoever_listens_isnt_told_of_itself() {
    let w = lead("blocked");
    "feat/x".clone_into(&mut w.state().on);
    nothing(&w);
}

/// Its topic was cleaned up: whoever does that has said it.
#[test]
fn one_without_its_worktree_is_forgotten() {
    let w = lead("working");
    notes(&w, runs(1), json!({}));
    nothing(&w);
    w.list("agents").clear();
    std::fs::remove_dir_all(w.tree("feat/x")).unwrap();
    nothing(&w);
    assert_eq!(Place::find().unwrap().heard().leads, []);
}

#[test]
fn all_that_is_new_at_a_look_is_told_in_one_go() {
    let w = lead("blocked");
    w.topic("w2", "fix/y", "blocked");
    let lines = hears(&w, 0);
    assert_eq!(lines, ["feat-x blocked", "", "fix-y blocked"]);
    nothing(&w);
}

// --- CI ---

fn ci(w: &World, how: &str) {
    let how = if how == "in_progress" { ("in_progress", "") } else { ("completed", how) };
    *w.list("runs") =
        vec![json!({"workflowName": "checks", "status": how.0, "conclusion": how.1, "databaseId": 7, "event": "push"})];
}

fn asks(branch: &str) {
    let place = Place::find().unwrap();
    place.change(|heard| heard.is_asked(branch, crate::time::now())).unwrap();
}

#[test]
fn ci_is_told_once_for_each_time_that_it_was_asked_for() {
    let w = World::new();
    ci(&w, "in_progress");
    asks("main");
    assert_eq!(hears(&w, 200), [""; 0]);
    // The one that waited for it is gone, and this one doesn't know of it.
    ci(&w, "failure");
    assert_eq!(hears(&w, 20), [""; 0], "a push takes a moment to start its runs");
    assert_eq!(hears(&w, 30), [format!("main {MAIN} failure 7 checks")]);
    nothing(&w);
    asks("main");
    first(&w, 30, "main ");
    *w.list("runs") = vec![];
    asks("main");
    assert_eq!(hears(&w, 380), [""; 0]);
    assert_eq!(hears(&w, 400), ["no CI run for main"]);
    nothing(&w);
    // Twice before it was told is once.
    ci(&w, "success");
    asks("main");
    asks("main");
    assert_eq!(hears(&w, 30), [format!("main {MAIN} success 7")]);
    nothing(&w);
}

/// As without a network for a moment.
#[test]
fn ci_isnt_forgotten_if_github_gives_no_answer() {
    let w = World::new();
    ci(&w, "failure");
    asks("main");
    w.with("gh-down");
    let place = Place::find().unwrap();
    let (mut before, mut lines) = (Before::default(), vec![]);
    let mut looks_for = |seconds: u64| {
        (0..seconds / 5).any(|_| {
            w.passes(5);
            look(&place, &mut before, &mut |line| lines.push(line.to_owned())).unwrap()
        })
    };
    assert!(!looks_for(60));
    w.without("gh-down");
    assert!(looks_for(95));
    assert_eq!(lines, [format!("main {MAIN} failure 7 checks")]);
    assert_eq!((w.called("gh run list "), w.called("gh run list -R ")), (1, 0));
    assert!(w.calls().iter().any(|call| call.contains(" -R example/app --branch main ")), "{:?}", w.calls());
    // Not for good.
    asks("main");
    w.with("gh-down");
    let lines = hears(&w, 400);
    assert!(lines[0].starts_with("nobody knows how CI ended on main, after a few looks: gh "), "{lines:?}");
    assert!(lines[0].ends_with(". Once that is over, run listen.sh main"), "{lines:?}");
}

/// As with the next merge, right as the CI of the one before is told.
#[test]
fn ci_that_is_asked_for_meanwhile_stays() {
    let w = World::new();
    ci(&w, "success");
    asks("main");
    let place = Place::find().unwrap();
    let mut before = Before::default();
    let mut says = |line: &str| {
        assert_eq!(line, format!("main {MAIN} success 7"));
        asks("main");
    };
    assert!(!look(&place, &mut before, &mut says).unwrap());
    w.passes(30);
    assert!(look(&place, &mut before, &mut says).unwrap());
    assert_eq!(place.heard().branches.len(), 1);
    first(&w, 30, "main ");
}

// --- Its session ---

/// It's in none here, so what is written down for another process was told to another session.
#[test]
fn what_a_session_was_told_before_it_ended_is_told_again() {
    let w = lead("blocked");
    assert_eq!(all(&w), ["feat-x blocked"]);
    // The same one goes on: so it has read that.
    is_now(&w, "blocked");
    assert_eq!(all(&w), ["feat-x blocked"]);
    let place = Place::find().unwrap();
    place.change(|heard| heard.last.as_mut().unwrap().to = Some("7 then".to_owned())).unwrap();
    let lines = all(&w);
    assert!(lines[0].starts_with("Told at ") && lines[0].contains("to a session that has ended since"), "{lines:?}");
    assert_eq!(lines[1..], ["feat-x blocked"]);
    is_now(&w, "blocked");
    assert_eq!(all(&w), ["feat-x blocked"]);
    // It has listened again since, so it had read that.
    place.change(|heard| heard.last = None).unwrap();
    is_now(&w, "working");
    is_now(&w, "blocked");
    assert_eq!(all(&w), ["feat-x blocked"]);
    // One that still lives reads it itself.
    let here = std::process::id();
    let began = crate::ask::turns::started(here.into()).unwrap();
    place.change(|heard| heard.last.as_mut().unwrap().to = Some(format!("{here} {began}"))).unwrap();
    is_now(&w, "blocked");
    assert_eq!(all(&w), ["feat-x blocked"]);
}

/// With what it told first, the next one of the same session clears that away, before there is any other news.
#[test]
fn what_a_session_has_read_isnt_told_to_the_next_one() {
    let w = lead("blocked");
    all(&w);
    w.with("herdr-down");
    assert!(listens(&[], &mut |_| {}).is_err());
    assert_eq!(Place::find().unwrap().heard().last, None);
}

/// It would wake nobody.
#[test]
fn without_its_session_it_tells_nothing() {
    let w = lead("blocked");
    let mut its = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    w.state().sets.insert("CLAUDE_PID", its.id().to_string());
    let place = Place::find().unwrap();
    assert!(place.is_heard());
    its.kill().unwrap();
    its.wait().unwrap();
    let told = look(&place, &mut Before::default(), &mut |line| panic!("{line}")).unwrap();
    assert!(!told && !place.is_heard());
    assert_eq!(place.heard().told("feat-x"), [""; 0]);
}

/// One whose session is gone ends by itself, but its look can take a while.
#[test]
fn it_waits_longer_for_one_that_is_about_to_end() {
    let w = lead("working");
    let place = Place::find().unwrap();
    let mut lock = place.alone().unwrap().unwrap();
    let here = std::process::id();
    let lives = format!("{here} {}", crate::ask::turns::started(here.into()).unwrap());
    for (its, least, most) in [(lives.as_str(), 15.0, 30.0), ("7 then", 300.0, 500.0)] {
        use std::io::Write;
        lock.set_len(0).unwrap();
        lock.write_all(its.as_bytes()).unwrap();
        let before = w.state().now;
        assert_eq!(place.alone().unwrap().unwrap_err(), (its.to_owned(), false));
        let took = w.state().now - before;
        assert!((least..most).contains(&took), "{its}: {took}");
    }
}

/// It would be said at each look.
#[test]
fn what_cant_be_written_down_is_said_once() {
    let w = lead("blocked");
    let place = Place::find().unwrap();
    place.change(|heard| heard.knows(&[("feat-x", &w.tree("feat/x"), true)])).unwrap();
    let mut lines = vec![];
    let file = std::path::PathBuf::from(w.common()).join("heel-listen.json");
    let failed = listens(&[], &mut |line| {
        lines.push(line.to_owned());
        // From now on it can't take the place of that.
        let _ = std::fs::remove_file(&file);
        std::fs::create_dir_all(file.join("in the way")).unwrap();
    });
    let failed = failed.unwrap_err().to_string();
    assert!(failed.contains("heel-listen.json: ") && failed.contains(": don't start it again until that is fixed"), "{failed}");
    assert_eq!(lines, ["feat-x blocked"]);
    assert!(w.state().now - BEGIN < 10.0, "it went on");
    // The next one ends before it says anything.
    let failed = listens(&[], &mut |line| panic!("{line}")).unwrap_err().to_string();
    assert!(failed.contains("don't start it again until that is fixed"), "{failed}");
}

/// A lock that another process has for long is free again at some time, so the next one may well do it.
#[test]
fn it_may_be_started_again_after_what_passes() {
    let said = |why| kept::<()>(Err(Failed::new("this", why))).unwrap_err().to_string();
    assert_eq!(said(Why::Held("rm a.lock".to_owned())), "this: rm a.lock");
    assert_eq!(said(Why::Ended(Some(128), "it is locked".to_owned())), "this: it is locked");
    assert_eq!(said(Why::Broken("disk full".to_owned())), format!("this: disk full: {}", view::NOT_KEPT));
}

#[test]
fn a_file_that_cant_be_read_tells_all_once_more() {
    let w = lead("blocked");
    first(&w, 0, "feat-x blocked");
    let file = std::path::PathBuf::from(w.common()).join("heel-listen.json");
    let text = std::fs::read_to_string(&file).unwrap();
    for text in ["{", &text.replace("\"version\":1", "\"version\":2")] {
        std::fs::write(&file, text).unwrap();
        first(&w, 0, "feat-x blocked");
        nothing(&w);
    }
}

#[test]
fn without_herdr_it_ends_after_a_while() {
    let w = lead("blocked");
    w.with("herdr-down");
    let mut lines = vec![];
    assert!(listens(&[], &mut |line| lines.push(line.to_owned())).is_err());
    assert_eq!(lines, [""; 0]);
    assert!((50.0..70.0).contains(&(w.state().now - BEGIN)));
}
