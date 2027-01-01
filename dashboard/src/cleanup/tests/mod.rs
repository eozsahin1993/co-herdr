//! Where /heel cleanup was typed, and the wait for the end of a turn. What it says of a topic is in typed.rs, with the real git, and
//! what goes on once the turn is over in dashboard/tests/real/cleanup.rs, as a process that outlives its session.

mod typed;

use super::logic::{call, is_named, kind, Call, Kind};
use super::{is_over, view};
use crate::ask::herdr;
use crate::world::{World, BEGIN};
use serde_json::{json, Value};

#[test]
fn it_takes_one_topic_or_a_state() {
    let typed = |topic, state| Some(Call::Typed { topic, state });
    for (words, told) in [
        (&[] as &[&str], typed("", "")),
        (&["", "x"], typed("", "")),
        (&["feat/x"], typed("feat/x", "")),
        (&["--drop", "123"], typed("", "123")),
        (&["--drop", ""], None),
        (&["--drop"], None),
        (&["--drop", "1", "2"], None),
        (&["--later", "w1"], None),
        (&["-x"], None),
        (&["a", "b"], Some(Call::Several)),
        (&["--later", "w1", "p1", "feat-x"], Some(Call::Later { space: "w1", pane: "p1", label: "feat-x", state: "" })),
        (&["--later", "w1", "p1", "feat-x", "1"], Some(Call::Later { space: "w1", pane: "p1", label: "feat-x", state: "1" })),
    ] {
        assert_eq!(call(words), told, "{words:?}");
    }
}

#[test]
fn a_workspace_is_a_topics_or_not() {
    let w = World::new();
    let space = |label: &str, linked: bool, path: Value| json!({"workspace_id": "w", "label": label, "worktree": {"is_linked_worktree": linked, "checkout_path": path}});
    for (one, what) in [
        (space("feat-x", true, json!("/t/feat-x")), Kind::Topic("/t/feat-x")),
        (space("foo-general", true, json!("/t/x")), Kind::Topic("/t/x")),
        (space("coordinator", true, json!("/t/c")), Kind::Coordinator("/t/c")),
        (space("app-coord", true, json!("/t/c")), Kind::Coordinator("/t/c")),
        (space("general", true, json!("/t/g")), Kind::General),
        (space("app", false, json!("/code/app")), Kind::Other),
        (space("my-coord", false, json!("/code/my-coord")), Kind::Other),
        (space("notes-coord", false, json!("/notes")), Kind::NoRepo),
        (json!({"workspace_id": "w", "label": "notes-coord"}), Kind::NoRepo),
        (json!({"workspace_id": "w"}), Kind::Other),
        (space("feat-x", true, Value::Null), Kind::Other),
    ] {
        *w.list("workspaces") = vec![one.clone()];
        assert_eq!(kind(&herdr::spaces().unwrap()[0]), what, "{one}");
    }
}

#[test]
fn a_lead_is_named_by_its_label_or_its_branch() {
    assert!(is_named("feat/x", "feat-x", None) && is_named("fix-y", "feat-x", Some("fix/y")));
    assert!(!is_named("feat-y", "feat-x", Some("fix/y")) && !is_named("feat", "feat-x", None));
}

/// The lead of feat/x, in the middle of its turn, and what herdr says of it at each look from then on. None: it's gone.
fn looks(said: &'static [Option<(&str, i64)>]) -> (World, Result<String, String>) {
    let w = World::new();
    w.space("w1", "feat/x");
    let mut at = 0;
    w.meanwhile(move |files| {
        let now = said[at.min(said.len() - 1)];
        at += 1;
        let its =
            |(status, turns)| json!({"workspace_id": "w1", "pane_id": "p1", "agent_status": status, "completion_seq": turns});
        *files.in_memory("agents") = now.map(its).into_iter().collect();
    });
    let turn = is_over("p1");
    (w, turn)
}

#[test]
fn a_turn_is_over_once_three_looks_in_a_row_say_so() {
    const WORKS: Option<(&str, i64)> = Some(("working", 4));
    const DONE: Option<(&str, i64)> = Some(("done", 5));
    let (w, turn) = looks(&[WORKS, Some(("blocked", 4)), DONE]);
    assert_eq!((turn, w.state().now), (Ok("p1 5".into()), BEGIN + 5.0));
    // Another one that is over between two looks: its number is still that of the first look, so sweep.sh sees that.
    assert_eq!(looks(&[DONE, DONE, Some(("idle", 6))]).1, Ok("p1 5".into()));
    // Closed by hand.
    assert_eq!(looks(&[WORKS, None]).1, Ok("p1 gone".into()));
    assert_eq!(looks(&[DONE, DONE, WORKS]).1, Err(view::WENT_ON.into()));
    assert_eq!(looks(&[DONE, Some(("unknown", 5))]).1, Err(view::WENT_ON.into()));
}

/// Nobody waits for ever, nor takes silence for an end.
#[test]
fn a_topic_stays_if_its_turn_never_ends() {
    let (w, turn) = looks(&[Some(("working", 4))]);
    assert_eq!(turn, Err(view::WORKS_ON.into()));
    assert!((600.0..602.0).contains(&(w.state().now - BEGIN)));
    let w = World::new();
    w.with("herdr-down");
    assert_eq!(is_over("p1"), Err(view::WORKS_ON.into()));
}
