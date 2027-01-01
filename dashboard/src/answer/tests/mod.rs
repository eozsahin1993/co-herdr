//! answer.sh in a made-up world. With the real hook it's in dashboard/tests/real/tell_agent.rs.

use super::answers;
use super::logic::No;
use super::view::why_not;
use crate::tell_agent::logic::Told;
use crate::world::World;
use serde_json::json;

const QUESTION: &str = "Which one?\n❯ 1. Blue\n  2. Red\n\nEnter to select · ↑/↓ to navigate · Esc to\ncancel\n";
const APPROVAL: &str =
    "⏺ It said Enter to select.\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel · Tab to amend\n";

fn lead(status: &str) -> World {
    let w = World::new();
    w.topic("w1", "feat/x", status);
    w.agent("w1:p1", json!({"agent": "claude"}));
    w
}

/// With a question open, as the AskUserQuestion tool shows it.
fn asks() -> World {
    let w = lead("blocked");
    w.says("screen-w1:p1", QUESTION);
    w
}

/// How often it was closed, and how often something was sent.
fn done(w: &World) -> (usize, usize) {
    (w.called("herdr agent send-keys feat-x esc"), w.called("herdr agent prompt feat-x"))
}

#[test]
fn it_closes_the_question_and_sends_the_answer() {
    let w = asks();
    assert_eq!(answers("feat-x", "blue, but darker"), Ok(Told::Typed));
    assert_eq!(done(&w), (1, 1));
    let said = "herdr agent prompt feat-x From the coordinator: the user answered your question through me. I closed it only to get this \
                to you; they didn't decline it. Their answer: blue, but darker";
    assert_eq!(w.called(said), 1);
}

/// Another kind of agent has its own way to ask, and its own key.
#[test]
fn a_question_is_closed_with_the_key_of_its_kind() {
    let w = lead("blocked");
    w.agent("w1:p1", json!({"agent": "other"}));
    w.says("screen-w1:p1", "PICK ONE: blue, red\n");
    assert_eq!(answers("feat-x", "blue"), Ok(Told::Typed));
    assert_eq!((w.called("herdr agent send-keys feat-x ctrl+x"), done(&w)), (1, (0, 1)));
}

/// With vim keys on, the first one only leaves the text field.
#[test]
fn it_presses_again_if_the_first_did_nothing() {
    let w = asks();
    w.says("esc-fails", "1");
    assert_eq!(answers("feat-x", "blue"), Ok(Told::Typed));
    assert_eq!(done(&w), (2, 1));
    let w = asks();
    w.says("esc-fails", "9");
    assert_eq!(answers("feat-x", "blue"), Err(No::StaysOpen));
    assert_eq!(done(&w), (2, 0));
}

#[test]
fn it_stops_if_something_else_comes_up_after_the_first() {
    for next in [APPROVAL, &QUESTION.replace("Blue", "Small")] {
        let w = asks();
        w.says("esc-fails", "1");
        w.says("next-screen", next);
        assert_eq!(answers("feat-x", "blue"), Err(No::Another));
        assert_eq!(done(&w), (1, 0));
    }
}

/// The question can still be on its screen when it has gone on.
#[test]
fn nor_does_it_press_again_if_it_has_gone_on() {
    let w = asks();
    w.says("esc-fails", "9");
    w.meanwhile(|files| files.in_memory("agents")[0]["agent_status"] = json!("working"));
    assert_eq!(answers("feat-x", "blue"), Err(No::Another));
    assert_eq!(done(&w), (1, 0));
}

#[test]
fn it_never_closes_an_approval() {
    let w = asks();
    w.says("screen-w1:p1", APPROVAL);
    assert_eq!(answers("feat-x", "yes"), Err(No::Approval));
    assert_eq!(done(&w), (0, 0));
}

#[test]
fn an_idle_one_just_gets_the_answer() {
    for status in ["idle", "done"] {
        let w = lead(status);
        assert_eq!(answers("feat-x", "blue"), Ok(Told::Typed));
        assert_eq!(done(&w), (0, 1));
        assert_eq!(
            w.called("herdr agent prompt feat-x From the coordinator: the user answered your question through me. Their"),
            1
        );
    }
}

#[test]
fn one_that_went_on_is_left_alone() {
    let w = lead("working");
    assert_eq!(answers("feat-x", "blue"), Err(No::WentOn("working".to_owned())));
    assert_eq!(answers("feat-y", "blue"), Err(No::Gone));
    assert_eq!(done(&w), (0, 0));
}

/// Its question is closed then, so the coordinator has to know.
#[test]
fn an_answer_that_doesnt_arrive_is_said() {
    let w = asks();
    w.with("prompt-fails");
    let no = answers("feat-x", "blue").unwrap_err();
    let failed = "answer: herdr agent prompt: agent_blocked. feat-x didn't get it";
    let said = format!("{failed}. Its question is closed now, but it doesn't have the answer: run answer.sh again");
    assert_eq!(why_not("feat-x", &no), said);
    assert_eq!(done(&w).0, 1);
    // Then it's idle, so that only tells it.
    let no = answers("feat-x", "blue").unwrap_err();
    assert_eq!(why_not("feat-x", &no), format!("{failed}. It doesn't have the answer: run answer.sh again"));
    w.without("prompt-fails");
    assert_eq!(answers("feat-x", "blue"), Ok(Told::Typed));
    assert_eq!(done(&w).0, 1);
}
