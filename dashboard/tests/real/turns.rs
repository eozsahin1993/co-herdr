//! What hook.sh writes down about the turns of a lead or a worker, as a process among others: one that is ended, that has to wait for
//! another one, or whose disk is full. What it writes and who is sent back is in dashboard/src/hook/tests/turns.rs, and the file itself
//! in dashboard/src/ask/turns.rs.

use crate::check::{Check, Started};
use crate::lead::{told, Lead, HOOK};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A command of that name that says so in a file, and then never answers.
fn hangs(c: &Check, name: &str) {
    c.script(name, &format!("#!/bin/sh\n: >'{}'\nexec sleep 30\n", c.at("hangs")));
}

fn how(lead: &Lead) -> Value {
    lead.notes()["turn"]["how"].clone()
}

#[test]
fn a_turn_is_written_down_where_only_its_owner_and_no_git_sees_it() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    let kept = |lead: &Lead| {
        let (notes, turn) = (lead.notes(), lead.notes()["turn"].clone());
        json!([notes["version"], notes["agent"], notes["role"], turn["n"], turn["by"], turn["ended"], notes["owed"]])
    };
    assert_eq!(kept(&lead), json!([1, "feat-x", "lead", 1, "coordinator", null, true]));
    assert_eq!(fs::metadata(&lead.file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(c.asks(["git", "-C", &lead.tree.to_string_lossy(), "status", "--porcelain"]), "");
    let (event, text) = told(&lead.stops("The tests run."));
    assert!(event == "Stop" && text.contains(&format!("{} ready", c.at("heel/skills/heel-watch/handover.sh"))), "{text}");
    c.passes(["git", "worktree", "remove", &lead.tree.to_string_lossy()]);
    assert!(!c.has_file(&lead.file), "it's still there");
}

/// A lead of this repo runs these tests, and has a file of its own.
#[test]
fn without_a_file_or_with_one_from_elsewhere_it_writes_nothing() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    let kept = c.text(&lead.file);
    let stop = json!({"hook_event_name": "Stop"}).to_string();
    c.with(&stop, HOOK);
    assert_eq!(c.out(), "");
    c.set("HEEL_ONLY_IN", c.at("only"));
    assert_eq!(lead.gets(&stop), "");
    assert_eq!(c.text(&lead.file), kept);
}

/// A turn that can't be written down isn't dropped in silence: a merge goes by what the file says.
#[test]
fn what_cant_be_written_down_leaves_nobody_knowing() {
    let c = Check::new();
    let lead = c.lead("idle");
    // On a disk that has room for a new name, but for nothing in it.
    let full = |event: Value| {
        lead.runs(&event.to_string(), &["bash", "-c", r#"trap "" XFSZ; ulimit -f 0; exec "$0""#, &c.at(&format!("heel/{HOOK}"))]);
    };
    lead.is_asked();
    lead.stops("Done.");
    assert_eq!(lead.talks(), "");
    let kept = c.text(&lead.file);
    let lock = lead.is_locked();
    c.set("TURN_LOCK", "1");
    lead.is_told("use blue");
    c.unset("TURN_LOCK");
    assert!(lead.talks().contains("nobody knows whether the user wrote to feat-x, "), "{}", lead.talks());
    // What is there is left alone, as whoever has the lock may be about to write.
    assert_eq!(c.text(&lead.file), kept);
    drop(lock);
    // From the next turn on it's known again, but for that.
    lead.stops("Blue.");
    assert!(lead.is_known() && lead.talks().contains("the user wrote to it at "), "{}", lead.talks());
    assert_eq!((how(&lead), &lead.notes()["turn"]["said"]), (json!("done"), &json!("Blue.")));
    lead.is_asked();
    assert_eq!((lead.talks().as_str(), lead.marks().len()), ("", 0));
    full(json!({"hook_event_name": "UserPromptSubmit", "prompt": "use red"}));
    assert!(!lead.is_known());
    // A change that fails takes no mark away.
    lead.is_asked();
    assert!(lead.is_known());
    lead.mark();
    full(json!({"hook_event_name": "UserPromptSubmit", "prompt": "From the coordinator: go on"}));
    assert!(!lead.is_known());
    // The end of a session is nothing to go by, unless the user closed it.
    lead.is_asked();
    lead.stops("Done.");
    full(json!({"hook_event_name": "SessionEnd", "reason": "other"}));
    assert!(lead.is_known());
    full(json!({"hook_event_name": "SessionEnd", "reason": "prompt_input_exit"}));
    assert!(!lead.is_known());
}

/// What the user wrote is in the file, but its hook was killed before the older mark was gone.
#[test]
fn a_mark_that_was_left_there_takes_no_later_word_away() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    lead.mark();
    let (mark, then) = (lead.marks().remove(0), SystemTime::now() - Duration::from_secs(5));
    let began = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
    lead.is_told("wait, not yet");
    assert!(lead.is_known());
    File::create(&mark).unwrap().set_modified(then).unwrap();
    assert!(!lead.is_known());
    lead.stops("All done.");
    assert!(lead.is_known() && lead.notes()["user_wrote"].as_f64().unwrap() >= began - 0.1, "{}", lead.notes());
}

/// That counts from then on, and not from when its file was last written.
#[test]
fn nor_what_a_worker_couldnt_write_down() {
    let c = Check::new();
    let lead = c.lead("idle");
    let worker = lead.worker("feat-x-tests");
    worker.is_told("From your lead: write the tests");
    assert_eq!(worker.stops("Written."), "");
    assert_eq!(worker.notes()["role"], "worker");
    File::options()
        .append(true)
        .open(&worker.file)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_577_836_800))
        .unwrap();
    lead.is_told("From the coordinator: go on");
    assert_eq!(lead.talks(), "");
    let mut notes = lead.notes();
    notes["ordered"] = json!(notes["ordered"].as_f64().unwrap() - 60.0);
    c.write(&lead.file, notes.to_string());
    assert_eq!(lead.talks(), "");
    worker.mark();
    assert!(lead.talks().contains("nobody knows whether the user wrote to feat-x-tests, "), "{}", lead.talks());
}

/// Claude Code ends a hook after 20 seconds, and then nothing would say that its turn is missing.
#[test]
fn it_waits_only_once() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    let _lock = lead.is_locked();
    c.set("TURN_LOCK", "5");
    let began = Instant::now();
    // It has yet to hand over, so both that it was asked to and its turn are to be written down.
    assert_eq!(lead.stops("All done."), "");
    assert!(!lead.is_known());
    assert!(began.elapsed() < Duration::from_secs(10), "it waited more than once");
}

#[test]
fn nothing_ends_it_halfway() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_told("hello");
    // The review's hook asks herdr, so it's known then that this one has begun.
    hangs(&c, "herdr");
    c.set("HERDR_PANE_ID", "w1");
    let stop = json!({"hook_event_name": "Stop", "last_assistant_message": "Done.", "background_tasks": []});
    // Twice in a row: the second time as it waits for its turn to write, or right away.
    let twice = |pause: u64| {
        move |hook: &Started| {
            hook.is_ended(true);
            thread::sleep(Duration::from_millis(pause));
            hook.is_ended(true);
        }
    };
    let lock = lead.is_locked();
    lead.a_review("", "w1");
    lead.is_ended_at("hangs", &stop, &["TURN_LOCK=2"], twice(700));
    c.remove("hangs");
    assert!(!lead.is_known());
    drop(lock);
    lead.is_told("hello");
    assert!(lead.is_known());
    lead.a_review("", "w1");
    lead.is_ended_at("hangs", &stop, &[], twice(0));
    c.remove("hangs");
    assert!(lead.is_known() && how(&lead) == "done", "{}", lead.notes());
    let mut left: Vec<PathBuf> = fs::read_dir(lead.turns()).unwrap().map(|file| file.unwrap().path()).collect();
    left.sort();
    assert_eq!(left, [lead.turns().join(".lock"), PathBuf::from(&lead.file)]);
}

/// Both the review's hook and what tells herdr how to start it again ask herdr.
#[test]
fn a_herdr_that_doesnt_answer_keeps_no_hook_going() {
    let c = Check::new();
    let lead = c.lead("idle");
    hangs(&c, "herdr");
    c.set("HERDR_PANE_ID", "w1");
    let stop =
        json!({"hook_event_name": "Stop", "session_id": "abc-1", "last_assistant_message": "Done.", "background_tasks": []});
    let began = Instant::now();
    for reviews in [true, false] {
        lead.is_told("hello");
        let mut also = vec![];
        if reviews {
            lead.a_review("", "w1");
        } else {
            c.write(lead.file.replace(".json", ".settings.json"), "{}");
            also.push(r#"TURN_START=["claude", "--resume", "<conversation>"]"#);
        }
        lead.is_ended_at("hangs", &stop, &also, |hook| hook.is_ended(reviews));
        c.remove("hangs");
        assert_eq!(how(&lead), "done", "{reviews}");
        if reviews {
            fs::read_dir(c.at("home/.config/heel/state/reviews"))
                .unwrap()
                .for_each(|file| fs::remove_file(file.unwrap().path()).unwrap());
        }
    }
    assert!(began.elapsed() < Duration::from_secs(25), "it went on for {:?}", began.elapsed());
}

/// What the user wrote isn't lost either if the session ends while hook.sh still looks for the program.
#[test]
fn nothing_ends_it_before_the_program_runs() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    let git = c.asks("sh -c 'command -v git'");
    c.script("git", &format!("#!/bin/sh\n: >'{}'\nsleep 0.5\nexec '{git}' \"$@\"\n", c.at("looks")));
    let prompt = json!({"hook_event_name": "UserPromptSubmit", "prompt": "use blue"});
    lead.is_ended_at("looks", &prompt, &[], |hook| hook.is_ended(true));
    c.remove("looks");
    let notes = lead.notes();
    assert!(
        lead.is_known() && notes["turn"]["by"] == "user" && notes["user_wrote"].as_f64() > notes["ordered"].as_f64(),
        "{notes}"
    );
}

/// It handed over in the very turn whose beginning was lost.
#[test]
fn a_handover_after_a_lost_prompt_counts() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    lead.stops("All done.");
    lead.mark();
    lead.runs("", &["heel", "handover", "answered"]);
    assert!(lead.is_known());
    lead.stops("Here is the list.");
    c.passes("heel wait-agent feat-x");
    c.has("feat-x answered");
    c.lacks("doesn't count");
    c.has("the user wrote to it at ");
    // Not for the next one.
    lead.is_told("and in blue?");
    lead.stops("Blue.");
    c.passes("heel wait-agent feat-x");
    c.has("feat-x settled");
    c.has("it had handed over at ");
}

/// Nor flock. What was in shell needed one of them for the lock.
#[test]
fn it_needs_no_perl() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    fs::create_dir(c.at("few")).unwrap();
    let all = "bash env jq git mkdir mktemp mv rm ln cat stat ps readlink dirname basename cksum cut sed tr sleep date";
    for name in all.split(' ') {
        symlink(c.asks(["sh", "-c", r#"command -v "$0""#, name]), Path::new(&c.at("few")).join(name)).unwrap();
    }
    c.set("PATH", c.at("few"));
    lead.is_told("use blue");
    assert!(lead.is_known() && lead.notes()["turn"]["by"] == "user", "{}", lead.notes());
}

#[test]
fn several_at_once_lose_nothing() {
    let c = Check::new();
    let lead = c.lead("idle");
    lead.is_asked();
    let prompts = ["one", "two", "three", "four"]
        .map(|text| lead.starts(&json!({"hook_event_name": "UserPromptSubmit", "prompt": text}).to_string(), &[HOOK]));
    let handover = lead.starts("", &["heel", "handover", "answered"]);
    assert!(prompts.into_iter().chain([handover]).all(|one| one.ends() == 0), "{}", c.out());
    let notes = lead.notes();
    assert_eq!((&notes["version"], &notes["handover"]["state"], &notes["turn"]["n"]), (&json!(1), &json!("answered"), &json!(1)));
    assert!(notes["user_wrote"].is_number(), "{notes}");
}

/// The one hook: what the heel-review skill's says about a reviewer comes first, and that turn goes on.
#[test]
fn a_reviewer_without_a_verdict_is_asked_for_it() {
    let c = Check::new();
    let lead = c.lead("idle");
    let worker = lead.worker("feat-x-review");
    worker.event("SessionStart", json!({"source": "startup"}));
    worker.is_told("From your lead: review it");
    c.set("HERDR_PANE_ID", "w2");
    let file = worker.a_review("w2", "w1");
    let id = Path::new(&file).file_stem().unwrap().to_string_lossy().into_owned();
    c.write("chat.jsonl", format!("Review {id}:\n"));
    let more = json!({"last_assistant_message": "Fine.", "background_tasks": [], "transcript_path": c.at("chat.jsonl")});
    let answer: Value = serde_json::from_str(&worker.event("Stop", more)).expect("it's told something");
    assert!(answer["decision"] == "block" && answer["reason"].as_str().unwrap().contains("verdict"), "{answer}");
    assert_eq!(worker.notes()["turn"]["ended"], Value::Null);
}
