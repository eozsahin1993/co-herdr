//! What is written down of a turn, and who is sent back at its end.

use super::{cron, files, job, lead, worker, Hook, ITSELF, ORDER};
use crate::hook::logic::{read, Then};
use crate::shared::turn::{By, How, Notes, Record, Role, State};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

#[test]
fn a_turn_is_written_down() {
    let its = lead();
    let record = its.record();
    assert_eq!((record.agent.as_deref(), record.role, record.turn, record.owed), (Some("feat-x"), Some(Role::Lead), None, false));
    assert_eq!(record.pid, Some(i64::from(std::process::id())));
    its.is_told("UserPromptSubmit", json!({"prompt": ORDER, "session_id": "abc-1"}));
    let turn = its.turn();
    assert_eq!((turn.n, turn.ended, turn.began), (Some(1), None, Some(its.w.state().now)));
    its.is_by(By::Coordinator, true);
    its.stops(json!({"last_assistant_message": "The tests run.", "background_tasks": job()}));
    its.ended(How::Done);
    let turn = its.turn();
    assert_eq!((turn.said.as_deref(), turn.waits.len()), (Some("The tests run."), 1));
    assert_eq!((turn.waits[0].r#type.as_deref(), turn.waits[0].what.as_deref()), (Some("shell"), Some("npm test")));
    its.prompt(ITSELF);
    assert_eq!(its.turn().n, Some(2));
    its.is_by(By::Itself, true);
    // Without an id, the one from before stays.
    assert_eq!(its.record().session.as_deref(), Some("abc-1"));
    its.is_told("StopFailure", json!({"error": "rate_limit", "last_assistant_message": "API Error"}));
    its.ended(How::Failed);
    assert_eq!((its.turn().why.as_deref(), its.turn().said.as_deref()), (Some("rate_limit"), Some("API Error")));
    its.prompt("hello");
    its.is_told("Interrupt", json!({"reason": "stop"}));
    its.ended(How::Stopped);
    assert!(its.turn().by == Some(By::User) && its.talks());
    // Whatever kind a newer Claude Code gives as the reason, it's kept as a text.
    its.is_told("StopFailure", json!({"error": {"type": "odd"}}));
    assert_eq!(its.turn().why.as_deref(), Some(r#"{"type":"odd"}"#));
}

#[test]
fn nothing_else_changes_the_file() {
    let its = lead();
    its.prompt(ORDER);
    let before = fs::read_to_string(&its.file).unwrap();
    its.is_told("SubagentStop", json!({"agent_id": "x"}));
    its.is_told("Stop", json!({"agent_id": "x"}));
    its.is_told("PostToolUse", json!({"tool_name": "TaskStop", "tool_response": {"answers": {"x": "y"}}}));
    its.is_told("Rocket", json!({}));
    for input in ["", "{", "[1]", "7"] {
        let mut hook = its.hook(&Value::Null);
        input.clone_into(&mut hook.input);
        assert_eq!(hook.then(false), Then::Nothing);
    }
    assert_eq!(fs::read_to_string(&its.file).unwrap(), before);
}

#[test]
fn a_lead_that_forgets_is_sent_back_once() {
    let its = lead();
    its.prompt(ORDER);
    its.stops(json!({"background_tasks": job()}));
    its.prompt(ITSELF);
    its.is_sent_back(json!({}));
    its.stops(json!({}));
    its.ended(How::Done);
    its.prompt(ITSELF);
    its.stops(json!({}));
    its.prompt("From the coordinator: and this");
    its.is_sent_back(json!({}));
    its.stops(json!({}));
}

/// What it handed over is out of date then. Each time it does that again, and no more often.
#[test]
fn one_that_goes_on_after_it_handed_over_is_asked_once_more() {
    let its = lead();
    its.prompt(ORDER);
    its.hands_over();
    its.stops(json!({"last_assistant_message": "Here it is."}));
    assert_eq!(its.record().handover.unwrap().said.as_deref(), Some("Here it is."));
    for _ in 0..2 {
        its.prompt(ITSELF);
        its.is_sent_back(json!({}));
        its.hands_over();
        its.stops(json!({}));
    }
    its.prompt(ITSELF);
    its.is_sent_back(json!({}));
    its.stops(json!({"last_assistant_message": "I forget."}));
    for _ in 0..2 {
        its.prompt(ITSELF);
        its.stops(json!({}));
    }
    its.prompt(ORDER);
    its.hands_over();
    its.stops(json!({}));
    its.prompt("thanks");
    its.stops(json!({}));
    its.prompt(ITSELF);
    its.stops(json!({}));
}

/// Within one turn, so that only the commit makes it untrue.
#[test]
fn a_commit_after_it_handed_over_has_it_do_that_again() {
    let its = lead();
    its.prompt(ORDER);
    its.hands_over();
    its.w.commit("feat/x");
    its.is_sent_back(json!({}));
    its.hands_over();
    its.stops(json!({}));
}

#[test]
fn the_users_own_chat_is_never_sent_back() {
    let its = lead();
    its.prompt("what does this do?");
    its.stops(json!({}));
    its.prompt(ORDER);
    its.prompt("use blue instead");
    its.stops(json!({}));
    its.prompt(ITSELF);
    its.stops(json!({}));
    its.prompt(ORDER);
    its.starts("clear");
    its.prompt("hi");
    its.stops(json!({}));
}

#[test]
fn nor_one_that_waits_or_is_on_hold_or_a_worker() {
    let its = lead();
    its.prompt(ORDER);
    its.stops(json!({"background_tasks": job()}));
    its.w.mark("feat/x", "coordHold", "true");
    its.prompt(ORDER);
    its.stops(json!({}));
    its.w.mark("feat/x", "coordHold", "false");
    its.prompt(ORDER);
    // One that has ended is still in the list for a moment.
    its.is_sent_back(json!({"background_tasks": [{"type": "shell", "status": "completed", "command": "npm test"}]}));
    let its = worker();
    its.prompt("From your lead: do it");
    its.stops(json!({}));
}

/// The coordinator is told at the end of a turn that failed or was stopped anyway.
#[test]
fn nor_is_a_turn_that_ended_otherwise() {
    for how in ["StopFailure", "Interrupt"] {
        let its = lead();
        its.prompt(ORDER);
        its.is_told(how, json!({}));
        assert!(its.turn().ended.is_some());
    }
}

/// That never ends, so nobody waits for it. A wake-up that comes once does.
#[test]
fn a_schedule_doesnt_keep_it_from_being_sent_back() {
    let its = lead();
    its.prompt(ORDER);
    its.stops(json!({"session_crons": cron("/loop", false)}));
    its.prompt(ORDER);
    let again = || json!({"session_crons": cron("look at the build", true)});
    its.is_sent_back(again());
    its.stops(again());
    its.prompt(ITSELF);
    its.stops(json!({"session_crons": cron("look at the build", true), "background_tasks": job()}));
    let waits: Vec<_> = its.turn().waits.into_iter().map(|wait| (wait.r#type.unwrap(), wait.what.unwrap(), wait.once)).collect();
    let wait = |kind: &str, what: &str| (kind.to_owned(), what.to_owned(), false);
    assert_eq!(waits, [wait("shell", "npm test"), wait("cron", "look at the build")]);
}

/// Each time that begins a turn, a handover before it is out of date: then that isn't asked for again.
#[test]
fn nor_does_a_schedule_have_it_hand_over_each_time() {
    let its = lead();
    let (text, again) = ("look at the build", || json!({"session_crons": cron("look at the build", true)}));
    let handed_over = || {
        its.prompt(ORDER);
        its.hands_over();
        its.stops(again());
        its.prompt(text);
    };
    handed_over();
    its.stops(again());
    its.prompt(text);
    assert!(its.turn().due);
    its.stops(again());
    its.prompt(ORDER);
    its.is_sent_back(again()); // but once if it never did
    its.stops(again());

    // Nor is it let go if there is more to say: a new commit, a word of the coordinator, or a wake-up that it had set itself.
    handed_over();
    its.w.commit("feat/x");
    its.is_sent_back(again());
    its.stops(again());
    handed_over();
    its.prompt("From the coordinator: and this");
    assert!(!its.turn().due);
    its.hands_over();
    its.w.commit("feat/x");
    its.is_sent_back(again());
    its.stops(again());
    its.prompt(ORDER);
    its.hands_over();
    its.stops(json!({"session_crons": cron("/loop go on", false)}));
    its.prompt("/loop go on");
    assert!(!its.turn().due);
    its.is_sent_back(json!({}));
}

/// Else a merge could go through that the user has just spoken against.
#[test]
fn what_the_user_wrote_outlives_a_new_session_and_a_broken_file() {
    let its = lead();
    its.prompt(ORDER);
    its.prompt("wait, I want it blue");
    its.starts("startup");
    assert!(its.talks());
    its.prompt(ORDER);
    assert!(!its.talks());
    for broken in [r#"{"version": 1, "user_wr"#, ""] {
        fs::write(&its.file, broken).unwrap();
        its.prompt(ITSELF);
        assert!(its.talks(), "{broken}");
    }
    its.prompt(ORDER);
    assert!(!its.talks());
    // Nor does one that was cleared belong to the coordinator any more.
    its.starts("clear");
    assert!(its.talks() && its.record().turn.is_none());
}

/// All of them have temporary folders, which go with the worktree.
#[test]
fn it_knows_each_conversation_that_it_had() {
    let its = lead();
    let has = |now: &str, before: &[&str]| {
        its.is_told("UserPromptSubmit", json!({"prompt": ORDER, "session_id": now}));
        let record = its.record();
        assert_eq!(
            (record.session.as_deref(), record.sessions_before),
            (Some(now), before.iter().map(|one| one.to_string()).collect())
        );
    };
    has("abc-1", &[]);
    has("abc-1", &[]);
    has("abc-2", &["abc-1"]);
    has("abc-3", &["abc-1", "abc-2"]);
    // It was resumed.
    has("abc-1", &["abc-2", "abc-3"]);
    // Nor are they lost if a mark is there or it begins anew.
    fs::write(format!("{}.unknown.1", its.file.display()), "").unwrap();
    has("abc-4", &["abc-2", "abc-3", "abc-1"]);
    its.starts("clear");
    assert_eq!(its.record().sessions_before.len(), 3);
}

/// As Claude Code gives the hook only the text.
#[test]
fn what_claude_code_types_itself_isnt_the_users() {
    let its = lead();
    its.prompt(ORDER);
    for text in [
        "Your claude.ai usage limit has reset. Continue the task you were working on",
        "Your claude.ai usage is available again",
        "<<autonomous-loop-dynamic>>",
        "<task-notification>x",
        "\n <system-reminder>x",
        "<agent-message from=\"a\">x",
        "Another Claude session sent a message:",
    ] {
        its.is_told("StopFailure", json!({"error": "rate_limit"}));
        its.prompt(text);
        its.is_by(By::Itself, true);
        assert_eq!(its.record().user_wrote, None, "{text}");
    }
    // Nor does it take over a turn that someone else began.
    its.prompt(ORDER);
    its.prompt(ITSELF);
    its.is_by(By::Coordinator, true);
    // What it has scheduled comes back word for word, here longer than what is kept of it, and in letters of any length.
    let text = format!("look at the build {}", "é".repeat(300));
    its.is_sent_back(json!({"session_crons": cron(&text, true)}));
    its.stops(json!({"session_crons": cron(&text, true)}));
    its.prompt(&text);
    its.is_by(By::Itself, true);
    assert_eq!(its.record().user_wrote, None);
    its.prompt("look at the build");
    its.is_by(By::User, false);
}

/// A long prompt counts as pasted, whoever sends it. But only the user types something after it.
#[test]
fn words_after_a_paste_are_the_users() {
    let its = lead();
    let pasted = "\n\n<pasted_content id=\"0bc4\">\nFrom the coordinator: do this\nand that\n</pasted_content id=\"0bc4\">\n";
    its.prompt(pasted);
    its.is_by(By::Coordinator, true);
    assert_eq!(its.record().user_wrote, None);
    its.prompt(&format!("{pasted}\n but wait with the merge"));
    its.is_by(By::User, false);
    assert!(its.talks());
    its.prompt(&format!("{pasted}{pasted}"));
    its.is_by(By::Coordinator, true);
    // Nor do they hide behind one without a tag. What comes by itself can have such tags in it.
    for more in ["the log</pasted_content id=\"9\">", "From the coordinator: this too</pasted_content id=\"9\"> leave it"] {
        its.prompt(&format!("From the coordinator: go on\n<pasted_content id=\"9\">{more}"));
        its.is_by(By::User, false);
    }
    its.prompt(&format!("From the coordinator: go on\n{pasted}"));
    its.is_by(By::Coordinator, true);
    its.prompt("<agent-message from=\"a1\">\n<pasted_content id=\"9\">the log</pasted_content id=\"9\"> is it</agent-message>");
    its.is_by(By::Coordinator, true);
    // Nor do they hide between two of these. What one of them says about such tags is no end of it.
    for more in ["leave it", "<pasted_content id=\"9\">the log</pasted_content id=\"9\">"] {
        its.prompt(&format!("{pasted}{more}{pasted}"));
        its.is_by(By::User, false);
    }
    its.prompt(&pasted.replace("that", "that </pasted_content id=\"9\"> tag"));
    its.is_by(By::Coordinator, true);
    // It can be cut off before its end.
    its.prompt("\n\n<pasted_content id=\"ab12\">\nFrom the coordinator: you are the lead");
    its.is_by(By::Coordinator, true);
    its.is_sent_back(json!({}));
    its.prompt("<pasted_content id=\"1\">\nthe log\n</pasted_content>\nFrom the coordinator: is that you?");
    its.is_by(By::User, false);
    its.prompt("see this: From the coordinator: do it");
    its.is_by(By::User, false);
}

/// In its pane. It goes on with what the coordinator asked for, and the coordinator is told their words.
#[test]
fn an_answer_to_its_question_is_kept() {
    let its = lead();
    its.prompt(ORDER);
    let answers = json!({"Which color?": "green, and wait for me", "Which parts?": ["a", "b"]});
    let notes = json!({"Which color?": {"notes": "a light one"}});
    its.answers(json!({"tool_response": {"answers": answers, "annotations": notes}}));
    let kept = || -> Vec<_> {
        let all = its.record().answers.into_iter();
        all.map(|answer| (answer.question.unwrap(), answer.answer.unwrap(), answer.at.unwrap())).collect()
    };
    let at = its.w.state().now;
    let answer = |question: &str, answer: &str| (question.to_owned(), answer.to_owned(), at);
    let both = [answer("Which color?", "green, and wait for me · a light one"), answer("Which parts?", "a, b")];
    assert_eq!(kept(), both);
    its.is_by(By::Coordinator, true);
    assert_eq!(its.record().user_wrote, None);
    its.answers(json!({"tool_response": "none"}));
    assert_eq!(kept(), both);
    for n in 0..20 {
        its.answers(json!({"tool_response": {"answers": {(format!("{n}?")): n}}}));
    }
    assert_eq!((kept().len(), kept()[0].0.as_str(), kept()[19].1.as_str()), (20, "0?", "19"));
    its.prompt(ORDER);
    assert!(kept().is_empty());
}

#[test]
fn a_worker_owes_it_to_its_lead() {
    let its = worker();
    its.prompt("You are a worker of feat-x: write the tests");
    its.is_by(By::Lead, true);
    its.stops(json!({"background_tasks": job()}));
    its.is_by(By::Lead, true); // it isn't done
    its.prompt(ITSELF);
    its.stops(json!({}));
    assert!(!its.record().owed && !its.talks());
    assert_eq!(its.record().role, Some(Role::Worker));
    its.prompt("leave the old ones");
    its.is_by(By::User, false);
    assert!(its.talks());
    its.prompt("From your lead: go on");
    its.is_by(By::Lead, true);
    assert!(!its.talks());
    let brief = crate::clone().join("skills/heel-kickoff/worker-brief.md");
    its.prompt(&fs::read_to_string(brief).unwrap().replace("<lead>", "feat-x"));
    its.is_by(By::Lead, true);
    // To a lead, nobody writes that but the user.
    let its = lead();
    its.prompt("From your lead: go on");
    its.is_by(By::User, false);
}

/// start-lead.sh sends the brief as soon as herdr says that it's ready.
#[test]
fn a_start_that_is_told_late_forgets_no_prompt() {
    let its = lead();
    its.prompt(ORDER);
    its.starts("startup");
    its.is_by(By::Coordinator, true);
    assert_eq!(its.turn().n, Some(1));
    its.is_sent_back(json!({}));
    its.stops(json!({}));
    its.starts("startup");
    assert!(its.record().turn.is_none() && !its.record().owed && its.record().asked.is_none());
    // Of another process it's forgotten, also of one with the same number, as after a reboot.
    let others: [fn(&mut Record); 2] =
        [|record| record.pid = Some(1), |record| record.pid_began = Some("another time".to_owned())];
    for other in others {
        its.prompt(ORDER);
        its.change(other);
        its.starts("startup");
        assert!(its.record().turn.is_none() && !its.record().owed);
    }
    // Another worker of the same name, after one that has had its turns.
    its.prompt(ORDER);
    its.is_sent_back(json!({}));
    its.stops(json!({}));
    its.change(|record| record.pid = Some(1));
    its.prompt(ORDER);
    its.starts("startup");
    its.is_by(By::Coordinator, true);
    assert_eq!(its.turn().ended, None);
}

/// Else it would be asked again and again. And it doesn't wait there for its turn to write, which never comes.
#[test]
fn nobody_is_sent_back_where_that_cant_be_written_down() {
    let its = lead();
    its.prompt(ORDER);
    let folder = its.file.parent().unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o500)).unwrap();
    // Root may write anywhere.
    if fs::write(folder.join("a"), "").is_err() {
        let begun = Instant::now();
        its.is_told("Stop", json!({}));
        assert!(begun.elapsed().as_millis() < 1500);
        // What is there isn't so any more, and says so.
        assert_eq!(files::notes(&its.file), Notes::Broken);
    }
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
}

/// A merge goes by what the file says, so nothing is dropped in silence.
#[test]
fn what_cant_be_written_down_leaves_nobody_knowing() {
    let its = lead();
    let (file, kept) = (&its.file, its.file.with_extension("kept"));
    let fails = |name: &str, more: Value| {
        its.prompt(ORDER);
        // Nothing takes the place of a folder.
        fs::rename(file, &kept).unwrap();
        fs::create_dir(file).unwrap();
        its.is_told(name, more);
        fs::remove_dir(file).unwrap();
        fs::rename(&kept, file).unwrap();
        files::notes(file)
    };
    for (name, more) in [
        ("UserPromptSubmit", json!({"prompt": "use blue"})),
        ("SessionStart", json!({"source": "clear"})),
        ("PostToolUse", json!({"tool_name": "AskUserQuestion"})),
        ("Stop", json!({})),
        ("StopFailure", json!({"error": "overloaded"})),
        ("Interrupt", json!({})),
        ("SessionEnd", json!({"reason": "prompt_input_exit"})),
    ] {
        assert_eq!(fails(name, more), Notes::Broken, "{name}");
    }
    // That is nothing to go by, unless the user closed it.
    assert!(fails("SessionEnd", json!({"reason": "other"})).record().is_some());
    // From the next turn on it's known again, but for that.
    fails("UserPromptSubmit", json!({"prompt": "use blue"}));
    its.is_told("Stop", json!({}));
    assert!(its.talks() && its.turn().ended.is_some());
}

/// Nor is one that it can't even read, or where it breaks off itself.
#[test]
fn nor_does_anybody_know_what_it_couldnt_read() {
    let its = lead();
    let gets = |input: &str| {
        its.prompt(ORDER);
        let hook = Hook { input: input.to_owned(), ..its.hook(&json!({})) };
        assert_eq!(hook.then(false), Then::Nothing);
        files::notes(&its.file)
    };
    for input in ["", "5", r#"{"hook_event_name": "UserPromptSubmit", "prompt": "do not merge"#] {
        assert_eq!(gets(input), Notes::Broken, "{input}");
    }
    // An emoji that was cut in two is no reason for it.
    let halves =
        r#"{"hook_event_name": "UserPromptSubmit", "prompt": "a\\ud83d \ud83d\ude00 \ude00\ud83d\ud83d\ude00 \"\u00fc\ud83d"}"#;
    assert!(gets(halves).record().is_some_and(|record| !record.owed));
    assert_eq!(read(halves)["prompt"], "a\\ud83d \u{1f600} \u{fffd}\u{fffd}\u{1f600} \"ü\u{fffd}");
    for (begun, broken) in [(true, false), (false, true)] {
        its.prompt(ORDER);
        its.hook(&json!({})).is_lost(begun);
        assert_eq!(files::notes(&its.file) == Notes::Broken, broken);
    }
}

/// review.sh couldn't write to git, and says so: that is no reason for a turn to go on.
#[test]
fn what_both_say_is_one_answer() {
    let its = lead();
    its.prompt(ORDER);
    let review = |says: &str| {
        its.w.write(&format!("heel/state/reviews/{}-11.json", std::process::id()), "{}");
        its.w.state().review_hook = says.to_owned();
    };
    review("{\"systemMessage\": \"one\"}\n{\"systemMessage\": \"two\"}\n");
    let Then::Say(answer) = its.event("Stop", json!({})) else { panic!("it wasn't sent back") };
    assert_eq!((&answer["systemMessage"], &answer["hookSpecificOutput"]["hookEventName"]), (&json!("one\ntwo"), &json!("Stop")));
    assert_eq!(its.event("Stop", json!({})), Then::Say(json!({"systemMessage": "one\ntwo"})));
    its.ended(How::Done);
    // A reviewer without a verdict is asked for it: its turn goes on, whatever else there is.
    review("");
    its.prompt(ORDER);
    review("{\"decision\": \"block\", \"reason\": \"a verdict\"}\n");
    assert_eq!(its.event("Stop", json!({})), Then::Say(json!({"decision": "block", "reason": "a verdict"})));
    assert!(its.turn().ended.is_none() && its.record().asked.is_none());
    // Without a review of this process, that hook isn't run.
    fs::remove_dir_all(its.w.folder().join("heel/state/reviews")).unwrap();
    its.w.write("heel/state/reviews/1-11.json", "{}");
    let runs = || its.w.calls().iter().filter(|call| call.contains("heel-review/hook.sh")).count();
    assert_eq!(runs(), 4);
    its.prompt(ORDER);
    assert_eq!(runs(), 4);
}

/// What it reads was just written by another one of it, or by handover.sh.
#[test]
fn a_file_of_an_older_heel_reads_the_same() {
    let its = lead();
    let old = json!({"version": 1, "agent": "feat-x", "role": "lead", "pid": 7, "pid_began": "x", "session": null, "asked": false, "cut": null,
        "turn": {"n": 4, "by": "coordinator", "began": 1.5, "ended": null, "due": false, "waits": []}, "owed": true, "ordered": 1.5,
        "answers": [], "handover": {"state": "ready", "at": 2, "turn": 3, "commit": ""}, "new": {"a": 1}});
    fs::write(&its.file, old.to_string()).unwrap();
    its.is_sent_back(json!({}));
    its.stops(json!({}));
    let new: Value = serde_json::from_slice(&fs::read(&its.file).unwrap()).unwrap();
    assert_eq!((&new["new"], &new["turn"]["n"], &new["asked"], &new["version"]), (&old["new"], &json!(4), &json!(4), &json!(1)));
    assert!(files::has_hooks(&its.record()));
}

/// Once all of its topic is merged, sweep.sh leaves that alone for as long as this says why.
#[test]
fn what_is_written_down_says_whether_a_lead_is_through() {
    const WORKS: &str = "its lead was in the middle of its work, or waits for a job or a wake-up of its own";
    let its = lead();
    let left = || files::notes(&its.file).left_open("", its.w.state().now).unwrap_or_default();
    assert_eq!(left(), "");
    its.prompt(ORDER);
    assert_eq!(left(), WORKS);
    its.stops(json!({"background_tasks": job()}));
    assert_eq!(left(), WORKS);
    its.prompt(ITSELF);
    its.is_sent_back(json!({}));
    its.stops(json!({}));
    assert_eq!(left(), "its lead has yet to hand over what the coordinator last asked it for");
    its.prompt(ORDER);
    its.hands_over();
    its.stops(json!({}));
    assert!(left().starts_with("its lead handed over as answered at "), "{}", left());
    its.change(|record| record.handover.as_mut().unwrap().state = Some(State::Ready));
    assert_eq!(left(), "");
    // What the user writes then is told beside this.
    its.prompt("one more thing");
    its.stops(json!({}));
    assert!(left().is_empty() && its.talks());
}
