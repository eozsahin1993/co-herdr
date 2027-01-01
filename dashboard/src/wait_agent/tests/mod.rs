//! wait-agent.sh in a made-up world. With the real git, hook.sh and handover.sh it's in dashboard/tests/real/wait_agent.rs
//! and handover.rs.

use super::logic::{call, is_worker_of, Call, Seen, Stands};
use super::view::theirs;
use super::{waits, Lost};
use crate::shared::turn::Notes;
use crate::world::{and, World, BEGIN};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

mod handed_over;

const IDLE: &str = "⏵⏵ auto mode on (shift+tab to cycle)";
const LOST_TURN: &str = "feat-x settled. Nobody knows how its turn ended, so look with: herdr agent read feat-x";
const JOB: &str = "⏵⏵ auto mode on · 1 shell · ↓ to manage";

/// The lead of feat/x, and someone in the main checkout who waits for it.
fn lead(status: &str) -> World {
    let w = World::new();
    w.topic("w1", "feat/x", status);
    w.agent("w1:p1", json!({"cwd": w.tree("feat/x"), "agent": "claude"}));
    shows(&w, &["⏺ Done.", IDLE]);
    w
}

/// What it has said, and the line below its input box.
fn shows(w: &World, screen: &[&str; 2]) {
    let line = "─".repeat(40);
    w.says("screen-w1:p1", &format!("{}\n\n{line}\n❯ \n{line}\n  {}\n", screen[0], screen[1]));
}

/// Its hook has written down that, and with it a process that lives.
fn notes(w: &World, turn: &Value, more: Value) -> PathBuf {
    let all = json!({"version": 1, "agent": "feat-x", "role": "lead", "pid": std::process::id(), "turn": turn});
    w.notes("feat/x", "feat-x", &and(all, more).to_string());
    PathBuf::from(w.common()).join("worktrees/feat-x/turns/feat-x.json")
}

fn kept(file: &PathBuf) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

/// A turn that runs, and one that is over.
fn runs() -> Value {
    json!({"n": 1, "by": "coordinator", "began": BEGIN - 60.0})
}
fn over(more: Value) -> Value {
    and(json!({"n": 1, "by": "coordinator", "began": BEGIN - 60.0, "ended": BEGIN - 30.0, "how": "done"}), more)
}
fn with_job() -> Value {
    over(json!({"waits": [{"type": "shell", "what": "npm test"}]}))
}
/// What its hook has written down once it has handed over in its second turn.
fn answered() -> String {
    let turn = json!({"n": 2, "by": "itself", "began": BEGIN, "ended": BEGIN + 1.0, "how": "done", "said": "It is green."});
    let given = json!({"state": "answered", "at": BEGIN + 0.5, "turn": 2, "commit": "", "said": "It is green."});
    let pid = std::process::id();
    json!({"version": 1, "agent": "feat-x", "role": "lead", "pid": pid, "turn": turn, "handover": given}).to_string()
}

/// What it prints, and whether it's over well.
fn says(_: &World, words: &[&str]) -> (Vec<String>, Result<(), Lost>) {
    let words = [&["feat-x"], words].concat();
    let mut lines = vec![];
    let end = waits(call(&words).unwrap(), &mut |line| lines.extend(line.split('\n').map(str::to_owned)));
    (lines, end)
}

/// Which waits it has asked herdr for.
fn asked(w: &World) -> Vec<String> {
    let calls = w.calls();
    calls
        .iter()
        .filter_map(|call| call.strip_prefix("herdr agent wait feat-x"))
        .map(|call| call.trim_start().to_owned())
        .collect()
}

#[track_caller]
fn first(w: &World, words: &[&str], line: &str) -> Vec<String> {
    let (lines, end) = says(w, words);
    assert_eq!((lines[0].as_str(), end), (line, Ok(())), "{lines:?}");
    lines
}

#[track_caller]
fn is_lost(w: &World, words: &[&str], start: &str) -> Vec<String> {
    let (lines, end) = says(w, words);
    assert_eq!(end, Err(Lost), "{lines:?}");
    assert!(lines[0].starts_with(start), "{lines:?}");
    lines
}

#[test]
fn only_these_words_mean_something() {
    let agent = Call { agent: "feat-x", ..Call::default() };
    assert_eq!(call(&["feat-x"]), Some(agent));
    assert_eq!(call(&["feat-x", "--next", "--commit"]), Some(Call { commit: true, next: true, ..agent }));
    assert_eq!(call(&["feat-x", "--now"]), Some(Call { now: true, ..agent }));
    for wrong in [&[][..], &["--next"], &["feat-x", "--odd"], &["feat-x", "--now", "--next"], &["feat-x", "--commit", "--now"]] {
        assert_eq!(call(wrong), None, "{wrong:?}");
    }
}

/// By what its hook wrote down.
#[test]
fn how_a_turn_stands() {
    let (job, once, daily) = (json!([{"type": "shell"}]), json!([{"type": "cron", "once": true}]), json!([{"type": "cron"}]));
    let given = json!({"state": "ready", "at": BEGIN - 40.0, "turn": 1, "commit": "abc"});
    for (turn, handover, stands) in [
        (Value::Null, Value::Null, Stands::Over),
        (runs(), Value::Null, Stands::Runs),
        (over(json!({})), Value::Null, Stands::Over),
        (over(json!({"waits": job})), Value::Null, Stands::Waits),
        (over(json!({"waits": once})), Value::Null, Stands::Waits),
        (over(json!({"waits": daily})), Value::Null, Stands::Over),
        // What it handed over counts, but not that of another turn, or of a commit that it has gone on from.
        (over(json!({"waits": job})), given.clone(), Stands::Over),
        (over(json!({"waits": job, "n": 2})), given.clone(), Stands::Waits),
        (over(json!({"waits": job})), and(given.clone(), json!({"commit": "abd"})), Stands::Waits),
        // After an error or Esc nothing that still runs brings it back to its work.
        (over(json!({"waits": job, "how": "failed"})), Value::Null, Stands::Over),
        (over(json!({"waits": job, "how": "stopped"})), Value::Null, Stands::Over),
    ] {
        let record = json!({"version": 1, "turn": turn, "handover": handover});
        assert_eq!(Seen { notes: Notes::of(&record), head: "abc".to_owned() }.stands(), stands, "{record}");
    }
    assert_eq!(Seen { notes: Notes::Broken, head: String::new() }.stands(), Stands::Unknown);
}

// --- Without the hook, by its screen ---

#[test]
fn it_settled_when_its_turn_is_over() {
    let w = lead("idle");
    first(&w, &[], "feat-x settled");
    first(&w, &["--commit"], "feat-x settled, without a new commit and a clean tree");
    // Text about shells is no job.
    shows(&w, &["✻ Worked for 26s · done 12:24 PM · 1 shell still running", IDLE]);
    first(&w, &[], "feat-x settled");
}

#[test]
fn it_is_blocked_when_it_asks() {
    let w = lead("blocked");
    for how in [&[][..], &["--now"]] {
        assert_eq!(says(&w, how), (vec!["feat-x blocked".to_owned()], Ok(())));
    }
}

/// Answered in its own pane: the wait doesn't say blocked again meanwhile.
#[test]
fn next_waits_until_a_blocked_one_goes_on() {
    let w = lead("blocked");
    w.says("next-status", "done");
    first(&w, &["--next"], "feat-x settled");
    // answer.sh closes the question first, and only then sends the answer: that gets time to arrive.
    assert_eq!(asked(&w), ["--until working --until idle --until done", "--until working --until blocked --timeout 30000", ""]);
}

#[test]
fn next_waits_for_a_new_turn_of_an_idle_one() {
    let w = lead("idle");
    w.says("next-status", "blocked");
    first(&w, &["--next"], "feat-x blocked");
    assert_eq!(asked(&w)[0], "--until working --until blocked");
}

#[test]
fn a_job_of_its_own_is_waited_for() {
    let w = lead("idle");
    shows(&w, &["⏺ The tests worker is at it.", JOB]);
    // The made-up herdr drops it when it's asked to wait for its next turn.
    is_lost(&w, &[], "feat-x gone");
    assert_eq!(asked(&w), ["--until working --until blocked --timeout 30000", "", "--until working --until blocked"]);
}

/// Another kind of agent shows it in its own way.
#[test]
fn its_kind_says_whether_a_job_runs() {
    let w = lead("idle");
    w.agent("w1:p1", json!({"cwd": w.tree("feat/x"), "agent": "other"}));
    w.says("screen-w1:p1", "jobs: 0\n");
    first(&w, &[], "feat-x settled");
    w.says("screen-w1:p1", "jobs: 2\n");
    is_lost(&w, &[], "feat-x gone");
}

/// The second time that it's asked for its state, herdr doesn't answer.
#[test]
fn one_missing_answer_doesnt_make_an_old_question_a_new_one() {
    let w = lead("blocked");
    w.says("next-status", "done");
    w.says("herdr-misses", "1");
    first(&w, &["--next"], "feat-x settled");
}

#[test]
fn now_shows_the_end_of_its_screen() {
    let w = lead("idle");
    w.says("screen-w1:p1", "⏺ My \u{1b}[1mreport\u{1b}[0m.\n\nAs asked.\n");
    let no_hook = "feat-x has no hook now that keeps what it says and whether the user wrote to it. The end of its screen:";
    assert_eq!(says(&w, &["--now"]).0, [no_hook, "> ⏺ My report.", "> ", "> As asked."]);
    // What is written down is from before that.
    notes(&w, &over(json!({"said": "Yes."})), json!({"pid": 0}));
    let was = "This was written down at Mar 09, ";
    let lines = says(&w, &["--now"]).0;
    assert!(lines[5].starts_with(was) && lines[5].ends_with(", and it may have gone on since:"), "{lines:?}");
    assert_eq!((lines[4].as_str(), lines[6].as_str(), lines[8].as_str()), ("", "feat-x settled", "> it said: Yes."));
    assert!(asked(&w).is_empty());
}

// --- With it ---

/// herdr can miss a short turn, so its hook is looked at each minute.
#[test]
fn a_turn_that_herdr_missed_is_told() {
    for how in [&[][..], &["--next"]] {
        let w = lead("idle");
        let file = notes(&w, &with_job(), json!({"told": BEGIN - 30.0}));
        let mut looks = 0;
        w.meanwhile(move |_| {
            looks += 1;
            if looks == 4 {
                fs::write(&file, answered()).unwrap();
            }
        });
        let lines = first(&w, how, "feat-x answered");
        assert_eq!(lines[2], "> it said: It is green.");
        assert!(w.state().now > BEGIN + 60.0, "it didn't wait");
    }
}

/// An end of its turn that nobody was told: then --next must not wait for one that may never come. Once it's told it does.
#[test]
fn each_end_is_told_once() {
    let w = lead("idle");
    let file = notes(&w, &over(json!({"said": "Yes."})), json!({}));
    first(&w, &["--next"], "feat-x settled");
    assert_eq!(kept(&file)["told"].as_f64(), Some(BEGIN - 30.0));
    w.meanwhile(|files| files.in_memory("agents").clear());
    is_lost(&w, &["--next"], "feat-x gone: herdr has no agent of that name now, but its process goes on. ");
}

#[test]
fn a_late_hook_gets_ten_seconds() {
    let w = lead("idle");
    let file = notes(&w, &runs(), json!({}));
    first(&w, &[], "feat-x settled. Its hook didn't say how its turn ended, so look with: herdr agent read feat-x");
    assert!(w.state().now < BEGIN + 60.0);
    let mut looks = 0;
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 15 {
            fs::write(&file, answered()).unwrap();
        }
    });
    first(&w, &[], "feat-x answered");
}

#[test]
fn what_cant_be_read_is_said() {
    let w = lead("idle");
    let file = notes(&w, &over(json!({})), json!({}));
    let mark = file.with_file_name("feat-x.json.unknown.abcdef");
    fs::write(mark, "").unwrap();
    let nobody = format!(
        "nobody knows whether the user wrote to it, as what its hook had to write down is missing or can't be read: {}",
        file.to_string_lossy()
    );
    let lines = first(&w, &[], LOST_TURN);
    assert_eq!(lines[1], nobody);
    let lines = says(&w, &["--now"]).0;
    let failed = "feat-x has a hook, but that couldn't write down how its last turn went. The end of its screen:";
    assert_eq!((lines[0].as_str(), lines.last()), (failed, Some(&nobody)));
    // It may have ended before this began, so nobody waits for its next turn.
    assert_eq!(first(&w, &["--next"], LOST_TURN)[1], nobody);
    // Its screen is the only one that knows of a job.
    shows(&w, &["⏺ CI runs.", JOB]);
    let mut looks = 0;
    w.meanwhile(move |files| {
        looks += 1;
        if looks == 3 {
            files.in_memory("agents").clear();
        }
    });
    is_lost(&w, &[], "feat-x gone: herdr has no agent of that name now, but its process goes on");
}

/// As one that a newer Heel wrote: none of its words are told.
#[test]
fn a_file_of_another_version_isnt_read() {
    let w = lead("idle");
    notes(&w, &over(json!({"said": "It is blue."})), json!({"version": 2}));
    let lines = first(&w, &[], "feat-x settled");
    assert!(!lines.iter().any(|line| line.contains("blue")), "{lines:?}");
}

/// In its pane. It goes on with what the coordinator asked for, and the coordinator is told their words.
#[test]
fn what_the_user_answered_is_told() {
    let w = lead("idle");
    let answers = json!([{"at": BEGIN - 50.0, "question": "Which color?", "answer": "green, and wait for me · a light one"}]);
    notes(&w, &over(json!({})), json!({"ordered": BEGIN - 60.0, "answers": answers}));
    for words in [&[][..], &["--now"]] {
        let lines = first(&w, words, "feat-x settled");
        let said = r#" the user answered its question "Which color?" with "green, and wait for me · a light one""#;
        assert!(lines.iter().any(|line| line.ends_with(said)), "{lines:?}");
    }
}

/// While it waits, its hook couldn't write something down.
#[test]
fn a_mark_that_comes_later_ends_the_wait() {
    let w = lead("idle");
    let file = notes(&w, &with_job(), json!({}));
    let mut looks = 0;
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 4 {
            fs::write(file.with_file_name("feat-x.json.unknown.a"), "").unwrap();
        }
    });
    assert!(first(&w, &[], LOST_TURN)[1].starts_with("nobody knows whether the user wrote to it, "));
}

/// With a mark it's the screen that knows of a job. Once that is through, and it has written down a turn again, that is told.
#[test]
fn a_job_is_waited_for_beside_a_mark() {
    let w = lead("idle");
    let file = notes(&w, &runs(), json!({}));
    let mark = file.with_file_name("feat-x.json.unknown.a");
    fs::write(&mark, "").unwrap();
    shows(&w, &["⏺ CI runs.", JOB]);
    let mut looks = 0;
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 8 {
            fs::write(&file, answered()).unwrap();
            fs::remove_file(&mark).unwrap();
        }
    });
    first(&w, &[], "feat-x answered");
    assert!(w.state().now > BEGIN + 30.0, "it didn't wait");
}

/// One that goes on without the hook has none, mark or not. So its next turn is waited for, as ever.
#[test]
fn a_mark_from_before_is_no_hook() {
    let w = lead("idle");
    let file = notes(&w, &over(json!({})), json!({"pid": 0}));
    fs::write(file.with_file_name("feat-x.json.unknown.a"), "").unwrap();
    let lines = says(&w, &["--now"]).0;
    assert!(lines[0].starts_with("feat-x has no hook now"), "{lines:?}");
    assert!(lines.last().unwrap().starts_with("nobody knows whether the user wrote to it, "), "{lines:?}");
    w.meanwhile(|files| files.in_memory("agents").clear());
    is_lost(&w, &["--next"], "feat-x gone");
}

/// It went on after it had handed over, in a turn of its own or with a commit.
#[test]
fn an_older_handover_doesnt_count() {
    let w = lead("idle");
    for (commit, why) in
        [(w.head("feat/x"), "it went on after that"), ("abcdef1234".to_owned(), "that was at abcdef1, and the branch is at ")]
    {
        let given = json!({"state": "answered", "at": BEGIN - 300.0, "turn": 1, "commit": commit});
        notes(&w, &over(json!({"n": 2, "by": "itself"})), json!({"handover": given}));
        let lines = first(&w, &[], "feat-x settled");
        let was = format!(", as answered, which doesn't count any more: {why}");
        assert!(lines[1].starts_with("it had handed over at ") && lines[1].contains(&was), "{lines:?}");
    }
}

/// After a restart of herdr.
#[test]
fn one_that_was_cut_off_says_whether_it_goes_on() {
    let cut = "feat-x cut off: it was started again in the middle of its work";
    let w = lead("idle");
    notes(&w, &over(json!({"how": "cut"})), json!({"cut": BEGIN - 10.0}));
    first(&w, &[], &format!("{cut}, and goes on by itself in a moment"));
    notes(&w, &over(json!({"how": "cut"})), json!({"cut": BEGIN - 100.0})); // it should have by now
    assert_eq!(first(&w, &["--now"], cut).len(), 1);
    notes(&w, &over(json!({"how": "cut"})), json!({"ordered": BEGIN - 60.0, "user_wrote": BEGIN - 50.0}));
    assert!(first(&w, &["--now"], cut)[1].starts_with("the user wrote to it at "));
}

// --- When it's gone ---

/// herdr lets go of it between two looks: then nothing that it's asked about that agent succeeds any more.
#[test]
fn one_that_herdr_drops_in_between_has_died() {
    for how in [&[][..], &["--now"], &["--next"]] {
        let w = lead("idle");
        let file = notes(&w, &runs(), json!({"pid": 0}));
        w.meanwhile(|files| files.in_memory("agents").clear());
        let died = format!("feat-x died: its process ended in the middle of its work. What it did is in {}", w.tree("feat/x"));
        let lines = is_lost(&w, how, &died);
        assert_eq!(lines[0], died);
        // It's found out again for the next one that waits.
        assert_eq!(is_lost(&w, how, &died)[0], died);
        assert_eq!(kept(&file)["turn"]["ended"], Value::Null);
    }
}

/// Its process ends as a job of its own runs.
#[test]
fn one_that_is_killed_during_the_wait_has_died() {
    let w = lead("idle");
    let file = notes(&w, &with_job(), json!({}));
    let killed = kept(&file).to_string().replace(&format!("\"pid\":{}", std::process::id()), "\"pid\":0");
    let there = file.clone();
    w.meanwhile(move |_| fs::write(&there, &killed).unwrap());
    let lines = is_lost(&w, &[], "feat-x died: its process ended in the middle of its work. What it did is in ");
    assert!(lines[0].ends_with(". herdr still has an agent in its pane: if it was started again, that was without the hook"));
}

#[test]
fn a_herdr_that_doesnt_answer_for_a_moment_ends_no_wait() {
    for (turn, how) in [(runs(), &[][..]), (with_job(), &[]), (runs(), &["--now"])] {
        let w = lead("idle");
        let file = notes(&w, &turn, json!({}));
        if how.is_empty() {
            // Down once it waits, and there again a moment later.
            let mut looks = 0;
            w.meanwhile(move |files| {
                looks += 1;
                if looks == 1 {
                    files.put("herdr-down", "");
                } else {
                    files.remove("herdr-down");
                    fs::write(&file, answered()).unwrap();
                }
            });
        } else {
            w.with("herdr-down");
            w.meanwhile(move |files| {
                files.remove("herdr-down");
                fs::write(&file, answered()).unwrap();
            });
        }
        let lines = first(&w, how, "feat-x answered");
        assert!(lines.contains(&"> it said: It is green.".to_owned()), "{lines:?}");
    }
}

/// Without the hook nothing says whether its process lives, so only an answer of herdr counts.
#[test]
fn nor_does_it_make_one_without_the_hook_gone() {
    let w = lead("idle");
    w.with("herdr-down");
    w.meanwhile(|files| files.remove("herdr-down"));
    first(&w, &[], "feat-x settled");
    // It never answers again.
    w.with("herdr-down");
    w.meanwhile(|_| {});
    let began = w.state().now;
    is_lost(&w, &[], "feat-x gone: herdr doesn't answer. Wait again once it's back");
    assert_eq!(w.state().now - began, 10.0);
}

/// herdr lists it, and gives no answer about it. That is no end of an agent, but this can't wait for ever.
#[test]
fn one_that_nothing_is_said_about_is_given_up() {
    let w = lead("idle");
    w.says("herdr-misses", "always");
    is_lost(&w, &[], "feat-x gone: herdr has it, but gives no answer about it");
    assert_eq!(w.state().now - BEGIN, 60.0);
}

#[test]
fn one_that_has_another_name_now_can_be_named_again() {
    let w = lead("idle");
    notes(&w, &with_job(), json!({}));
    let mut agent = w.list("agents")[0].clone();
    agent["name"] = json!("feat-z");
    w.meanwhile(move |files| *files.in_memory("agents") = vec![agent.clone()]);
    let lines = is_lost(&w, &[], "feat-x gone: herdr has no agent of that name now, but its process goes on, as feat-z. ");
    assert!(lines[0].ends_with("To wait for it, it needs its name back: herdr agent rename feat-z feat-x"), "{lines:?}");
}

/// Without the hook, what runs in its pane says whether it goes on, for one that has lost its name.
#[test]
fn one_without_a_name_goes_on_as_long_as_its_pane_does() {
    for (runs, said) in [("claude", ": herdr has no agent of that name now, but its process goes on, as w1:p1. "), ("", "")] {
        let w = lead("idle");
        *w.list("panes") = vec![json!({"pane_id": "w1:p1", "runs": runs})];
        w.meanwhile(|files| files.in_memory("agents")[0]["name"] = json!(""));
        let lines = is_lost(&w, &[], &format!("feat-x gone{said}"));
        assert_eq!(lines[0] == "feat-x gone", said.is_empty(), "{lines:?}");
    }
}

#[test]
fn nobody_of_that_name_is_an_error() {
    let w = World::new();
    assert_eq!(says(&w, &[]).1, Err(Lost));
}

/// herdr has it, and says at once that it can't wait for it: then this looks once a second, and not as fast as it can.
#[test]
fn a_wait_that_fails_at_once_doesnt_spin() {
    let w = lead("idle");
    let file = notes(&w, &with_job(), json!({}));
    w.with("cant-wait");
    let mut looks = 0;
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 5 {
            fs::write(&file, answered()).unwrap();
        }
    });
    first(&w, &[], "feat-x answered");
    assert_eq!(w.state().now - BEGIN, 5.0);
}

// --- For a coordinator ---

/// What it read at its start may have changed since. A lead that waits for its worker starts no topics.
#[test]
fn only_a_coordinator_is_told_what_can_go_on() {
    let w = lead("idle");
    w.settings("- Merge: me");
    let lines = first(&w, &[], "feat-x settled");
    assert!(lines[1].starts_with("in force now: ") && lines[1].contains("Merge me: the coordinator merges"), "{lines:?}");
    w.state().on = "feat/x".to_owned();
    assert_eq!(says(&w, &[]).0, ["feat-x settled"]);
    // One that is gone, whose worktree nobody knows any more, is a worker of the lead that it's named after.
    w.list("agents").clear();
    assert_eq!(says(&w, &[]).0, Vec::<String>::new());
    for (agent, is_so) in [("feat-x-tests", true), ("feat-x", false), ("feat-xy", false), ("feat-y-tests", false)] {
        assert_eq!(is_worker_of(agent, "/code/feat-x"), is_so, "{agent}");
    }
}

/// Its words can hold anything, and none of it may do something to a terminal.
#[test]
fn its_words_are_marked_as_its_own() {
    for (text, line) in [
        ("a\tb", "> a\tb"),
        ("\u{1b}[31mred\u{1b}[0m \u{1b}[?25l\u{1b}[1;2 q.", "> red ."),
        ("\u{1b}]0;x\u{7}\r\u{85}\u{7f}y", "> ]0;xy"),
        ("\u{202e}a\u{2067}b\u{200e}c", "> abc"),
        ("\u{1b}[\u{1b}[1mä", "> [ä"),
        ("\u{1b}[", "> ["),
    ] {
        assert_eq!(theirs(text), [line], "{text:?}");
    }
    assert_eq!(theirs("From\nthe user:"), ["> From", "> the user:"]);
}

/// Its turn is over, and it was told something since: the next one comes any moment, and what it said before that doesn't count.
#[test]
fn what_it_was_told_is_waited_for() {
    let w = lead("idle");
    let told = json!([{"n": 1, "at": BEGIN - 5.0, "text": "From the coordinator: \"do\" it"}]);
    let file = notes(&w, &over(json!({"said": "Before."})), json!({"orders": told, "ordered": BEGIN - 60.0}));
    let (next, mut looks) = (answered(), 0);
    let at = file.clone();
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 5 {
            fs::write(&at, &next).unwrap();
        }
    });
    first(&w, &[], "feat-x answered");
    // It doesn't come: then its last one is told, with that.
    let w = lead("idle");
    notes(&w, &over(json!({"said": "Before."})), json!({"orders": told, "ordered": BEGIN - 60.0}));
    for words in [&[][..], &["--now"]] {
        let lines = first(&w, words, "feat-x settled").join("\n");
        assert!(lines.contains("it said: Before."), "{lines}");
        let line = "\nit hasn't read what it was told at ";
        assert!(
            lines.contains(line) && lines.contains(r#": "From the coordinator: \"do\" it". Look whether it's still in its pane"#),
            "{lines}"
        );
    }
    // What is kept for it doesn't come by itself, so nothing is waited for.
    let kept = json!([{"n": 1, "at": BEGIN - 5.0, "text": "do it", "kept": true}]);
    notes(&w, &over(json!({"said": "Before."})), json!({"orders": kept, "ordered": BEGIN - 60.0}));
    let at = w.state().now;
    let lines = first(&w, &[], "feat-x settled").join("\n");
    assert!(lines.contains(": \"do it\". It gets that with its next prompt, with the user's answer"), "{lines}");
    assert_eq!(w.state().now, at + 30.0, "longer than for a prompt that was just sent");
    w.agent("w1:p1", json!({"agent_status": "blocked"}));
    assert!(first(&w, &[], "feat-x blocked")[1].starts_with("it hasn't read what it was told at "));
}

/// Then its job still counts, and its turn after that.
#[test]
fn a_job_is_waited_for_also_if_what_it_was_told_is_lost() {
    let w = lead("idle");
    let file = notes(&w, &with_job(), json!({"orders": [{"n": 1, "at": BEGIN - 5.0, "text": "do it"}]}));
    let mut looks = 0;
    w.meanwhile(move |_| {
        looks += 1;
        if looks == 30 {
            fs::write(&file, answered()).unwrap();
        }
    });
    first(&w, &[], "feat-x answered");
}
