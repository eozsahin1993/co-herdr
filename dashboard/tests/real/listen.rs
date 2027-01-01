//! listen.sh with the real git, hook, lock and processes. The rest of it is in dashboard/src/listen/tests/.

use crate::check::{until, Check, Started};
use crate::lead::Lead;
use serde_json::{json, Value};
use std::thread;
use std::time::Duration;

/// The lead of feat/x in a workspace of its own, and its coordinator, which listens in the main checkout.
fn topic<'a>(c: &'a Check, status: &str) -> Lead<'a> {
    let pauses = [("LISTEN_EVERY", "0.1"), ("LISTEN_HOLD", "0.3"), ("WAIT_FIRST", "0"), ("WAIT_EVERY", "0.1")];
    // A branch without a run isn't given up before the check has made one.
    for (name, value) in pauses.into_iter().chain([("WAIT_LOOKS", "10000")]) {
        c.set(name, value);
    }
    let lead = c.lead(status);
    c.workspace("w1", &lead.tree, "feat-x");
    lead
}

/// A process that is a session, as long as it isn't killed.
fn session(c: &Check) -> Started<'_> {
    c.starts("sleep 60")
}

/// It listens for that session. It's back once it does.
fn listens<'a>(c: &'a Check, session: &Started) -> Started<'a> {
    let one = c.starts(format!("CLAUDE_PID={} heel listen", session.id()).as_str());
    until("it listens", || c.text("code/app/.git/heel-listen.lock").starts_with(&format!("{} ", session.id())));
    one
}

/// Whether it has looked at that one, and written down how it stands.
fn knows(c: &Check, name: &str) -> bool {
    let all: Value = serde_json::from_str(&c.text("code/app/.git/heel-listen.json")).unwrap_or_default();
    ["leads", "branches"].iter().filter_map(|of| all[of].as_array()).flatten().any(|one| one["name"] == name)
}

#[test]
fn what_comes_first_ends_it_and_the_next_one_has_the_rest() {
    let c = Check::new();
    let lead = topic(&c, "working");
    lead.is_asked();
    let first = c.starts("heel listen");
    until("it knows feat-x", || knows(&c, "feat-x"));
    lead.now_is("blocked");
    assert_eq!((first.ends(), c.out().as_str()), (0, "feat-x blocked"));
    // Nobody listens now. It's sent back for a handover once, and gives none.
    lead.now_is("idle");
    lead.stops("It is green.");
    lead.stops("It is green.");
    let said = c.asks("heel listen");
    assert_eq!(said.lines().next(), Some("feat-x settled, without a handover, though it was asked for one"));
    c.has("> it said: It is green.");
    c.has("in force now:");
    let mut next = c.starts("heel listen");
    thread::sleep(Duration::from_secs(1));
    assert!(next.is_running(), "it told something twice");
    assert_eq!(next.kill(), "");
}

#[test]
fn one_that_runs_is_not_joined_by_another() {
    let c = Check::new();
    let _lead = topic(&c, "working");
    let session = session(&c);
    let first = listens(&c, &session);
    c.passes(format!("CLAUDE_PID={} heel listen main", session.id()).as_str());
    c.has("one listens for this session already, now also for main");
    // The one that runs has that branch now.
    let run = json!({"workflowName": "checks", "status": "completed", "conclusion": "success", "databaseId": 7, "event": "push"});
    c.write("fake/runs", json!([run]).to_string());
    assert_eq!(first.ends(), 0);
    let said = c.out();
    assert_eq!(said, format!("main {} success 7", &c.commit("main")[..7]));
    assert!(!knows(&c, "main"), "it still waits for main");
}

/// Killed, it leaves nothing behind that keeps the next one from it. And it ends with its session: it would wake nobody, and what it
/// tells would be lost.
#[test]
fn its_lock_goes_with_it_and_it_goes_with_its_session() {
    for kill in [true, false] {
        let c = Check::new();
        let lead = topic(&c, "working");
        let session = session(&c);
        let first = listens(&c, &session);
        if kill {
            first.kill();
        } else {
            session.kill();
            first.ends();
            assert_eq!(c.out(), "");
        }
        lead.now_is("blocked");
        assert_eq!(c.asks("heel listen"), "feat-x blocked");
    }
}

#[test]
fn what_a_session_may_not_have_read_the_next_one_is_told() {
    let c = Check::new();
    let _lead = topic(&c, "blocked");
    let session = session(&c);
    assert_eq!(c.asks(format!("CLAUDE_PID={} heel listen", session.id()).as_str()), "feat-x blocked");
    session.kill();
    c.passes("heel listen");
    c.has("to a session that has ended since");
    assert_eq!(c.out().lines().last(), Some("feat-x blocked"));
}
