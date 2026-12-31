//! After a restart of herdr: by its plugin, and by the command that the session's own hook has told it.

use super::*;
use crate::ask::lock;
use crate::resume::come_back;
use crate::resume::data::{takes_mark, Turn};
use crate::resume::logic::Session;
use crate::time::now;
use std::os::unix::fs::symlink;
use std::process::Command;

/// As its plugin runs it. herdr says the pane with the focus then, which is the coordinator's here.
#[track_caller]
fn after_restart(w: &World) -> String {
    w.state().sets.insert("HERDR_PANE_ID", "p1".to_owned());
    passes(&["--after-restart"])
}

#[test]
fn each_comes_back_by_itself() {
    let w = plain("idle");
    let said = after_restart(&w);
    assert!(has_ended(&w));
    has(&said, &["web-coord: back, with its conversation, as web on the phone"]);
    assert!(w.state().forgot.contains(&"HERDR_PANE_ID".to_owned()));
    assert_eq!(fs::read_dir(crate::state()).unwrap().count(), 0);
}

#[test]
fn only_a_clear_on_or_no_line_brings_it_back_by_itself() {
    let w = plain("idle");
    for value in ["no", "Off", "maybe", "off for now"] {
        w.settings(&format!("- Resume: {value}"));
        forgets_calls(&w);
        let why = format!(
            "left as it is, as Resume is neither on nor off in its settings, but: {value}. To bring it back: heel resume"
        );
        has(&after_restart(&w), &[&format!("web-coord: {why}")]);
        called(&w, &[&format!("notification show web-coord isn't back yet --body {why}")]);
        untouched(&w);
    }
    // One that can't be read isn't taken for on either.
    cant_read(&w, "heel/projects/app.md", true);
    has(&after_restart(&w), &["left as it is, as Resume can't be read in its settings"]);
    untouched(&w);
    cant_read(&w, "heel/projects/app.md", false);
    w.settings("- Resume: on");
    has(&after_restart(&w), &["web-coord: back"]);
    assert!(has_ended(&w));
}

/// So what is set for all projects counts, or else that it comes back.
#[test]
fn a_line_for_it_without_a_value_is_as_if_it_werent_there() {
    for (own, all, is_off) in [
        ("- Resume:", "- Resume: off", true),
        ("- Resume:\n- Resume: off", "", true),
        ("- Resume:", "- Resume:", false),
        ("- Resume: ", "", false),
    ] {
        let w = plain("idle");
        w.settings(own);
        w.write("heel/settings.md", &format!("{all}\n"));
        let said = after_restart(&w);
        assert_eq!(said == "web-coord: left as it is, as Resume is off in its settings", is_off, "{own}, {all}: {said}");
        assert_eq!(has_ended(&w), !is_off, "{own}, {all}: {said}");
    }
}

#[test]
fn with_resume_off_the_project_is_left_alone() {
    let w = plain("idle");
    w.settings("- Resume: off");
    assert_eq!(after_restart(&w), "web-coord: left as it is, as Resume is off in its settings");
    untouched(&w);
    not_called(&w, &["notification show"]);
    // Typed, it still does it.
    passes(&[]);
    assert!(has_ended(&w));
}

/// Without a repo, other panes there can be in other projects.
#[test]
fn without_a_repo_the_settings_of_its_own_folder_count() {
    let w = herdr();
    w.list("workspaces").push(json!({"workspace_id": "w1", "label": "desk-coord"}));
    for (id, name, more) in [("p1", "other", json!({"label": "notes"})), ("p2", "desk", had("c1"))] {
        let folder = w.folder().join(name).to_str().unwrap().to_owned();
        fs::create_dir(&folder).unwrap();
        pane(&w, id, "w1", &folder, more);
        chat(&w, "c1", &folder, &["desk"]);
    }
    fs::remove_dir_all(w.folder().join(chats(w.folder().join("other").to_str().unwrap()))).unwrap();
    w.write("heel/projects/desk.md", "- Resume: off\n");
    has(&after_restart(&w), &["desk-coord: left as it is, as Resume is off"]);
    not_called(&w, &["agent start"]);
    w.write("heel/projects/desk.md", "- Resume: on\n");
    w.write("heel/projects/other.md", "- Resume: off\n");
    has(&after_restart(&w), &["desk-coord: back, with its conversation"]);
}

#[test]
fn one_that_the_user_ended_stays_ended() {
    let w = ended();
    w.list("panes")[0].as_object_mut().unwrap().remove("agent_session");
    assert_eq!(after_restart(&w), "web-coord: left as it is, as it had ended before");
    not_called(&w, &["agent start", "notification show"]);
    has(&passes(&[]), &["web-coord: back"]);
}

/// Another conversation, in a pane beside it, says nothing of it.
#[test]
fn only_its_own_conversation_shows_that_it_ran() {
    let w = ended();
    chat(&w, "c1", &w.tree("web-coord"), &["something else"]);
    has(&after_restart(&w), &["as it had ended before"]);
    // If nothing can be told, it did.
    w.says("no-list", "agent.list");
    lacks(&after_restart(&w), &["as it had ended before"]);
}

#[test]
fn a_general_session_nobody_wrote_to_starts_again() {
    let w = herdr();
    for (space_, who) in [("w1", "web-general"), ("w2", "app-coord")] {
        let folder = space(&w, space_, who);
        pane(&w, &format!("{space_}:p1"), space_, &folder, json!({}));
        w.list("agents").push(json!({"workspace_id": space_, "pane_id": format!("{space_}:p1"), "name": who}));
    }
    // A coordinator without its conversation is for the user to decide.
    has(&after_restart(&w), &["web-general: started with a new conversation", "app-coord: its conversation can't be found"]);
    not_called(&w, &["agent start app-coord"]);
    called(&w, &["notification show app-coord isn't back yet"]);
}

#[test]
fn one_that_is_busy_is_waited_for() {
    let w = plain("working");
    w.meanwhile(|files| files.change("panes", |panes| panes[0]["agent_status"] = json!("idle")));
    has(&after_restart(&w), &["web-coord: back"]);
    assert!(has_ended(&w));
    not_called(&w, &["notification show"]);
}

/// But only for a while: then it's the user who uses it.
#[test]
fn but_only_for_two_minutes() {
    let w = plain("working");
    let began = w.state().now;
    has(&after_restart(&w), &["web-coord: it's working, not idle, so it was left alone"]);
    let took = w.state().now - began;
    assert!((120.0..130.0).contains(&took), "{took}");
    untouched(&w);
    called(&w, &["notification show web-coord isn't back yet --body it's working"]);
    w.state().sets.insert("HEEL_IN_USE_SECONDS", "0".to_owned());
    let began = w.state().now;
    after_restart(&w);
    assert_eq!(w.state().now, began);
}

/// herdr starts a pane only once someone opens herdr. That can be hours later.
#[test]
fn a_pane_that_isnt_started_yet_is_waited_for_however_long_it_takes() {
    let w = plain("idle");
    // Only the workspaces are there, and nothing can be told of the pane.
    let pane = w.list("panes")[0].clone();
    w.list("agents").push(json!({"workspace_id": "w1", "pane_id": "p1", "name": "web-coord"}));
    w.list("panes").clear();
    let mut looks = 0;
    w.meanwhile(move |files| {
        looks += 1;
        if looks == 2000 {
            files.push("panes", pane.clone());
        }
    });
    let began = w.state().now;
    has(&after_restart(&w), &["web-coord: back, with its conversation"]);
    assert!(w.state().now - began > 9000.0);
    not_called(&w, &["notification show"]);
}

/// As herdr's own claude --resume, which ends by itself where there is no conversation yet.
#[test]
fn what_runs_there_for_a_moment_is_waited_for() {
    let w = herdr();
    let folder = space(&w, "w1", "web-general");
    pane(&w, "g1", "w1", &folder, json!({"runs": "something"}));
    w.list("agents").push(json!({"workspace_id": "w1", "pane_id": "g1", "name": "web-general"}));
    let folder = space(&w, "w2", "web-coord");
    pane(&w, "p2", "w2", &folder, and(had("c1"), json!({"runs": "something"})));
    chat(&w, "c1", &folder, &["web"]);
    // Typed, it doesn't wait.
    let said = leaves(&[]);
    has(&said, &["web-coord: something else runs in its pane p2, so", "web-general: something else runs in its pane g1, so"]);
    w.meanwhile(|files| files.change("panes", |panes| panes.iter_mut().for_each(|pane| pane["runs"] = json!(""))));
    let said = after_restart(&w);
    has(&said, &["web-general: started with a new conversation", "web-coord: back, with its conversation"]);
    not_called(&w, &["notification show"]);
}

/// Where it may only be about to open in another pane, that shows in a moment: before anything is opened for it, or after that.
#[test]
fn what_may_open_elsewhere_is_waited_for() {
    let looks = |files: &Files| has_called(files, "herdr pane read p2");
    let w = ended();
    another(&w, "another program");
    w.meanwhile(move |files| {
        if looks(files) > 0 {
            files.remove("new-shell");
        }
    });
    has(&after_restart(&w), &["web-coord: back, with its conversation"]);
    not_called(&w, &["notification show"]);

    let w = ended();
    another(&w, "read");
    w.says("start-errors", "{\"error\":{\"code\":\"agent_name_taken\"}}\n");
    let mut before = None;
    w.meanwhile(move |files| {
        if has_called(files, "herdr agent start") > 0 {
            let is_seen = looks(files) > *before.get_or_insert(looks(files));
            files.put("screen-p2", if is_seen { "me@mac app % " } else { OURS });
            files.remove("new-shell");
        }
    });
    has(&after_restart(&w), &["web-coord: back, with its conversation"]);
    not_called(&w, &["notification show"]);
}

/// Of all that wait, only the last one counts.
#[test]
fn one_from_before_herdr_started_again_stops() {
    let w = plain("working");
    let file = || fs::read_dir(crate::state()).unwrap().flatten().map(|file| file.path()).find(|file| file.is_file()).unwrap();
    w.meanwhile(move |_| fs::write(file(), "999999\n").unwrap());
    assert_eq!(after_restart(&w), "");
    untouched(&w);
    not_called(&w, &["notification show"]);
    // It's not that one's to remove.
    let all: Vec<_> = fs::read_dir(crate::state()).unwrap().flatten().collect();
    assert_eq!(all.len(), 1);
    assert_eq!(fs::read_to_string(all[0].path()).unwrap(), "999999\n");
}

#[test]
fn nor_does_it_wait_for_a_workspace_that_is_gone() {
    let w = plain("working");
    w.meanwhile(|files| files.change("workspaces", |all| all.clear()));
    assert_eq!(after_restart(&w), "");
    not_called(&w, &["notification show"]);
    // While herdr can't say, it may still be there.
    let session = Session { space: "w1".to_owned(), who: "web-coord".to_owned(), place: None };
    assert!(!crate::resume::data::is_open(&session));
    w.says("no-list", "workspace.list");
    assert!(crate::resume::data::is_open(&session));
    w.says("socket-says", "what?");
    w.says("herdr-hangs", "workspace list");
    assert!(crate::resume::data::is_open(&session));
    w.with("herdr-down");
    assert!(!crate::resume::data::is_open(&session));
    assert_eq!(come_back(&session, &Turn::begin().unwrap()).lines, [""; 0]);
}

/// Such as while another session is only just writing down which conversation it has.
#[test]
fn one_that_may_be_open_elsewhere_is_looked_at_again() {
    let w = plain("idle");
    let file = w.folder().join(".claude/sessions/4999.json");
    w.write(".claude/sessions/4999.json", r#"{"pid": 49"#);
    w.runs(4999, 1, "claude");
    has(&leaves(&[]), &["web-coord: can't tell whether its conversation is open in another session too"]);
    untouched(&w);
    let began = w.state().now;
    w.meanwhile(move |files| {
        if files.text("later").is_none() {
            files.put("later", "");
        } else {
            fs::write(&file, r#"{"pid": 4999, "sessionId": "c2"}"#).unwrap();
        }
    });
    has(&after_restart(&w), &["web-coord: back, with its conversation"]);
    assert!(w.state().now - began < 60.0);
    not_called(&w, &["notification show"]);
}

/// herdr's plugin and the user may both run it.
#[test]
fn only_one_is_at_it() {
    let w = plain("idle");
    let done = lock::unless_locked("bring-back-w1", || leaves(&[])).unwrap();
    assert_eq!(done.as_deref(), Some("web-coord: is being brought back already"));
    untouched(&w);
    // After a restart it looks again, as that other one may not get far.
    let lock = crate::state().join("bring-back-w1.lock");
    symlink(lock::me(), &lock).unwrap();
    w.meanwhile(move |_| drop(fs::remove_file(&lock)));
    has(&after_restart(&w), &["web-coord: back, with its conversation"]);
    not_called(&w, &["notification show"]);
}

#[test]
fn text_that_isnt_sent_yet_is_not_lost() {
    let w = plain("idle");
    let line = "────────────────────────";
    // What the box of its Claude holds.
    let input = |text: &str| w.says("screen-p1", &format!("talk\n{line}\n\x1b[39m❯\u{a0}{text}\n{line}\n  auto mode on\n"));
    input("fix the typo in");
    has(&leaves(&[]), &["web-coord: you typed something there that isn't sent yet, so it was left alone"]);
    untouched(&w);
    // After a while it's said in herdr.
    after_restart(&w);
    untouched(&w);
    called(&w, &["notification show web-coord isn't back yet --body you typed something there"]);
    // Nor may it be that, if nobody can see it.
    w.says("herdr-hangs", "pane read p1 --source visible --ansi");
    has(&leaves(&[]), &["web-coord: can't see whether you typed something there, so it was left alone: "]);
    untouched(&w);
    w.without("herdr-hangs");
    input("\x1b[2mTry \"fix lint errors\"\x1b[0m");
    passes(&[]);
    assert!(has_ended(&w));
}

#[test]
fn what_is_typed_in_the_report_stays() {
    let w = ended();
    let folder = w.tree("web-coord");
    w.says("prompt", "❯ {}");
    pane(&w, "p2", "w1", &folder, json!({"label": "report"}));
    pane(&w, "p3", "w1", &folder, json!({"label": "usage"}));
    w.says("screen-p2", "❯ git commit -m \"half a");
    let said = after_restart(&w);
    has(
        &said,
        &[
            "web-coord: back",
            "web-coord: layout: something may be typed in the report pane: left alone",
            "started the usage again",
        ],
    );
    called(&w, &["pane run p3 "]);
    not_called(&w, &["pane run p2", "send-keys"]);
}

// --- In its pane, as its hook has told herdr to ---

/// What it becomes there, and the words before that.
fn becomes(who: &str, talk: &str) -> (Vec<String>, String) {
    match heel_resume(&[who, "--back", talk]) {
        (Last::Becomes(args), said) => (args, said),
        (last, said) => panic!("{last:?}: {said}"),
    }
}

fn is_marked() -> bool {
    takes_mark(&std::process::id().to_string())
}

#[test]
fn herdr_starts_it_once_with_the_options_of_now() {
    let w = ended();
    let folder = w.tree("web-coord");
    w.state().folder = Some(w.folder().to_str().unwrap().to_owned());
    w.settings("- Coordinator model: opus");
    w.write("heel/state/back/999999", "");
    let (args, said) = becomes("web-coord", "c1");
    assert_eq!(said, "");
    assert_eq!(args[..6], ["--remote-control", "web", "--name", "web", "--permission-mode", "auto"]);
    assert_eq!(args[args.len() - 4..], ["--model", "opus", "--resume", "c1"]);
    // Claude Code goes on with it only in its folder.
    assert_eq!(w.state().folder.as_ref(), Some(&folder));
    assert!(is_marked(), "nothing says that it came back");
    assert!(!is_marked());
    assert_eq!(fs::read_dir(crate::state().join("back")).unwrap().count(), 0, "that of a process that is gone");

    let folder = space(&w, "w2", "web-general");
    chat(&w, "g1", &folder, &["web-general"]);
    let (args, _) = becomes("web-general", "g1");
    has(
        &args.join(" "),
        &["--remote-control web-general --name web-general ", "You are the general session for web,", " --resume g1"],
    );
    not_called(&w, &["agent start", "notification show"]);
}

/// Then it's as herdr would have started it by itself, and heel resume can do the rest.
#[test]
fn one_that_cant_or_shouldnt_be_complete_becomes_the_plain_one() {
    let w = ended();
    let is_plain = |why: &str| {
        let (args, said) = becomes("web-coord", "c1");
        assert_eq!(args, ["--resume", "c1"]);
        has(&said, &[why]);
        assert!(!is_marked(), "it counts as back");
    };
    for value in ["off", "maybe"] {
        w.settings(&format!("- Resume: {value}"));
        is_plain("web-coord: left as it is, as Resume is ");
    }
    w.settings("- Permissions: yolo");
    is_plain("Permissions is wrong in its settings: yolo");
    cant_read(&w, "heel/projects/app.md", true);
    is_plain("web-coord: left as it is, as Resume can't be read in its settings");
    cant_read(&w, "heel/projects/app.md", false);
    w.settings("- Resume: on");
    fs::remove_file(w.folder().join("heel/coordinator.md")).unwrap();
    assert_eq!(becomes("web-coord", "c1"), (vec!["--resume".to_owned(), "c1".to_owned()], String::new()));
    assert!(!is_marked());
    // The plugin says it in herdr.
    not_called(&w, &["notification show"]);

    let gone =
        "heel: the conversation c9 isn't there any more. To start a new one, run in a terminal: heel resume web-coord --fresh";
    assert_eq!(leaves(&["web-coord", "--back", "c9"]), gone);
}

const IS_OPEN: &str =
    "heel: web-coord: its conversation is open in another session too: close that one first, then run heel resume web-coord again in a terminal";

/// A slow shell runs it long after herdr has typed it. What another session says of its conversation can change within a few seconds.
#[test]
fn one_that_is_open_elsewhere_by_then_doesnt_come_back_twice() {
    const HALF: &str = "{\"pid\": 49";
    const HAS_C1: &str = r#"{"pid": 4999, "sessionId": "c1"}"#;
    const HAS_C2: &str = r#"{"pid": 4999, "sessionId": "c2"}"#;
    let with = |first: &str, then: &'static str| {
        let w = ended();
        w.runs(4999, 1, "claude");
        w.write(".claude/sessions/4999.json", first);
        let (file, mut looks) = (w.folder().join(".claude/sessions/4999.json"), 0);
        w.meanwhile(move |_| {
            looks += 1;
            if looks == 8 {
                fs::write(&file, then).unwrap();
            }
        });
        w
    };
    // Also one that is only just opening it.
    for first in [HAS_C1, HALF] {
        let _w = with(first, HAS_C1);
        let said = leaves(&["web-coord", "--back", "c1"]);
        assert_eq!(said, IS_OPEN);
    }
    // One that was just ending, and one that can't be told even then: nothing else would bring it back.
    for (first, then) in [(HAS_C1, HAS_C2), (HALF, HALF)] {
        let _w = with(first, then);
        becomes("web-coord", "c1");
    }
}

/// herdr says of both that they have it, before anything runs in either. Two on it would mix it up, but one has to come back.
#[test]
fn of_two_panes_with_one_conversation_exactly_one_comes_back() {
    let from = |here: &str, other: &str, what: &str| {
        let w = ended();
        another(&w, "read");
        change(&w, here, json!({"runs": OURS}));
        now_has(&w, other, what);
        w.state().sets.insert("HERDR_PANE_ID", here.to_owned());
        w
    };
    let all = NOBODY_THERE.map(|what| (what, true, true)).into_iter().chain(IN_ANOTHER);
    for ((what, first, second), agent) in each_named(all) {
        for (here, other, comes) in [("p1", "p2", first), ("p2", "p1", second)] {
            let w = from(here, other, what);
            change(&w, other, json!({"agent": agent}));
            let began = w.state().now;
            if comes {
                becomes("web-coord", "c1");
                assert_eq!(w.state().now, began, "{here} {what}: it has waited");
            } else {
                let said = format!("heel: {}", is_open_in(other, what));
                assert_eq!(leaves(&["web-coord", "--back", "c1"]), said, "{here} {what}");
            }
        }
    }
    // The first one begins while the second one works out its options, so it wasn't to be seen before.
    for resume in ["on", "off"] {
        let w = from("p2", "p1", "read");
        w.settings(&format!("- Resume: {resume}"));
        w.after_each_call(|files| {
            if files.text("calls").unwrap().contains("herdr pane read p1") {
                files.change("panes", |panes| panes.iter_mut().for_each(|pane| pane["runs"] = json!(OURS)));
            }
        });
        let said = leaves(&["web-coord", "--back", "c1"]);
        assert!(said.ends_with(&format!("heel: {}", is_open_in("p1", "ours runs"))), "{resume}: {said}");
    }
    // The first one ends without it, so the second one goes on.
    let w = from("p2", "p1", "read");
    change(&w, "p1", json!({"runs": OURS}));
    let mut looks = 0;
    w.meanwhile(move |files| {
        looks += 1;
        if looks == 8 {
            files.change("panes", |panes| panes.iter_mut().for_each(|pane| pane["runs"] = json!("")));
        }
    });
    becomes("web-coord", "c1");
}

/// Without herdr's list of panes, neither can see the other. But who becomes that Claude has noted it before.
#[test]
fn nor_do_both_if_herdr_lists_no_panes() {
    let w = ended();
    w.says("no-list", "pane.list");
    let lock = crate::state().join("back-c1.lock");
    fs::create_dir_all(crate::state()).unwrap();
    let has = |process: u32| {
        let _ = fs::remove_file(&lock);
        symlink(format!("{process} {}", lock::started(process.try_into().unwrap()).unwrap()), &lock).unwrap();
    };
    for resume in ["on", "off"] {
        w.settings(&format!("- Resume: {resume}"));
        let mut other = Command::new("sleep").arg("60").spawn().unwrap();
        has(other.id());
        let said = leaves(&["web-coord", "--back", "c1"]);
        assert!(said.ends_with(IS_OPEN), "{resume}: {said}");
        // Also once it has written that down.
        let its = format!(".claude/sessions/{}.json", other.id());
        w.write(&its, r#"{"sessionId": "c1"}"#);
        leaves(&["web-coord", "--back", "c1"]);
        // It has gone on to another one, as after /clear.
        w.write(&its, r#"{"sessionId": "c2"}"#);
        becomes("web-coord", "c1");
        assert_eq!(fs::read_link(&lock).unwrap().to_str(), Some(lock::me().as_str()), "{resume}");
        // Or it has ended, as has the one that had another conversation.
        has(other.id());
        fs::remove_file(w.folder().join(&its)).unwrap();
        leaves(&["web-coord", "--back", "c1"]);
        symlink(fs::read_link(&lock).unwrap(), lock.with_file_name("back-c9.lock")).unwrap();
        other.kill().unwrap();
        other.wait().unwrap();
        becomes("web-coord", "c1");
        assert!(fs::symlink_metadata(lock.with_file_name("back-c9.lock")).is_err(), "it's left there");
    }
    // Where that can't be noted, one of them has to come back all the same.
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    becomes("web-coord", "c1");
}

/// A coordinator is there again, complete.
fn is_back() -> World {
    let w = ended();
    runs_claude(&w, "p1", "idle", COMPLETE);
    w.list("agents")
        .push(json!({"workspace_id": "w1", "pane_id": "p1", "name": "web-coord", "agent": "claude", "agent_status": "idle"}));
    for (name, is) in [("HERDR_PANE_ID", "p1"), ("HERDR_WORKSPACE_ID", "w1")] {
        w.state().sets.insert(name, is.to_owned());
    }
    w.state().folder = Some(w.tree("web-coord"));
    w
}

fn settles(who: &str) -> (Last, String) {
    heel_resume(&[who, "--settle", "4711"])
}

/// Claude Code ends that hook after 180 seconds, with all that it would still say.
#[test]
fn it_hears_of_the_restart_also_if_herdr_hangs() {
    for from in ["pane split p1 --direction down", "pane read", "pane layout", "pane split p1 --direction right", "pane run"] {
        let w = is_back();
        w.write("heel/state/back/4711", "");
        w.says("herdr-hangs", from);
        let began = now();
        let (last, said) = settles("web-coord");
        assert_eq!(last, Last::Ends(2), "{from}");
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 2, "{from}: {said}");
        assert!(lines[0].starts_with("You have just been restarted, with this conversation"), "{from}: {said}");
        assert!(lines[1].starts_with("Your dashboard may not be complete. Run heel layout"), "{from}: {said}");
        assert_eq!(w.files().text("herdr-hangs").as_deref(), Some(""), "{from}: that is never asked");
        assert!(now() - began < 150.0, "{from}: {}", now() - began);
    }
}

/// Or if something is in the way there: the layout then leaves that alone.
#[test]
fn it_hears_if_its_dashboard_isnt_complete() {
    let settled = |changes: &dyn Fn(&World)| {
        let w = is_back();
        w.write("heel/state/back/4711", "");
        settles("web-coord"); // that opens both
        changes(&w);
        w.write("heel/state/back/4711", "");
        settles("web-coord").1.contains("Your dashboard may not be complete")
    };
    let screen = |w: &World, name: &str| {
        let its = w.list("panes").iter().find(|pane| pane["label"] == name).map(|pane| pane["pane_id"].clone());
        its.and_then(|id| id.as_str().map(str::to_owned)).unwrap()
    };
    assert!(!settled(&|_| {}));
    assert!(!settled(&|w| change(w, &screen(w, "usage"), json!({"runs": ""}))), "it's started again");
    for name in ["report", "usage"] {
        assert!(settled(&|w| change(w, &screen(w, name), json!({"runs": "vi notes"}))), "{name}: something else runs");
        assert!(settled(&|w| change(w, &screen(w, name), json!({"runs": "", "typed": "ls"}))), "{name}: something is typed");
    }
    assert!(settled(&|w| change(w, &screen(w, "usage"), json!({"label": "report"}))), "two have the same name");
    // One that is slow, as its shell is.
    for (looks, is_told) in [(8, false), (100, true)] {
        let starts_late = |w: &World| {
            let usage = screen(w, "usage");
            change(w, &usage, json!({"runs": "sh slow"}));
            forgets_calls(w);
            w.meanwhile(move |files| {
                if has_called(files, &format!("herdr pane process-info --pane {usage}")) > looks {
                    set(files, &usage, &json!({"runs": "~/.local/bin/heel usage"}));
                }
            });
        };
        assert_eq!(settled(&starts_late), is_told, "{looks}");
    }
}

/// Its hook runs that when it's there.
#[test]
fn what_belongs_to_it_comes_once() {
    let w = is_back();
    let nothing = (Last::Ends(0), String::new());
    assert_eq!(settles("web-coord"), nothing);
    assert_eq!(w.calls(), [""; 0]);
    w.write("heel/state/back/4711", "");
    let (last, said) = settles("web-coord");
    assert_eq!(last, Last::Ends(2));
    assert!(said.starts_with("You have just been restarted, with this conversation"), "{said}");
    lacks(&said, &["dashboard"]);
    called(&w, &["pane rename", "~/.local/bin/heel report"]);
    not_called(&w, &["agent prompt"]);
    forgets_calls(&w);
    assert_eq!(settles("web-coord"), nothing);
    assert_eq!(w.calls(), [""; 0]);
    w.write("heel/state/back/4711", "");
    assert_eq!(settles("web-general"), nothing);
    // Only a number is one, and nothing else is removed.
    w.write("heel/state/one", "");
    for odd in ["../one", "/etc/hosts", "-1", "47 11"] {
        assert_eq!(heel_resume(&["web-coord", "--settle", odd]), nothing);
    }
    assert!(crate::state().join("one").exists());
}

#[test]
fn a_general_session_doesnt_wait_for_a_dashboard() {
    let w = is_back();
    w.write("heel/state/back/4711", "");
    let began = now();
    assert_eq!(settles("web-general"), (Last::Ends(0), String::new()));
    assert!(now() - began < 5.0, "{}", now() - began);
    not_called(&w, &["~/.local/bin/heel report"]);
}
