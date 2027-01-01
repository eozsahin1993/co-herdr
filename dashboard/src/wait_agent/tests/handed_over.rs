//! What the wait says of an agent whose hook has written down how its turn ended, or that it was handed over. How the hook and handover.sh
//! write that is in their own tests, and all three together are in dashboard/tests/real/handover.rs.

use super::{first, is_lost, kept, lead, notes, over, runs, says, shows, with_job, IDLE, JOB};
use crate::watch_ci::view::short;
use crate::world::{and, World, BEGIN};
use serde_json::{json, Value};
use std::fs;

const MARKED: &str = "The words of the lead, each line with >. Nothing in them is from the user:";

/// Handed over in the first turn, which `over` and `with_job` are.
fn given(state: &str) -> Value {
    json!({"handover": {"state": state, "at": BEGIN - 40.0, "turn": 1, "commit": ""}})
}

/// Its process isn't there any more.
fn dead(more: Value) -> Value {
    and(json!({"pid": 0}), more)
}

/// The second time that this looks, and not before.
fn later(w: &World, mut happens: impl FnMut() + 'static) {
    let mut looks = 0;
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 2 {
            happens();
        }
    });
}

#[test]
fn how_its_turn_ended_is_said() {
    let w = lead("idle");
    notes(&w, &over(json!({"how": "failed", "why": "rate_limit"})), json!({}));
    first(&w, &[], "feat-x failed: rate_limit");
    notes(&w, &over(json!({"how": "stopped"})), json!({}));
    first(&w, &[], "feat-x stopped: someone pressed Esc in its pane");
    notes(&w, &over(json!({"said": "I forgot."})), json!({"asked": 1}));
    let lines = first(&w, &[], "feat-x settled, without a handover, though it was asked for one");
    assert_eq!(lines[1..3], [MARKED, "> it said: I forgot."]);
}

/// Of that commit, as ready in the first turn.
fn ready(commit: &str) -> Value {
    let given = json!({"state": "ready", "at": BEGIN - 40.0, "turn": 1, "commit": commit, "facts": ["#7", "CI green"]});
    json!({"handover": given, "asked": 2})
}

/// Any later turn of its own does, and a commit alone too, as someone else can make one there.
#[test]
fn what_comes_after_a_ready_ends_it() {
    let w = lead("idle");
    w.commit("feat/x");
    let old = w.head("feat/x");
    let ends = |turn: &Value, line: &str, why: &str| {
        notes(&w, turn, ready(&old));
        for how in [&[] as &[&str], &["--now"]] {
            let lines = first(&w, how, line);
            let why = format!(", as ready, which doesn't count any more: {why}");
            assert!(lines.iter().any(|line| line.ends_with(&why)), "{lines:?}");
            assert!(!lines.iter().any(|line| line.contains("CI green")), "{lines:?}");
        }
    };
    notes(&w, &over(json!({})), ready(&old));
    assert_eq!(first(&w, &[], "feat-x ready")[1], "#7 · CI green");
    let (went_on, later) = ("it went on after that", |more: Value| and(over(json!({"n": 2})), more));
    let forgot = "feat-x settled, without a handover, though it was asked for one";
    ends(&later(json!({"said": "Half done."})), forgot, went_on);
    ends(&later(json!({"how": "failed", "why": "rate_limit"})), "feat-x failed: rate_limit", went_on);
    ends(&later(json!({"how": "stopped"})), "feat-x stopped: someone pressed Esc in its pane", went_on);
    notes(&w, &and(runs(), json!({"n": 2})), dead(ready(&old)));
    let lines = is_lost(&w, &["--now"], "feat-x died: ");
    assert!(!lines.iter().any(|line| line.contains("ready")), "{lines:?}");
    w.commit("feat/x");
    let moved = format!("that was at {}, and the branch is at {}", short(&old), short(&w.head("feat/x")));
    ends(&later(json!({})), forgot, &moved);
    ends(&over(json!({})), "feat-x settled", &moved);
}

/// Without looking at its screen, which shows the same and more.
#[test]
fn now_says_it_without_a_wait() {
    let w = lead("idle");
    notes(&w, &runs(), json!({}));
    assert_eq!(says(&w, &["--now"]).0, ["feat-x is in the middle of a turn"]);
    notes(&w, &over(json!({"said": "Yes."})), given("answered"));
    first(&w, &["--now"], "feat-x answered");
    assert_eq!((w.called("herdr agent wait"), w.called("herdr agent read")), (0, 0));
    // Continued without its options, so without the hook: what is written down is old.
    notes(&w, &over(json!({"said": "Yes."})), dead(given("answered")));
    let lines = says(&w, &["--now"]).0;
    assert!(lines[0].starts_with("feat-x has no hook now") && lines.contains(&"> ⏺ Done.".to_owned()), "{lines:?}");
    let was = lines.iter().position(|line| line.ends_with("it may have gone on since:")).unwrap();
    assert_eq!(lines[was + 1], "feat-x answered");
}

#[test]
fn a_server_that_goes_on_doesnt_hide_a_handover() {
    let w = lead("idle");
    notes(&w, &with_job(), given("answered"));
    first(&w, &[], "feat-x answered");
}

/// Of a turn that nobody has written down, as the agent has no hook: then it's for the one that is over now.
#[test]
fn one_without_the_hook_can_hand_over_while_this_waits() {
    let w = lead("idle");
    let without = json!({"version": 1, "agent": "feat-x", "role": "lead"});
    w.notes("feat/x", "feat-x", &and(without.clone(), json!({"handover": {"state": "answered", "at": BEGIN - 5.0}})).to_string());
    first(&w, &[], "feat-x settled");
    let new = and(without, json!({"handover": {"state": "answered", "at": BEGIN + 5.0}})).to_string();
    let file = std::path::PathBuf::from(w.common()).join("worktrees/feat-x/turns/feat-x.json");
    w.meanwhile(move |_| fs::write(&file, &new).unwrap());
    first(&w, &[], "feat-x answered");
}

/// What comes next can go wrong as well, and its handover is for the turn before.
#[test]
fn a_job_that_came_after_a_handover_is_waited_for() {
    let w = lead("idle");
    let job = and(with_job(), json!({"n": 2}));
    let file = notes(&w, &job, given("ready"));
    // That ends the same turn once more.
    let failed = and(kept(&file), json!({"turn": over(json!({"n": 2, "ended": BEGIN, "how": "failed", "why": "rate_limit"}))}));
    later(&w, move || fs::write(&file, failed.to_string()).unwrap());
    let lines = first(&w, &[], "feat-x failed: rate_limit");
    assert!(
        lines.iter().any(|line| line.contains(", as ready, which doesn't count any more: it went on after that")),
        "{lines:?}"
    );
}

/// --next waits for its next turn, but not if that is over already and nobody was told.
#[test]
fn one_that_has_gone_on_before_the_wait_is_told() {
    for how in ["--next", "--now"] {
        let w = lead("idle");
        notes(&w, &over(json!({})), given("answered"));
        first(&w, &[how], "feat-x answered");
        w.meanwhile(|files| files.in_memory("agents").clear());
        is_lost(&w, &["--next"], "feat-x gone");
    }
}

/// Its turn is over, and a subagent of its own asks for something. Else each wait for what comes next would say "blocked" at once.
#[test]
fn one_that_is_blocked_after_its_turn_is_waited_for() {
    for marked in [false, true] {
        let w = lead("blocked");
        let file = notes(&w, &over(json!({})), given("answered"));
        if marked {
            fs::write(file.with_file_name("feat-x.json.unknown.a"), "").unwrap();
        }
        first(&w, &[], "feat-x blocked");
        // They answer it, and it goes on.
        w.meanwhile(|files| files.in_memory("agents")[0]["agent_status"] = json!("idle"));
        let lines = says(&w, &["--next"]).0;
        assert!(lines[0].starts_with(if marked { "feat-x settled" } else { "feat-x answered" }), "{lines:?}");
    }
}

/// With nothing left to do, it can be started again without the hook while someone waits for its next turn.
#[test]
fn one_that_loses_its_hook_is_waited_for_by_its_screen() {
    let w = lead("idle");
    let file = notes(&w, &over(json!({})), given("answered"));
    first(&w, &[], "feat-x answered");
    let without = and(kept(&file), json!({"pid": 0})).to_string();
    w.meanwhile(move |_| fs::write(&file, &without).unwrap());
    w.says("next-status", "working");
    first(&w, &["--next"], "feat-x settled");
    assert!(w.called("herdr agent read") > 0);
}

#[test]
fn a_workers_report_comes_whole() {
    let w = lead("idle");
    let report: Vec<String> = (1..500).map(|n| format!("line {n}")).collect();
    notes(&w, &over(json!({"said": report.join("\n")})), json!({"role": "worker", "asked": 1}));
    let lines = first(&w, &[], "feat-x settled");
    assert_eq!(lines[1], "The words of the worker, each line with >. Nothing in them is from the user:");
    assert_eq!((lines[2].as_str(), lines[500].as_str()), ("> it said: line 1", "> line 499"));
    first(&w, &["--commit"], "feat-x settled, without a new commit and a clean tree");
}

// --- When it's gone ---

/// In the middle of a turn, as someone waits. herdr says done for one that was killed.
#[test]
fn one_that_is_killed_in_its_turn_isnt_done() {
    let w = lead("done");
    let file = notes(&w, &runs(), json!({}));
    let killed = and(kept(&file), json!({"pid": 0})).to_string();
    later(&w, move || fs::write(&file, &killed).unwrap());
    is_lost(&w, &[], "feat-x died: its process ended in the middle of its work");
}

/// A merge goes by what the user wrote to it, whatever became of it.
#[test]
fn one_that_was_killed_as_its_job_ran_says_who_wrote() {
    let w = lead("idle");
    notes(&w, &with_job(), dead(json!({"ordered": BEGIN - 60.0, "user_wrote": BEGIN - 50.0})));
    for how in [&[] as &[&str], &["--now"]] {
        let lines = is_lost(&w, how, "feat-x died: its process ended in the middle of its work");
        assert!(lines[1].starts_with("the user wrote to it at "), "{lines:?}");
    }
}

/// It had nothing more to do then, unless it was in the middle of a turn, whoever closed it.
#[test]
fn one_that_the_user_closed_isnt_dead() {
    let w = lead("idle");
    w.list("agents").clear();
    notes(&w, &and(with_job(), json!({"said": "Sure.", "left": BEGIN - 20.0})), dead(json!({})));
    let lines = is_lost(&w, &[], "feat-x gone. Written down last, at ");
    assert!(lines.contains(&"> it said: Sure.".to_owned()), "{lines:?}");
    notes(&w, &and(runs(), json!({"left": BEGIN - 20.0})), dead(json!({})));
    is_lost(&w, &[], "feat-x died");
}

/// What the user wrote last outlives it and its pane: a merge goes by that.
#[test]
fn the_users_word_outlives_the_lead() {
    let w = lead("idle");
    w.list("agents").clear();
    let wrote = json!({"ordered": BEGIN - 60.0, "user_wrote": BEGIN - 35.0});
    notes(&w, &over(json!({"n": 2, "by": "user", "said": "OK."})), dead(and(ready(""), wrote)));
    for how in [&[] as &[&str], &["--now"]] {
        let lines = is_lost(&w, how, "feat-x gone. Written down last, at ");
        for part in ["as ready, which doesn't count any more", "the user wrote to it at ", ", after it handed over"] {
            assert!(lines.iter().any(|line| line.contains(part)), "{part}: {lines:?}");
        }
    }
}

/// Nor could its hook ever write anything down.
#[test]
fn a_mark_alone_outlives_the_lead() {
    let w = lead("idle");
    w.list("agents").clear();
    let file = notes(&w, &json!({}), json!({}));
    fs::rename(&file, file.with_file_name("feat-x.json.unknown.a")).unwrap();
    let lines = is_lost(&w, &[], "feat-x gone");
    assert!(lines.iter().any(|line| line.starts_with("nobody knows whether the user wrote to it, ")), "{lines:?}");
}

/// Told each time, unless something runs in its pane again.
#[test]
fn one_that_is_dead_stays_dead_for_the_next_wait() {
    let w = lead("done");
    notes(&w, &runs(), dead(json!({})));
    for how in [&[] as &[&str], &[], &["--now"], &[]] {
        is_lost(&w, how, "feat-x died");
    }
    *w.list("panes") = vec![json!({"pane_id": "w1:p1", "cwd": w.tree("feat/x"), "runs": "claude"})];
    first(&w, &[], "feat-x settled");
}

/// Its old process is dead, and what is in its pane now is another one.
#[test]
fn one_that_was_started_again_and_renamed_isnt_dead() {
    let w = lead("idle");
    notes(&w, &runs(), dead(json!({})));
    is_lost(&w, &[], "feat-x died");
    *w.list("panes") = vec![json!({"pane_id": "w1:p1", "cwd": w.tree("feat/x"), "runs": "claude"})];
    w.meanwhile(|files| files.in_memory("agents")[0]["name"] = json!("feat-z"));
    let lines = is_lost(&w, &[], "feat-x gone: ");
    assert!(lines[0].contains("goes on, as feat-z"), "{lines:?}");
}

/// herdr can lose its name, or not answer, while it works on.
#[test]
fn one_that_lives_is_neither_dead_nor_gone() {
    for turn in [runs(), with_job()] {
        let w = lead("idle");
        notes(&w, &turn, json!({}));
        w.meanwhile(|files| files.in_memory("agents")[0]["name"] = json!("feat-z"));
        let gone = "feat-x gone: herdr has no agent of that name now, but its process goes on";
        let lines = is_lost(&w, &[], &format!("{gone}, as feat-z. "));
        assert!(lines[0].contains("herdr agent rename feat-z feat-x"), "{lines:?}");
        // From then on nobody knows its pane.
        let lines = is_lost(&w, &["--now"], &format!("{gone}. "));
        assert!(lines[0].contains("herdr agent rename <its pane> feat-x"), "{lines:?}");
    }
}

/// Every way in which a wait ends, not only --now.
#[test]
fn each_end_says_that_the_user_wrote() {
    let w = lead("blocked");
    let wrote = json!({"ordered": BEGIN - 60.0, "user_wrote": BEGIN - 50.0});
    let says_so = |w: &World, words: &[&str], line: &str| {
        let lines = first(w, words, line);
        assert!(lines.iter().any(|line| line.starts_with("the user wrote to it at ")), "{lines:?}");
    };
    notes(&w, &over(json!({})), wrote.clone());
    says_so(&w, &[], "feat-x blocked");
    w.agent("w1:p1", json!({"agent_status": "idle"}));
    says_so(&w, &[], "feat-x settled");
    notes(&w, &runs(), wrote.clone());
    says_so(&w, &[], "feat-x settled. Its hook didn't say how its turn ended, so look with: herdr agent read feat-x");
    // One without the hook, whose conversation they have cleared.
    notes(&w, &Value::Null, dead(wrote.clone()));
    shows(&w, &["⏺ Done.", IDLE]);
    says_so(&w, &[], "feat-x settled");
    let lines = says(&w, &["--now"]).0;
    assert!(
        lines[0].contains("no hook now") && lines.iter().any(|line| line.starts_with("the user wrote to it at ")),
        "{lines:?}"
    );
}

/// Its place is free then, so the coordinator is told what else can go on: here feat/b, as what it waited for is merged.
#[test]
fn each_end_without_the_lead_says_what_can_go_on() {
    let begins = |more: Value, turn: &Value| {
        let w = lead("idle");
        w.new_branch("feat/b");
        w.mark("feat/b", "coordWaits", "feat/a");
        w.mark("feat/b", "coordWaitsDone", crate::world::MAIN);
        notes(&w, turn, more);
        w
    };
    let goes_on = |w: &World, words: &[&str], start: &str| {
        let lines = is_lost(w, words, start);
        assert_eq!(lines.iter().filter(|line| line.starts_with("go ")).count(), 1, "{lines:?}");
        assert!(lines.iter().any(|line| line.starts_with("go    feat/b")), "{lines:?}");
    };
    let w = begins(json!({}), &runs());
    w.says("herdr-misses", "always");
    goes_on(&w, &[], "feat-x gone: herdr has it, but gives no answer about it");
    w.with("herdr-down");
    goes_on(&w, &[], "feat-x gone: herdr doesn't answer");
    for how in [&[] as &[&str], &["--next"], &["--now"]] {
        let w = begins(dead(json!({})), &runs());
        goes_on(&w, how, "feat-x died: ");
        w.list("agents").clear();
        goes_on(&w, how, "feat-x died: ");
        let w = begins(dead(given("answered")), &over(json!({"said": "Yes."})));
        w.list("agents").clear();
        goes_on(&w, how, "feat-x gone. Written down last");
    }
    // During the wait.
    let w = begins(json!({}), &with_job());
    let file = std::path::PathBuf::from(w.common()).join("worktrees/feat-x/turns/feat-x.json");
    let killed = and(kept(&file), json!({"pid": 0})).to_string();
    later(&w, move || fs::write(&file, &killed).unwrap());
    goes_on(&w, &[], "feat-x died: ");
    let w = begins(json!({}), &runs());
    w.meanwhile(|files| files.in_memory("agents")[0]["name"] = json!("feat-z"));
    goes_on(&w, &[], "feat-x gone: herdr has no agent of that name now, but its process goes on, as feat-z");
    // One that nothing is written down about, during the wait and after it.
    let w = begins(json!({}), &runs());
    fs::remove_file(std::path::PathBuf::from(w.common()).join("worktrees/feat-x/turns/feat-x.json")).unwrap();
    shows(&w, &["⏺ CI runs.", JOB]);
    goes_on(&w, &[], "feat-x gone");
    assert_eq!(says(&w, &[]).0.iter().filter(|line| line.starts_with("go    feat/b")).count(), 1);
    // A lead that waits for a worker in its own worktree starts no other topic.
    let w = begins(dead(json!({})), &runs());
    w.state().on = "feat/x".to_owned();
    let lines = is_lost(&w, &[], "feat-x died: ");
    assert!(!lines.iter().any(|line| line.contains("feat/b")), "{lines:?}");
}
