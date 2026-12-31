//! In which pane it starts: herdr types the command there, with Enter, so nothing of the user's may be at that prompt. And which panes
//! are closed for it.

use super::*;

fn has_split(files: &Files, times: usize) -> bool {
    has_called(files, "herdr pane split") == times
}

fn is_gone(files: &Files) -> bool {
    !files.runs(PLAIN)
}

fn set(files: &mut Files, id: &str, more: &Value) {
    files.change("panes", |panes| {
        panes.iter_mut().filter(|pane| pane["pane_id"] == id).for_each(|pane| *pane = and(pane.take(), more.clone()));
    });
}

/// It came back next to that pane, which is still as it was.
#[track_caller]
fn beside(w: &World, said: &str, pane: &str) {
    has(
        said,
        &["web-coord: back, with its conversation", "The pane it had is still open beside it, as something may be typed there"],
    );
    called(w, &["agent start web-coord --kind claude --pane p"]);
    not_called(w, &[&format!("--pane {pane} --timeout"), &format!("pane close {pane}")]);
}

fn starts(w: &World) -> usize {
    w.called("herdr agent start")
}

/// herdr says that many times that it still has the name.
fn name_is_taken(w: &World, times: usize) {
    w.says("start-errors", &"{\"error\":{\"code\":\"agent_name_taken\"}}\n".repeat(times));
}

const NOT_READY: &str =
    "{\"error\":{\"code\":\"agent_start_input_failed\",\"message\":\"wait for the shell prompt and retry\"}}\n";

// --- One that runs is ended only if another one has a place ---

#[test]
fn one_that_ends_by_itself_meanwhile_is_continued_too() {
    let w = plain("idle");
    w.meanwhile(|files| {
        if has_split(files, 1) && files.runs(PLAIN) {
            files.add_line("ended", &PLAIN.to_string());
        }
    });
    let said = passes(&[]);
    has(&said, &["web-coord: back, with its conversation"]);
    lacks(&said, &["didn't end"]);
}

#[test]
fn one_that_doesnt_end_gets_no_other_one() {
    let w = plain("idle");
    w.with("goes-on");
    assert_eq!(leaves(&[]), "web-coord: its Claude didn't end, so no other one was started: look at pane p1");
    assert_eq!(w.files().text("signals").unwrap(), format!("{} {PLAIN}\n", libc::SIGTERM));
    not_called(&w, &["agent start"]);
}

#[test]
fn a_slow_herdr_is_tried_again_and_another_error_is_told() {
    let w = plain("idle");
    w.says("start-errors", "agent_name_taken\nagent_pane_busy\n");
    passes(&[]);
    assert_eq!(starts(&w), 3);
    let w = plain("idle");
    w.says("start-errors", "timeout\n");
    has(&leaves(&[]), &["web-coord: Claude didn't come up ready in pane p1. If it asks something there, answer it"]);
    assert_eq!(starts(&w), 1);
}

#[test]
fn one_whose_first_prompt_didnt_go_through_is_told() {
    let w = plain("idle");
    w.says("prompt-fails", "agent_blocked");
    let said = passes(&[]);
    has(&said, &["web-coord: back", "\nagent_blocked\nheel: web-coord is up, but its first prompt may not have gone through"]);
    called(&w, &["--wait --until working --until blocked --timeout 15000"]);
}

#[test]
fn without_room_for_a_new_pane_it_ends_nothing() {
    let w = plain("idle");
    w.says("split-fails", "1");
    let said = leaves(&[]);
    assert_eq!(said, "web-coord: herdr opened no new pane beside its own, so nothing was changed: is there room for one?");
    untouched(&w);
}

/// To learn from one, nothing waits long. But the one that it starts in is waited for, as another one would open beside it next time.
#[test]
fn a_new_pane_can_come_late() {
    let w = plain("idle");
    w.says("herdr-late", "pane split");
    has(
        &leaves(&[]),
        &["web-coord: herdr took too long to open a new pane beside its own, so nothing was changed. It may still open"],
    );
    untouched(&w);

    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    w.meanwhile(|files| {
        if has_split(files, 1) {
            files.put("herdr-late", "pane split");
        }
    });
    let said = passes(&[]);
    beside(&w, &said, "p1");
}

const LEFT_RUNNING: &str =
    "web-coord: no new pane beside its own is surely free for another Claude, so this one was left as it is";

/// Such as with a prompt that moves, or a machine that is very busy: the second pane would be no better.
#[test]
fn where_a_new_pane_never_rests_nothing_ends() {
    let w = plain("idle");
    w.says("prompt", "a {}");
    let mut looks = 0;
    w.meanwhile(move |files| {
        looks += 1;
        files.put("prompt", if looks % 2 == 0 { "a {}" } else { "b {}" });
    });
    has(&leaves(&[]), &[LEFT_RUNNING]);
    untouched(&w);
}

#[test]
fn nor_where_a_new_pane_gets_the_focus_by_itself() {
    let w = plain("idle");
    w.with("split-focus");
    has(&leaves(&[]), &[LEFT_RUNNING]);
    untouched(&w);
    not_called(&w, &["pane close"]);
}

/// What its shell has started only matters for closing a pane.
#[test]
fn children_that_cant_be_told_stop_no_start() {
    for how in ["no-ps", "children-change"] {
        let w = plain("idle");
        w.with(how);
        let said = passes(&[]);
        has(&said, &["web-coord: back, with its conversation", "stays open, as something may be in it"]);
        called(&w, &["agent start web-coord --kind claude --pane p1"]);
        not_called(&w, &["pane close"]);
    }
}

/// With a prompt that can't be learned, there is a pane for the next one before this one ends.
#[test]
fn an_unknown_prompt_has_its_new_pane_first() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    let said = passes(&[]);
    assert!(has_ended(&w));
    beside(&w, &said, "p1");
    assert_eq!(panes(&w), ["p1", "p2"]);
}

/// Which is closed again if the plain one stays after all.
#[test]
fn a_new_pane_goes_again_if_nothing_ends() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    w.with("goes-on");
    has(&leaves(&[]), &["web-coord: its Claude didn't end, so no other one was started"]);
    assert_eq!((panes(&w), w.called("herdr pane split")), (vec!["p1".to_owned()], 2));
    // It was given something to do while that pane opened.
    let w = plain("idle");
    w.says("prompt", "> {}");
    w.meanwhile(|files| {
        if has_split(files, 2) {
            set(files, "p1", &json!({"agent_status": "working"}));
        }
    });
    has(&leaves(&[]), &["web-coord: it's working, not idle, so it was left alone"]);
    untouched(&w);
    assert_eq!((panes(&w), w.called("herdr pane split")), (vec!["p1".to_owned()], 2));
}

/// As with a slow start of the shell that only then draws its whole prompt. It's nobody's text, as nobody was there.
#[test]
fn a_new_pane_can_draw_its_prompt_again() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    w.says("start-errors", NOT_READY);
    // Once when Claude has ended, and once when the first start was refused.
    w.meanwhile(|files| {
        if has_called(files, "herdr agent start") > 0 {
            files.put("prompt", "web on main > {}");
        } else if is_gone(files) {
            files.put("prompt", "web > {}");
        }
    });
    let said = passes(&[]);
    beside(&w, &said, "p1");
    assert_eq!(starts(&w), 2);
}

/// Who only goes there has typed nothing yet.
#[test]
fn nor_does_the_focus_alone_stop_it() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    w.meanwhile(|files| {
        if is_gone(files) {
            set(files, "p2", &json!({"focused": true}));
        }
    });
    let said = passes(&[]);
    beside(&w, &said, "p1");
}

#[test]
fn but_text_in_it_does() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    w.meanwhile(|files| {
        if is_gone(files) {
            set(files, "p2", &json!({"focused": true, "typed": "rm -r build"}));
        }
    });
    has(&leaves(&[]), &["web-coord: its Claude has ended, and something may be typed in pane p2 too"]);
    assert!(has_ended(&w));
    not_called(&w, &["agent start"]);
}

/// It takes a moment longer where the children change at every look. Someone comes and goes just then.
#[test]
fn nor_does_that_go_unseen_while_its_children_are_told() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    w.with("children-change");
    let mut looks = 0;
    w.meanwhile(move |files| {
        if has_split(files, 2) {
            looks += 1;
            match looks {
                2 => set(files, "p3", &json!({"focused": true, "typed": "ls"})),
                4 => set(files, "p3", &json!({"focused": false})),
                _ => {}
            }
        }
    });
    has(&leaves(&[]), &[LEFT_RUNNING]);
    untouched(&w);
    let typed = w.list("panes").iter().find(|pane| pane["pane_id"] == "p3").unwrap()["typed"].clone();
    assert_eq!(typed, "ls");
}

#[test]
fn a_known_prompt_can_change_too() {
    // The one it had shows the whole prompt at once. As the children change, the first new pane stays, and the next one opens early.
    let w = plain("idle");
    w.says("prompt", "DIR ❯ {}");
    w.says("screen-p1", "web-coord main ❯ ");
    w.with("children-change");
    w.meanwhile(|files| {
        if is_gone(files) {
            files.put("prompt", "DIR main ❯ {}");
        }
    });
    let said = passes(&[]);
    beside(&w, &said, "p1");
    called(&w, &["--pane p3 "]);
}

#[test]
fn a_new_pane_that_isnt_needed_is_told() {
    let w = plain("idle");
    w.with("children-change");
    w.says("start-errors", "agent start timed out\n");
    has(&leaves(&[]), &["didn't come up ready in pane p1", "pane p3, opened for it, stays open, as something may be in it"]);
}

// --- Text of the user's ---

#[test]
fn text_at_a_prompt_is_never_run() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % git push --force origin main:release\n");
    let said = passes(&["--after-restart"]);
    beside(&w, &said, "p1");
}

#[test]
fn nor_what_is_typed_while_it_comes_back() {
    let w = ended();
    // In the moment that it looks twice.
    let mut looks = 0;
    w.meanwhile(move |files| {
        looks += 1;
        if looks == 1 {
            files.put("screen-p1", "me@mac web-coord % rm -r build\n");
        }
    });
    let said = passes(&[]);
    beside(&w, &said, "p1");
}

/// herdr's calls below the one that begins like that. None until then.
fn herdrs_calls(calls: &str, below: &str) -> Option<Vec<String>> {
    let calls = calls.split_once(below)?.1.split_once('\n')?.1.lines();
    Some(calls.filter(|call| call.starts_with("herdr ")).map(str::to_owned).collect())
}

/// Lets something happen behind the first of herdr's calls below that one, in the next world behind the second one, and so on, until it
/// comes behind the last one before the start, where nothing sees it. `happens` prepares the world, with what tells that it's time, and
/// `then` looks at how that `heel resume` ended.
fn at_each_look(below: &'static str, happens: impl Fn(&World, Box<dyn Fn(&Files) -> bool>), then: impl Fn(&Last, &str)) {
    for at in 1.. {
        let w = ended();
        happens(
            &w,
            Box::new(move |files| herdrs_calls(&files.text("calls").unwrap(), below).is_some_and(|calls| calls.len() == at)),
        );
        let (last, said) = heel_resume(&[]);
        let calls = herdrs_calls(&(calls(&w, "").join("\n") + "\n"), below).unwrap();
        if calls.iter().position(|call| call.starts_with("herdr agent start")) == Some(at) {
            assert!(at > 6, "it can't have looked twice: {calls:#?}");
            return;
        }
        assert!(at < calls.len(), "it never started: {said}\n{calls:#?}");
        then(&last, &said);
    }
}

/// How a pane is opened as it couldn't learn how a prompt looks.
const OPENED: &str = "herdr pane close p2\nherdr pane split";

#[test]
fn nor_what_is_typed_between_two_looks() {
    for (prompt, below, pane) in [("% {}", "herdr pane close p2", "p1"), ("> {}", OPENED, "p2")] {
        at_each_look(
            below,
            |w, is_then| {
                w.says("prompt", prompt);
                w.after_each_call(move |files| {
                    if is_then(files) {
                        set(files, pane, &json!({"typed": "rm -r build", "focused": true}));
                    }
                });
            },
            |_, said| has(said, &["something may be typed"]),
        );
    }
}

/// A prompt that draws itself again is waited for. All else is looked at after that wait.
#[test]
fn a_prompt_can_change_between_two_looks() {
    const CHANGED: &str = "web > {}";
    for opens_elsewhere in [false, true] {
        at_each_look(
            OPENED,
            |w, is_then| {
                w.says("prompt", "> {}");
                let file = elsewhere(w, HAS_C2);
                w.after_each_call(move |files| {
                    if is_then(files) {
                        files.put("prompt", CHANGED);
                    }
                });
                w.meanwhile(move |files| {
                    if opens_elsewhere && files.text("prompt").as_deref() == Some(CHANGED) {
                        fs::write(&file, HAS_C1).unwrap();
                    }
                });
            },
            |last, said| {
                if opens_elsewhere {
                    has(said, &["its conversation is open in another session too"]);
                } else {
                    assert_eq!(*last, Last::Ends(0), "{said}");
                }
            },
        );
    }
}

#[test]
fn nor_what_is_typed_to_its_claude_meanwhile() {
    let w = plain("idle");
    // In the moment that it learns how a prompt looks here.
    w.meanwhile(|files| {
        if has_split(files, 1) {
            let line = "────────────────────────";
            files.put("screen-p1", &format!("talk\n{line}\n\x1b[39m❯\u{a0}wait, first\n{line}\n  auto mode on\n"));
        }
    });
    has(&leaves(&[]), &["you typed something there that isn't sent yet"]);
    untouched(&w);
}

#[test]
fn a_prompt_can_look_like_anything() {
    // Text above a status line, and then the same prompt without, at another time and after something that took a while.
    let w = ended();
    w.says("prompt", "DIR on main\n❯ {}\n-- INSERT -- 10:05");
    w.says("screen-p1", "web-coord on main\n❯ make deploy\n-- INSERT -- 09:41\n");
    beside(&w, &passes(&[]), "p1");

    let w = ended();
    w.says("prompt", "DIR on main\n❯ {}\n-- INSERT -- 10:05");
    w.says("screen-p1", "bye\nweb-coord on main took 2h\n❯\n-- INSERT -- 09:41\n\n\n");
    lacks(&passes(&[]), &["still open"]);
    called(&w, &["agent start web-coord --kind claude --pane p1"]);
}

#[test]
fn and_have_something_on_the_right() {
    let w = ended();
    w.says("prompt", "DIR % {}      main 09:41");
    lacks(&passes(&[]), &["still open"]);
    called(&w, &["agent start web-coord --kind claude --pane p1"]);
    let w = ended();
    w.says("prompt", "DIR % {}      main 09:41");
    w.says("screen-p1", "web-coord % ls   main 09:41\n");
    beside(&w, &passes(&[]), "p1");
}

#[test]
fn one_that_is_scrolled_up_is_not_typed_in() {
    let w = ended();
    change(&w, "p1", json!({"scrolled": 5}));
    beside(&w, &passes(&[]), "p1");
}

#[test]
fn nor_one_that_looks_like_a_line_that_goes_on() {
    let w = ended();
    w.says("prompt", "> {}");
    beside(&w, &passes(&[]), "p1");
}

/// A long line, like the one that starts Claude, needs a shell that is ready.
#[test]
fn a_new_pane_gets_the_time_it_needs() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    w.says("start-errors", NOT_READY);
    beside(&w, &passes(&[]), "p1");
    assert_eq!(starts(&w), 2);
}

#[test]
fn nor_is_anything_typed_behind_text_in_that_one() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    name_is_taken(&w, 10);
    w.meanwhile(|files| {
        if has_called(files, "herdr agent start") > 0 {
            set(files, "p2", &json!({"focused": true, "typed": "rm -r build"}));
        }
    });
    has(&leaves(&[]), &["web-coord: something may be typed in pane p2 too, so it wasn't started there"]);
    assert_eq!(starts(&w), 1);
    not_called(&w, &["pane close p1"]);
    assert_eq!(panes(&w), ["p1", "p2"]);
}

#[test]
fn without_room_for_another_one_that_is_said() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    w.says("split-fails", "2"); // the first one is to learn from
    has(&leaves(&[]), &["web-coord: something may be typed in pane p1, and there was no room for another one: make some, then run heel resume web-coord again"]);
    not_called(&w, &["agent start"]);
}

// --- Its chat never opens twice ---

/// What herdr types in the pane it had, to bring it back.
const HERDRS: &str = "heel resume web-coord --back c1";

const IS_TYPED: &str =
    "web-coord: herdr has typed the command that starts it in pane p1, and the shell there hasn't run it yet: if it isn't back in a \
     moment, clear that pane, then run heel resume web-coord again in a terminal";

/// Where it isn't to be seen, but may still come.
const IS_NEW: &str =
    "web-coord: the shell in pane p1 has only just started, and herdr may still bring it back there: if it isn't back in a minute, run \
     heel resume web-coord again in a terminal";

/// Once the pane to start in has opened, that comes up in p1.
fn meanwhile_in_p1(w: &World, more: Value) {
    w.meanwhile(move |files| {
        if has_split(files, 2) {
            set(files, "p1", &more);
        }
    });
}

fn is_back() -> Value {
    let argv = [&["claude"], COMPLETE].concat();
    json!({"agent": "claude", "agent_status": "idle", "pid": PLAIN, "argv": argv})
}

/// After a restart, herdr's own comes up there only now, as the shell takes its time.
#[test]
fn herdrs_own_that_comes_up_late_is_the_only_one() {
    let w = ended();
    w.says("screen-p1", "");
    meanwhile_in_p1(&w, is_back());
    let said = passes(&["--after-restart"]);
    assert_eq!(said, "web-coord: already complete, left alone");
    not_called(&w, &["agent start", "notification show"]);
    assert_eq!(panes(&w), ["p1"]);
}

/// It's typed there before the shell reads it. So the pane counts as one with text of the user's.
#[test]
fn herdrs_own_that_is_only_typed_yet_is_waited_for() {
    let w = ended();
    w.says("screen-p1", HERDRS);
    has(&leaves(&[]), &[IS_TYPED]);
    not_called(&w, &["pane split", "agent start"]);
    let mut looks = 0;
    w.meanwhile(move |files| {
        looks += 1;
        if looks == 10 {
            set(files, "p1", &is_back());
        }
    });
    assert_eq!(passes(&["--after-restart"]), "web-coord: already complete, left alone");
    not_called(&w, &["pane split", "agent start", "notification show"]);
}

/// What the shell says while it starts comes below that, and some draw a prompt before they can read.
#[test]
fn nor_does_it_start_beside_what_the_shell_has_yet_to_read() {
    for command in [HERDRS, "claude --resume c1"] {
        for below in ["Now using node v22.1.0", "me@mac web-coord % ", "Now using node v22.1.0\n\nme@mac web-coord % "] {
            let w = ended();
            w.says("screen-p1", &format!("{command}\n{below}"));
            has(&leaves(&[]), &[IS_TYPED]);
            not_called(&w, &["pane split", "agent start"]);
        }
    }
}

/// It can also clear its screen while it starts, so that nothing is seen of it. After a minute it has surely read it.
#[test]
fn nor_beside_a_new_shell_that_shows_nothing_of_it() {
    for (shows, agent) in each_named(["", "Welcome to zsh\n", "me@mac web-coord % \n"]) {
        let new = || {
            let w = ended();
            change(&w, "p1", json!({"agent": agent}));
            w.says("screen-p1", shows);
            w.says("new-shell", "100");
            w
        };
        // With herdr's setting not to bring any back, it hasn't typed anything.
        for typed in [&[][..], &["--after-restart"]] {
            let w = new();
            w.write(".config/herdr/config.toml", BRINGS_NONE_BACK);
            let began = w.state().now;
            has(&passes(typed), &["web-coord: back, with its conversation"]);
            assert!(w.state().now - began < 5.0, "it has waited");
        }
        let w = new();
        has(&leaves(&[]), &[IS_NEW]);
        not_called(&w, &["pane split", "agent start"]);
        w.without("new-shell");
        has(&passes(&[]), &["web-coord: back, with its conversation"]);
        // Where that can't be told, it doesn't keep it from coming back in its own pane.
        let w = new();
        w.with("no-ps");
        has(&passes(&[]), &["web-coord: back, with its conversation"]);
        // After a restart it waits, until it's there or that minute is over.
        for (comes, said) in
            [(true, "web-coord: already complete, left alone"), (false, "web-coord: back, with its conversation")]
        {
            let w = new();
            let mut looks = 0;
            w.meanwhile(move |files| {
                looks += 1;
                if looks == 10 && comes {
                    set(files, "p1", &is_back());
                } else if looks == 10 {
                    assert!(!has_split(files, 1));
                    files.remove("new-shell");
                }
            });
            has(&passes(&["--after-restart"]), &[said]);
            assert_eq!(w.called("herdr agent start") == 0, comes);
            not_called(&w, &["notification show"]);
        }
    }
}

/// Then it's there a second time, behind the prompt, which can have something on the right. And Claude Code can say the same when it ends.
#[test]
fn what_the_shell_has_read_keeps_no_one_from_coming_back() {
    let prompt = "me@mac web-coord %";
    let ends = "Resume this session with:\nclaude --resume";
    for text in [
        format!("{HERDRS}\n{prompt} {HERDRS}\n{ends} web\n{prompt} \n"),
        format!("{HERDRS}\n{prompt} {HERDRS}      12:03:07\n{ends} web\n{prompt} \n"),
        format!("{HERDRS}\n{prompt} {HERDRS}\n{ends} c1\n{prompt} \n"),
        format!("{prompt} claude\n{ends} c1\n{prompt} \n"),
    ] {
        let w = ended();
        w.says("screen-p1", &text);
        has(&passes(&[]), &["web-coord: back, with its conversation"]);
        assert_eq!(starts(&w), 1);
    }
}

/// Also if that is typed only once the new pane is there.
#[test]
fn nor_does_it_start_beside_what_herdr_has_just_typed() {
    let w = ended();
    w.says("screen-p1", "");
    w.meanwhile(|files| {
        if has_split(files, 2) {
            files.put("screen-p1", HERDRS);
        }
    });
    has(&leaves(&[]), &["web-coord: something has started in pane p1 meanwhile, so it wasn't started beside that"]);
    not_called(&w, &["agent start"]);
    assert_eq!(panes(&w), ["p1"]);
}

#[test]
fn a_chat_that_opens_elsewhere_meanwhile_isnt_opened_again() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    let file = w.folder().join(".claude/sessions/4999.json");
    w.runs(4999, 1, "claude --resume c1");
    w.write(".claude/sessions/4999.json", r#"{"pid": 4999, "sessionId": "c2"}"#);
    w.meanwhile(move |files| {
        if has_split(files, 2) {
            fs::write(&file, r#"{"pid": 4999, "sessionId": "c1"}"#).unwrap();
        }
    });
    has(&leaves(&[]), &["web-coord: its conversation is open in another session too: close that one first"]);
    not_called(&w, &["agent start"]);
    assert_eq!(panes(&w), ["p1"]);
}

/// The process of another session, and what its file says of its conversation.
fn elsewhere(w: &World, says: &str) -> std::path::PathBuf {
    w.runs(4999, 1, "claude");
    w.write(".claude/sessions/4999.json", says);
    w.folder().join(".claude/sessions/4999.json")
}

const HAS_C1: &str = r#"{"pid": 4999, "sessionId": "c1"}"#;
const HAS_C2: &str = r#"{"pid": 4999, "sessionId": "c2"}"#;

/// The pane it had is free, but herdr still has the name for a moment.
#[test]
fn nor_in_the_pane_it_had() {
    let w = ended();
    name_is_taken(&w, 1);
    let file = elsewhere(&w, HAS_C2);
    w.meanwhile(move |files| {
        if has_called(files, "herdr agent start") > 0 {
            fs::write(&file, HAS_C1).unwrap();
        }
    });
    has(&leaves(&[]), &["web-coord: its conversation is open in another session too: close that one first"]);
    assert_eq!(starts(&w), 1);
}

/// herdr's own command can come up there too, in a pane that only had it until then.
#[test]
fn nor_when_herdr_brings_it_back_elsewhere() {
    let w = ended();
    another(&w, "read");
    name_is_taken(&w, 1);
    w.meanwhile(move |files| {
        if has_called(files, "herdr agent start") > 0 {
            files.put("screen-p2", OURS);
        }
    });
    has(&leaves(&[]), &["web-coord: its conversation may be about to open in pane p2 too: if it isn't there in a minute"]);
    assert_eq!(starts(&w), 1);
}

/// The plain one has ended by then, so nothing else would bring it back.
#[test]
fn a_session_that_only_just_writes_what_it_has_is_waited_for() {
    let w = plain("idle");
    name_is_taken(&w, 1);
    let file = elsewhere(&w, HAS_C2);
    let mut looks = 0;
    w.meanwhile(move |files| {
        if has_called(files, "herdr agent start") > 0 {
            looks += 1;
            fs::write(&file, if looks < 12 { "{\"pid\": 49" } else { HAS_C2 }).unwrap();
        }
    });
    has(&passes(&[]), &["web-coord: back, with its conversation"]);
    assert!(has_ended(&w));
    assert_eq!(starts(&w), 2);
}

/// herdr starts nothing in a pane that isn't there.
#[test]
fn a_pane_that_closes_meanwhile_keeps_no_one_from_coming_back() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    w.meanwhile(|files| {
        if has_split(files, 2) {
            files.change("panes", |panes| panes.retain(|pane| pane["pane_id"] != "p1"));
        }
    });
    has(&passes(&[]), &["web-coord: back, with its conversation"]);
    called(&w, &["agent start web-coord --kind claude --pane p2"]);
}

/// But one that herdr can't tell anything of may be only just starting, and what it had comes up there then.
#[test]
fn nor_does_it_start_beside_a_pane_that_herdr_cant_tell_of() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    w.meanwhile(|files| {
        if has_split(files, 2) {
            files.put("no-front", "p1");
        }
    });
    has(&leaves(&[]), &["web-coord: something has started in pane p1 meanwhile, so it wasn't started beside that"]);
    not_called(&w, &["agent start"]);
    assert_eq!(panes(&w), ["p1"]);
}

/// Then the new one is the last one there.
#[test]
fn the_new_pane_stays_if_the_user_has_closed_the_old_one() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    let file = elsewhere(&w, HAS_C2);
    w.meanwhile(move |files| {
        if has_split(files, 2) {
            files.change("panes", |panes| panes.retain(|pane| pane["pane_id"] != "p1"));
            fs::write(&file, HAS_C1).unwrap();
        }
    });
    has(&leaves(&[]), &["web-coord: its conversation is open in another session too: close that one first"]);
    assert_eq!(panes(&w), ["p2"]);
}

/// Once we have ended the plain one there, herdr starts nothing any more. What runs there then is the user's.
#[test]
fn what_the_user_runs_there_keeps_no_one_from_coming_back() {
    let w = plain("idle");
    w.says("prompt", "> {}");
    let mut is_there = false;
    w.meanwhile(move |files| {
        if is_gone(files) && !is_there {
            is_there = true;
            set(files, "p1", &json!({"runs": ""}));
        } else if is_there {
            set(files, "p1", &json!({"runs": "vim notes"}));
        }
    });
    let said = passes(&[]);
    beside(&w, &said, "p1");
}

// --- The pane that shows how an empty prompt looks here ---

/// Some shells suggest the rest of a line, a moment after what is typed.
#[test]
fn the_pane_to_learn_from_closes_again() {
    let w = ended();
    w.meanwhile(|files| {
        files.change("panes", |panes| {
            panes.iter_mut().filter(|pane| pane["typed"] == "x").for_each(|pane| pane["typed"] = json!("xargs rm"));
        });
    });
    lacks(&passes(&[]), &["stays open"]);
    called(&w, &["agent start web-coord --kind claude --pane p1", "pane close p2"]);
    assert_eq!(panes(&w), ["p1"]);
}

/// Someone goes to p2, the pane of that split, before it has settled, and does the first there. The other is what it's like after that.
fn used_as_it_opens(w: &World, split: usize, does: Value, then: Value) {
    let mut looks = 0;
    w.meanwhile(move |files| {
        if has_split(files, split) {
            looks += 1;
            set(files, "p2", &if looks == 1 { and(does.clone(), json!({"focused": true})) } else { then.clone() });
        }
    });
}

const TO_LEARN_FROM: &str =
    "web-coord: pane p2, opened to see how an empty prompt looks here, stays open, as something may be in it";

#[test]
fn the_pane_to_learn_from_stays_if_someone_uses_it() {
    // Without another program too: what is typed there would be gone with it.
    for does in [json!({"runs": "vim notes"}), json!({"typed": "xrm -r build"})] {
        let w = ended();
        used_as_it_opens(&w, 1, does, json!({}));
        let said = passes(&[]);
        has(&said, &[TO_LEARN_FROM]);
        not_called(&w, &["pane close p2"]);
        beside(&w, &said, "p1");
    }
}

/// In the first second, and then somewhere else again: nothing but the focus tells it from a prompt.
#[test]
fn also_if_they_have_left_it_again() {
    let w = ended();
    used_as_it_opens(&w, 1, json!({"typed": "rm -rf build"}), json!({"focused": false}));
    let said = passes(&[]);
    has(&said, &[TO_LEARN_FROM]);
    not_called(&w, &["pane close p2"]);
    let typed = w.list("panes").iter().find(|pane| pane["pane_id"] == "p2").unwrap()["typed"].clone();
    assert_eq!(typed, "rm -rf buildx");
    beside(&w, &said, "p1");
}

#[test]
fn nor_is_anything_typed_behind_text_in_one_they_have_left() {
    // A prompt that can't be learned, so what the new pane shows is all there is to go by.
    let w = ended();
    w.says("prompt", "> {}");
    used_as_it_opens(&w, 2, json!({"typed": "rm -rf build"}), json!({"focused": false}));
    has(&leaves(&[]), &["something may be typed in pane p2 too, so it wasn't started there"]);
    not_called(&w, &["agent start"]);
}

#[test]
fn nor_is_anything_typed_behind_text_from_before_it_settled() {
    let w = ended();
    w.says("screen-p1", "me@mac web-coord % make deploy\n");
    used_as_it_opens(&w, 2, json!({"typed": "rm -rf build"}), json!({}));
    has(&leaves(&[]), &["something may be typed in pane p2 too, so it wasn't started there"]);
    not_called(&w, &["agent start", "pane close p1"]);
    assert_eq!(calls(&w, "herdr pane close").len(), 1, "the one to learn from");
}

/// Some prompts start something of their own, which is there from the beginning. What comes later can be the user's.
#[test]
fn a_job_in_the_pane_to_learn_from_keeps_it_open() {
    let w = ended();
    w.says("children", "4700\n");
    lacks(&passes(&[]), &["stays open"]);
    called(&w, &["pane close p2"]);
    let w = ended();
    w.says("children", "4700\n");
    w.meanwhile(|files| {
        if has_called(files, "herdr pane send-text p2") > 0 {
            files.put("children", "4700\n4711\n");
        }
    });
    has(&passes(&[]), &[TO_LEARN_FROM]);
    not_called(&w, &["pane close p2"]);
}

/// As in a container. What runs is only in /proc then.
#[test]
fn without_ps_it_comes_back_too() {
    let there = |w: &World, process: u32, below: u32| {
        let text = format!("Name:\tzsh (a) b\nState:\tS\nPid:\t{process}\nPPid:\t{below}\n");
        w.write(&format!("proc/{process}/status"), &text);
    };
    let small = || {
        let w = plain("idle");
        w.with("no-ps");
        w.write("proc/self/status", "");
        there(&w, 100, 1);
        // One that was killed with this conversation leaves its file behind.
        w.write(".claude/sessions/4999.json", &json!({"pid": 4999, "sessionId": "c1"}).to_string());
        w
    };
    let w = small();
    let said = passes(&[]);
    assert!(has_ended(&w));
    has(&said, &["web-coord: back, with its conversation"]);
    lacks(&said, &["stays open", "ps: "]);
    called(&w, &["agent start web-coord --kind claude --pane p1", "pane close p2"]);
    // And a job is seen there as well.
    let w = small();
    let job = w.folder().join("proc/4711");
    w.meanwhile(move |files| {
        if has_called(files, "herdr pane send-text p2") > 0 && !job.exists() {
            fs::create_dir(&job).unwrap();
            fs::write(job.join("status"), "Name:\tsleep\nState:\tS\nPid:\t4711\nPPid:\t100\n").unwrap();
        }
    });
    has(&passes(&[]), &[TO_LEARN_FROM]);
    not_called(&w, &["pane close p2"]);
}

// --- Where herdr keeps the name ---

/// A general session without a conversation. herdr leaves the name on the pane where its own claude --resume found none, for as long as
/// that is there.
fn stuck() -> World {
    let w = herdr();
    let folder = space(&w, "w1", "web-general");
    pane(&w, "w1", "w1", &folder, had("c9"));
    w.list("agents").push(json!({"workspace_id": "w1", "pane_id": "w1", "name": "web-general", "agent_status": "unknown"}));
    herdrs_own(&w, &["claude --resume c9"], "claude --resume c9", "No conversation found with session ID: c9");
    name_is_taken(&w, 10);
    w
}

/// That it was typed there, and what it said, below the first lines. The first one is the same command, if the shell was still
/// starting when it was typed.
fn herdrs_own(w: &World, first: &[&str], typed: &str, answer: &str) {
    let prompt = "me@mac web-general %";
    w.says("screen-w1", &format!("{}\n{prompt} {typed}\n{answer}\n{prompt} \n", first.join("\n")));
}

#[track_caller]
fn gives_the_name_back(w: &World) {
    has(&passes(&["--after-restart"]), &["web-general: started with a new conversation"]);
    called(w, &["pane close w1", "agent start web-general --kind claude --pane p2"]);
    assert_eq!(panes(w), ["p2"]);
}

/// That pane isn't closed, nor is a second one left there, and it says so.
#[track_caller]
fn stays(w: &World) {
    let said = leaves(&["web-general", "--fresh"]);
    has(
        &said,
        &[
            "web-general: herdr still has its name on pane w1",
            "so it's still open: close it, then run heel resume web-general --fresh again",
        ],
    );
    not_called(w, &["pane close w1"]);
    assert_eq!(panes(w), ["w1"]);
}

#[test]
fn a_pane_with_only_herdrs_own_in_it_gives_the_name_back() {
    let w = stuck();
    gives_the_name_back(&w);
}

/// As when Claude Code has deleted it, after 30 days: then it isn't there for our own command either.
#[test]
fn so_does_one_where_ours_found_no_conversation() {
    let w = stuck();
    let answer = leaves(&["web-general", "--back", "c9"]);
    herdrs_own(&w, &["heel resume web-general --back c9"], "heel resume web-general --back c9", &answer);
    gives_the_name_back(&w);
}

/// The user has closed that other session then, as ours has told them.
#[test]
fn and_one_where_ours_found_it_open_elsewhere() {
    let w = stuck();
    let folder = w.tree("web-general");
    chat(&w, "c9", &folder, &["web-general"]);
    let file = elsewhere(&w, r#"{"pid": 4999, "sessionId": "c9"}"#);
    let answer = leaves(&["web-general", "--back", "c9"]);
    has(&answer, &["heel: web-general: its conversation is open in another session too"]);
    fs::remove_file(file).unwrap();
    herdrs_own(&w, &["heel resume web-general --back c9"], "heel resume web-general --back c9", &answer);
    has(&passes(&["web-general"]), &["web-general: back, with its conversation"]);
    called(&w, &["pane close w1", "agent start web-general --kind claude --pane p2"]);
    assert_eq!(panes(&w), ["p2"]);
}

/// The same with the pane that ours has named, which can be gone by then.
#[test]
fn and_one_where_ours_found_it_in_another_pane() {
    for (what, why, more) in [
        ("another program", "its conversation may be about to open in pane w7:p3 too", ""),
        ("claude", "its conversation is open in pane w7:p3 too", ""),
        ("claude", "its conversation is open in pane w7:p3 too", ", or not"),
    ] {
        let w = stuck();
        let folder = w.tree("web-general");
        chat(&w, "c9", &folder, &["web-general"]);
        let other = space(&w, "w7", "fix/x");
        pane(&w, "w7:p3", "w7", &other, had("c9"));
        now_has(&w, "w7:p3", what);
        let answer = leaves(&["web-general", "--back", "c9"]);
        has(&answer, &[&format!("heel: web-general: {why}")]);
        w.list("panes").retain(|one| one["pane_id"] != "w7:p3");
        herdrs_own(&w, &["heel resume web-general --back c9"], "heel resume web-general --back c9", &(answer + more));
        if more.is_empty() {
            has(&passes(&["web-general"]), &["web-general: back, with its conversation"]);
            assert_eq!(panes(&w), ["p2"], "{what}");
        } else {
            leaves(&["web-general"]);
            assert_eq!(panes(&w), ["w1"], "that isn't ours");
        }
    }
}

/// The focus goes to the new pane when the old one closes, without anyone having typed there.
#[test]
fn also_when_the_user_looks_at_it_and_the_prompt_isnt_known() {
    let w = stuck();
    w.says("prompt", "> {}");
    change(&w, "w1", json!({"focused": true}));
    gives_the_name_back(&w);
}

/// The focus goes there by itself when the old one closes, so who then types and leaves can't be told from the shell.
#[test]
fn text_in_the_new_one_stops_it_also_after_the_old_pane_has_closed() {
    let w = stuck();
    w.says("prompt", "> {}");
    change(&w, "w1", json!({"focused": true}));
    name_is_taken(&w, 11);
    w.meanwhile(|files| {
        if has_called(files, "herdr pane close w1") > 0 {
            set(files, "p2", &json!({"focused": false, "typed": "ls"}));
        }
    });
    has(&leaves(&["web-general", "--fresh"]), &["something may be typed in pane p2 too"]);
    called(&w, &["pane close w1"]);
    assert_eq!(starts(&w), 11);
}

/// herdr may still say so then. Without the new pane, there would be none left.
#[test]
fn where_the_name_is_lost_the_new_pane_stays() {
    let w = stuck();
    name_is_taken(&w, 30);
    let said = leaves(&["web-general", "--fresh"]);
    has(
        &said,
        &[
            "herdr still has its name, although the pane with it is closed",
            "Pane p2 is open for it: run heel resume web-general --fresh again",
        ],
    );
    called(&w, &["pane close w1"]);
    assert_eq!(panes(&w), ["p2"]);
}

/// Nor if its conversation opens elsewhere at that moment.
#[test]
fn the_new_pane_stays_too_where_the_conversation_is_open_by_then() {
    for (says, why) in [
        (r#"{"pid": 4999, "sessionId": "c5"}"#, "its conversation is open in another session too"),
        ("{\"pid\": 49", "it can't be read which conversation it has open"),
    ] {
        let w = stuck();
        name_is_taken(&w, 11);
        let folder = w.tree("web-general");
        chat(&w, "c5", &folder, &["web-general"]);
        let file = elsewhere(&w, HAS_C2);
        w.meanwhile(move |files| {
            if has_called(files, "herdr pane close w1") > 0 {
                fs::write(&file, says).unwrap();
            }
        });
        has(&leaves(&["web-general"]), &[why]);
        called(&w, &["pane close w1"]);
        assert_eq!(starts(&w), 11);
        assert_eq!(panes(&w), ["p2"]);
    }
}

/// Every new shell says something first, as a Mac's own bash does.
const GREETING: [&str; 3] = ["", "The default interactive shell is now zsh.", "For more details, please visit HT208050."];

fn greeted(first: &[&str]) -> World {
    let w = stuck();
    w.says("prompt", &format!("{}\nme@mac DIR % {{}}", GREETING.join("\n")));
    herdrs_own(&w, first, "claude --resume c9", "No conversation found with session ID: c9");
    w
}

#[test]
fn what_the_shell_says_first_keeps_no_pane() {
    gives_the_name_back(&greeted(&GREETING));
}

#[test]
fn other_text_in_that_place_does() {
    stays(&greeted(&[GREETING[0], GREETING[1], "call them back"]));
}

#[test]
fn as_does_more_than_that() {
    stays(&greeted(&[GREETING[0], GREETING[1], GREETING[2], "call them back"]));
}

#[test]
fn anything_else_in_it_keeps_a_pane() {
    let w = stuck();
    herdrs_own(
        &w,
        &["me@mac web-general % cat notes", "call them back", "claude --resume c9"],
        "claude --resume c9",
        "No conversation found with session ID: c9",
    );
    stays(&w);
    // What is above what is shown.
    let w = stuck();
    change(&w, "w1", json!({"scrollback": 3}));
    stays(&w);
    // A shell that isn't there.
    let w = stuck();
    change(&w, "w1", json!({"shell": 99_999_999}));
    stays(&w);
    // herdr only says what is in front, so a job in the background or a stopped one doesn't show there.
    let w = stuck();
    w.meanwhile(|files| {
        // The shell of the new pane is the same here, so it only shows once that one is gone.
        let is_there = has_called(files, "herdr agent start") > 0;
        files.put("children", if is_there { "4711\n" } else { "" });
    });
    stays(&w);
}

/// Some prompts have helpers that each shell has from its start: a program, or a copy of the shell itself, as with Pure.
#[test]
fn what_every_shell_starts_by_itself_doesnt() {
    let with = |later: &'static str| {
        let w = stuck();
        for (process, words) in [
            (4711, "/bin/gitstatusd -s -1"),
            (4712, "-zsh"),
            (4713, "-zsh"),
            (4714, "make deploy"),
            (4715, "/bin/gitstatusd -s 1"),
        ] {
            w.runs(process, 100, words);
        }
        w.meanwhile(move |files| {
            let is_there = has_called(files, "herdr agent start") > 0;
            files.put("children", if is_there { later } else { "4711\n4712\n" });
        });
        w
    };
    gives_the_name_back(&with("4711\n4712\n"));
    gives_the_name_back(&with("4712\n"));
    // What came later can be the user's: another one, another copy of the shell, or one that can't be told.
    for later in ["4711\n4712\n4714\n", "4711\n4712\n4713\n", "4715\n4712\n", "4711\n4712\n4716\n"] {
        stays(&with(later));
    }
}

#[test]
fn a_pane_with_a_conversation_is_never_closed() {
    let w = ended();
    name_is_taken(&w, 4);
    has(&passes(&[]), &["web-coord: back, with its conversation"]);
    called(&w, &["--pane p1 "]);
    not_called(&w, &["pane close p1"]);
}

/// Its Claude has ended by then, so that has to be said, and what is there to do.
#[test]
fn a_name_that_herdr_keeps_is_said_so() {
    let w = plain("idle");
    w.says("screen-p1", "143 me@mac web-coord %\n");
    name_is_taken(&w, 10);
    let said = leaves(&[]);
    assert!(has_ended(&w));
    lacks(&said, &["left alone"]);
    has(
        &said,
        &[
            "web-coord: its Claude has ended, and herdr still has its name on pane p1, so it couldn't be started",
            "close it, then run heel resume web-coord again",
        ],
    );
    not_called(&w, &["pane close p1"]);
    assert_eq!(panes(&w), ["p1"]);
}
