//! Who goes on by itself after a restart, and what herdr is told so that it can start one again.

use super::{cron, job, lead, worker, Its, ITSELF, ORDER};
use crate::hook::logic::Then;
use crate::shared::turn::{By, How};
use serde_json::{json, Value};

/// It has been started again, and goes on.
#[track_caller]
fn wakes(its: &Its) {
    assert_eq!(its.again(), Then::Wake);
    its.ended(How::Cut);
    assert!(its.record().cut.is_some());
}

/// It has been started again, and waits for a prompt.
#[track_caller]
fn stays(its: &Its) {
    assert_eq!(its.again(), Then::Nothing);
    assert_eq!(its.record().cut, None);
}

#[test]
fn a_lead_that_was_cut_off_goes_on() {
    let its = lead();
    its.prompt(ORDER);
    its.starts("compact");
    assert_eq!(its.turn().ended, None);
    wakes(&its);
    wakes(&its); // herdr was restarted before it could
    its.prompt("<task-notification>go on");
    its.is_by(By::Itself, true);
    assert_eq!(its.record().cut, None);
    its.is_sent_back(json!({"stop_hook_active": true}));
    its.stops(json!({}));
    stays(&its);
    its.ended(How::Done);
}

#[test]
fn one_that_waited_for_a_job_of_its_own_goes_on_too() {
    let its = lead();
    its.prompt(ORDER);
    its.stops(json!({"background_tasks": job()}));
    wakes(&its);
    assert!(its.turn().waits.is_empty());
}

#[test]
fn nobody_else_is_woken() {
    let its = lead();
    stays(&its); // it never had a turn
    its.prompt("what is this?");
    stays(&its); // the user's own chat
    its.prompt(ORDER);
    its.prompt("use blue instead");
    stays(&its);
    its.ended(How::Cut);
    its.prompt(ORDER);
    its.hands_over();
    its.stops(json!({}));
    stays(&its);
    its.ended(How::Done);
    // They closed it, and opened it again.
    its.prompt(ORDER);
    its.is_closed();
    stays(&its);
    stays(&its);
    its.prompt("From the coordinator: go on");
    wakes(&its);
    its.prompt("never mind");
    its.prompt(ORDER);
    its.stops(json!({"background_tasks": job()}));
    its.is_closed();
    stays(&its);
    stays(&its);
    its.prompt(ORDER);
    assert_eq!([its.begun("compact"), its.begun("startup")], [Then::Nothing, Then::Nothing]);
}

/// Nor does the wait say that it goes on.
#[test]
fn one_on_hold_waits() {
    let its = lead();
    its.prompt(ORDER);
    its.w.mark("feat/x", "coordHold", "true");
    stays(&its);
    its.ended(How::Cut);
}

/// It comes back with its hook all the same, so what the user writes to it is seen.
#[test]
fn without_resume_it_waits_for_a_prompt() {
    let its = lead();
    its.prompt(ORDER);
    for (value, goes_on) in [("off", false), ("maybe", false), ("on", true)] {
        its.w.settings(&format!("- Resume: {value}"));
        if goes_on {
            wakes(&its);
        } else {
            stays(&its);
        }
    }
}

/// Only a turn that is over makes a handover count, and any later one ends it.
#[test]
fn one_that_had_handed_over_goes_on_if_it_had_more_to_do() {
    let its = lead();
    its.prompt(ORDER);
    its.hands_over();
    wakes(&its);
    its.prompt(ITSELF);
    its.is_sent_back(json!({}));
    its.hands_over();
    its.stops(json!({}));
    stays(&its);
    // Nothing waits any more for the job that it left running.
    its.prompt(ORDER);
    its.hands_over();
    its.stops(json!({"background_tasks": job()}));
    stays(&its);
    its.ended(How::Done);
    its.prompt(ITSELF);
    wakes(&its);
    its.prompt(ITSELF);
    its.is_sent_back(json!({}));
}

#[test]
fn one_that_was_told_as_dead_goes_on_too() {
    let its = lead();
    its.prompt(ORDER);
    its.change(|record| {
        let turn = record.turn.as_mut().unwrap();
        (turn.ended, turn.how) = (Some(1.0), Some(How::Died));
    });
    wakes(&its);
}

/// Claude Code goes on with that after a new start, but a background job is gone.
#[test]
fn what_it_has_scheduled_goes_on_after_a_new_start() {
    let its = lead();
    let waits = || its.turn().waits.into_iter().map(|wait| wait.what.unwrap()).collect::<Vec<_>>();
    let build = |tasks: Value| json!({"session_crons": cron("look at the build", true), "background_tasks": tasks});
    its.prompt(ORDER);
    its.is_sent_back(build(json!([])));
    its.stops(build(json!([])));
    stays(&its);
    its.ended(How::Done);
    assert_eq!(waits(), ["look at the build"]);
    its.prompt("look at the build");
    its.is_by(By::Itself, true);
    assert_eq!(its.record().user_wrote, None);
    its.stops(build(job()));
    its.starts("resume");
    its.ended(How::Cut);
    assert_eq!(waits(), ["look at the build"]);
    // Once only, as a wake-up of /loop: that can be lost. If it comes after all, it isn't the user's.
    its.prompt("x");
    its.stops(json!({"session_crons": cron("/loop look again", false)}));
    its.starts("resume");
    its.ended(How::Cut);
    its.prompt("/loop look again");
    assert_eq!(its.turn().by, Some(By::Itself));
    // Closing it stops that too. A terminal that goes away doesn't count as closing it.
    its.prompt("x");
    its.stops(build(json!([])));
    its.is_told("SessionEnd", json!({"reason": "other"}));
    assert_eq!(its.turn().left, None);
    its.is_closed();
    its.starts("resume");
    its.ended(How::Cut);
    assert!(waits().is_empty());
}

#[test]
fn a_worker_goes_on_and_a_finished_one_does_not() {
    let its = worker();
    its.prompt("From your lead: write the tests");
    wakes(&its);
    its.prompt(ITSELF);
    its.stops(json!({}));
    stays(&its);
    its.prompt("hi, what is this about?"); // the user, in its tab
    stays(&its);
}

/// What herdr was last told, and how often it was.
fn told(its: &Its) -> (usize, Value) {
    let told = its.w.list("told");
    (told.len(), told.last().map_or(Value::Null, |last| last["params"].clone()))
}

#[test]
fn herdr_is_told_how_to_start_it_again() {
    let mut its = lead();
    its.w.state().sets.insert("HERDR_PANE_ID", "w1:p1".to_owned());
    assert_eq!((its.begun("startup"), told(&its).0), (Then::Nothing, 0)); // it wasn't started with a way to
    its.start = ["claude", "--resume", "<conversation>", "--model", "opus"].map(str::to_owned).to_vec();
    its.begun("startup");
    assert_eq!(told(&its).0, 0); // its settings aren't there
    its.w.write("code/app/.git/worktrees/feat-x/turns/feat-x.settings.json", "{}");
    its.begun("startup");
    let command = json!(["claude", "--resume", "abc-1", "--model", "opus"]);
    let its_words = |command: &Value| json!({"pane_id": "w1:p1", "source": "turns", "agent": "claude", "agent_session_id": "abc-1", "resume_argv": command});
    assert_eq!(told(&its), (1, its_words(&command)));
    its.is_told("StopFailure", json!({"session_id": "abc-1"}));
    its.prompt(ORDER);
    assert_eq!(told(&its).0, 1);
    its.is_sent_back(json!({"session_id": "abc-1"}));
    its.stops(json!({"session_id": "abc-1"}));
    assert_eq!(told(&its).0, 2);
    its.stops(json!({})); // without the id there is nothing to tell
    assert_eq!(told(&its).0, 2);
    // Where its socket doesn't answer, its command is told the same.
    its.w.says("socket-says", "x");
    its.stops(json!({"session_id": "abc-1"}));
    let words =
        "herdr pane report-agent-session w1:p1 --source turns --agent claude --agent-session-id abc-1 -- claude --resume abc-1";
    assert_eq!(its.w.calls().last().unwrap(), &format!("{words} --model opus"));
    its.w.without("socket-says");
    // A coordinator has no file, and is told of by its name: only if the command `heel` is this one, and dashboard/tests/real/restart.rs has one.
    let mut hook = its.hook(&json!({"hook_event_name": "Stop", "session_id": "abc-1"}));
    (hook.file, hook.start) = (None, ["heel-no-such-command", "resume", "app-coord"].map(str::to_owned).to_vec());
    assert_eq!(hook.then(false), Then::Nothing);
    assert_eq!(told(&its).0, 2);
    let resume = Then::Resume { name: "app-coord".to_owned(), pid: std::process::id().to_string() };
    assert_eq!(hook.then(true), resume);
    hook.start.clear();
    assert_eq!(hook.then(true), Then::Nothing);
}
