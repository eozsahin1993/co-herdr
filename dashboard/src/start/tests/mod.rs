//! start-worker.sh in a made-up world. What goes on as another script, and what the words do that a shell gives it, is in
//! dashboard/tests/real/start.rs.

use super::data::Place;
use super::{logic, start_worker, Stop};
use crate::ask::{herdr, lock, queue};
use crate::world::World;
use serde_json::{json, Value};
use std::fs;

/// The working lead of a topic, in its worktree.
fn lead(branch: &str) -> World {
    let w = World::new();
    w.topic("w1", branch, "working");
    let mut state = w.state();
    state.sets.extend([("HERDR_ENV", "1"), ("HERDR_WORKSPACE_ID", "w1"), ("HERDR_PANE_ID", "w1:p1")].map(|(k, v)| (k, v.into())));
    branch.clone_into(&mut state.on);
    drop(state);
    w
}

/// What it says.
fn starts(words: &[&str]) -> Vec<String> {
    start_worker(words).unwrap_or_else(|Stop(why, _)| panic!("{words:?}: {why}"))
}

/// Why it doesn't, with which status. Nothing was made then.
fn refused(w: &World, words: &[&str]) -> (String, i32) {
    let made = || w.called("herdr tab create") + w.called("herdr agent start");
    let before = made();
    let Err(Stop(why, status)) = start_worker(words) else { panic!("{words:?}: it was started") };
    assert_eq!(made(), before, "{words:?}: {why}");
    (why, status)
}

/// What the last one was started with, but for its settings, and those.
fn started(w: &World) -> (String, Value) {
    let call = w.calls().into_iter().rfind(|call| call.starts_with("herdr agent start ")).expect("none was started");
    let (words, file) = call.split_once(" --settings ").unwrap_or((&call, ""));
    let settings = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok());
    (words.to_owned(), settings.unwrap_or_default())
}

#[test]
fn it_starts_one_in_a_named_tab() {
    let w = lead("feat/x");
    assert_eq!(
        starts(&["tests"]),
        [
            "worker feat-x-tests: tab tNew (tests), pane pNew, permissions auto, model default",
            "when its work is in: herdr tab close tNew",
        ]
    );
    let folder = w.folder().join("worktrees/app/feat-x");
    let tab = "--label tests --env HEEL_WORKER=1 --no-focus";
    assert!(w.calls().contains(&format!("herdr tab create --workspace w1 --cwd {} {tab}", folder.display())), "{:?}", w.calls());
    assert_eq!(started(&w).0, "herdr agent start feat-x-tests --kind claude --pane pNew -- --permission-mode auto");
}

#[test]
fn it_notifies_nobody_and_asks_only_its_lead() {
    let w = lead("feat/x");
    starts(&["tests"]);
    let settings = started(&w).1;
    let quiet = ["preferredNotifChannel", "agentPushNotifEnabled", "inputNeededNotifEnabled"].map(|name| settings[name].clone());
    assert_eq!(quiet, [json!("notifications_disabled"), json!(false), json!(false)]);
    assert_eq!(settings["permissions"], json!({"deny": ["AskUserQuestion"]}));
    assert_eq!(settings["env"]["HEEL_WORKER"], "1");
    let turns = w.folder().join("code/app/.git/worktrees/feat-x/turns/feat-x-tests.json");
    assert_eq!(settings["env"]["TURN_FILE"], turns.to_str().unwrap());
    assert!(!w.folder().join(".claude/settings.json").exists(), "it wrote the user's settings");
}

/// Whom it starts would compact as early as the coordinator that this may run in.
#[test]
fn what_is_only_for_a_coordinator_stays_with_it() {
    let w = lead("feat/x");
    starts(&["tests"]);
    assert_eq!(w.state().forgot, ["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"]);
}

#[test]
fn a_tabs_name_is_one_short_word() {
    let w = lead("feat/x");
    for bad in
        ["Tests", "my tests", "a-name-that-is-too-long", "sixteen-letters-", "", "-a", "1st", "\u{fc}ber", "tests/exporter"]
    {
        let (why, status) = refused(&w, &[bad]);
        assert_eq!((why.starts_with("a tab name is one short word"), status), (true, 1), "{bad}: {why}");
    }
    for coordinators in ["coord", "web-coord"] {
        assert!(refused(&w, &[coordinators]).0.contains("is a coordinator's"));
    }
    starts(&["fifteen-letters"]);
}

#[test]
fn a_worker_starts_none() {
    let w = lead("feat/x");
    w.state().sets.insert("HEEL_WORKER", "1".to_owned());
    assert!(refused(&w, &["more"]).0.contains("only a lead starts workers"));
}

#[test]
fn only_the_lead_of_a_topic_starts_one() {
    let w = lead("web-coord/x");
    let refuses = |space: &str| {
        w.state().sets.insert("HERDR_WORKSPACE_ID", space.to_owned());
        assert_eq!(refused(&w, &["tests"]).0, "only the lead of a topic starts workers, in its own worktree", "{space}");
    };
    // A coordinator, its project's main checkout, no workspace at all, and another project's topic.
    w.list("workspaces")[0]["label"] = json!("web-coord");
    ["w1", "wMain", ""].into_iter().for_each(refuses);
    w.goes_to("other");
    w.space("w2", "feat/y");
    w.goes_to("app");
    refuses("w2");
}

#[test]
fn the_lead_and_its_workers_count_toward_the_limit() {
    let w = lead("feat/x");
    w.settings("- Workers: 2");
    starts(&["tests"]);
    w.in_tab("w1", 2, "feat-x-tests", "working");
    let why =
        "2 leads and workers are already busy, and the project allows 2 at once (Busy at once: 2). Start this one when one \
               finishes, or raise it with heel-settings";
    assert_eq!(refused(&w, &["docs"]), (why.to_owned(), 1));
    w.agent("w1:p2", json!({"agent_status": "idle"}));
    starts(&["docs"]);
}

/// Nobody works yet while another one starts, but it has the last place.
#[test]
fn two_at_once_dont_both_take_the_last_place() {
    let w = lead("feat/x");
    w.agent("w1:p1", json!({"agent_status": "idle"}));
    w.settings("- Workers: 1");
    let (place, spaces) = (Place::here().unwrap(), herdr::spaces().unwrap());
    let first = place.takes_place("feat-x-first", &spaces).unwrap();
    assert!(first.is_ok() && refused(&w, &["tests"]).0.starts_with("1 leads and workers are already busy"));
    // It's no topic, for whoever lists those.
    assert!(queue::entries().is_empty() && crate::queue::list(&place.repo, false).unwrap().is_empty());
    drop(first);
    starts(&["tests"]);
    assert!(queue::read().unwrap().is_empty());
    // One that was killed has none. This process has another time.
    let entry = |by: &str| json!([{"worker": "feat-x-old", "by": by}, {"branch": "feat/y"}]);
    w.queue(&entry(&lock::me()));
    refused(&w, &["docs"]);
    w.queue(&entry(&format!("{} then", std::process::id())));
    starts(&["docs"]);
    assert_eq!(queue::read().unwrap().iter().map(|entry| entry.name()).collect::<Vec<_>>(), ["feat-y"]);
}

/// A limit that can't be read may be reached.
#[test]
fn settings_that_cant_be_read_stop_it() {
    let w = lead("feat/x");
    fs::create_dir_all(w.folder().join("heel/projects/app.md")).unwrap();
    assert_eq!(refused(&w, &["tests"]), ("can't read Agent in the settings of app".to_owned(), 1));
}

/// So may one that counts what is being started, if that can't be read.
#[test]
fn a_queue_that_cant_be_read_stops_it_only_with_a_limit() {
    let w = lead("feat/x");
    w.queue(&json!({"a": 1}));
    starts(&["tests"]);
    w.settings("- Workers: 5");
    assert!(refused(&w, &["docs"]).0.starts_with("can't read the queued topics in "));
}

#[test]
fn it_gets_the_projects_permission_mode_and_model() {
    let w = lead("feat/x");
    w.settings("- Permissions: manual\n- Worker model: sonnet low\n- Lead model: opus max");
    assert!(starts(&["tests"])[0].ends_with("permissions manual, model sonnet, effort low"));
    assert!(started(&w).0.ends_with(" -- --permission-mode manual --model sonnet --effort low"));
}

#[test]
fn it_gets_the_message_color() {
    let w = lead("feat/x");
    w.settings("- Message color: theme");
    starts(&["tests"]);
    assert_eq!(started(&w).1["theme"], "custom:heel-theme");
}

#[test]
fn a_model_for_one_beats_the_setting() {
    let w = lead("feat/x");
    w.settings("- Worker model: sonnet high");
    let with = |words: &[&str]| {
        let said = starts(words)[0].split_once("model ").unwrap().1.to_owned();
        let args = started(&w).0.split_once("--permission-mode auto").unwrap().1.trim_start().to_owned();
        (said, args)
    };
    let both = |said: &str, args: &str| (said.to_owned(), args.to_owned());
    assert_eq!(with(&["a", "--model", "opus"]), both("opus, effort high", "--model opus --effort high"));
    assert_eq!(with(&["b", "--effort", "max"]), both("sonnet, effort max", "--model sonnet --effort max"));
    assert_eq!(with(&["c", "--effort", "low", "--model", "opus"]), both("opus, effort low", "--model opus --effort low"));
    assert_eq!(with(&["d", "--model", "default", "--effort", "default"]), both("default", ""));
    w.settings("- Worker model: auto");
    assert_eq!(with(&["e"]), both("default (Worker model is auto, and no --model was given)", ""));
    assert_eq!(with(&["f", "--model", "opus"]), both("opus", "--model opus"));
}

/// It would run all the same, on its default and without a word.
#[test]
fn a_model_or_an_effort_that_cant_be_stops_it() {
    let w = lead("feat/x");
    let why = refused(&w, &["more", "--effort", "hihg"]).0;
    assert!(why.contains("no effort hihg") && why.ends_with(". Nothing was started"), "{why}");
    for bad in ["opus high", "--resume"] {
        let why = format!("a Worker model and effort are one word each, such as opus and xhigh, not: {bad}. Nothing was started");
        assert_eq!(refused(&w, &["more", "--model", bad]), (why, 1));
    }
}

#[test]
fn a_long_lead_name_is_cut_to_fit() {
    let w = lead("feat/a-slug-much-longer-than-asked");
    starts(&["tests"]);
    assert!(started(&w).0.starts_with("herdr agent start feat-a-slug-much-longer-th-tests "));
    assert_eq!(logic::worker_name("/a/feat-x/", "fifteen-letters"), "feat-x-fifteen-letters");
    assert_eq!(logic::worker_name(&format!("/a/{}", "\u{e4}".repeat(40)), "ab").chars().count(), 32);
}

#[test]
fn wrong_calls_are_refused() {
    let w = lead("feat/x");
    let usage = ("usage: start-worker.sh <tab name> [--model <model>] [--effort <effort>]".to_owned(), 2);
    for words in
        [&[][..], &["tests", "--nonsense"], &["tests", "--nonsense", "x"], &["tests", "--model"], &["tests", "--effort", ""]]
    {
        assert_eq!(refused(&w, words), usage, "{words:?}");
    }
    w.in_tab("w1", 2, "feat-x-tests", "idle");
    assert_eq!(refused(&w, &["tests"]).0, "a live herdr agent is already named feat-x-tests");
    w.state().sets.remove("HERDR_ENV");
    assert_eq!(refused(&w, &["docs"]), ("run this from inside a herdr pane".to_owned(), 1));
}

/// Its tab stays, as the user has to look there.
#[test]
fn one_that_doesnt_come_up_is_said() {
    let w = lead("feat/x");
    w.says("start-errors", "agent_not_ready\n");
    let Err(Stop(why, status)) = start_worker(&["tests"]) else { panic!("it's said to run") };
    let look = "check it with: herdr agent read feat-x-tests";
    assert_eq!((why, status), (format!("Claude didn't come up ready in pane pNew (a trust prompt?); {look}"), 1));
}

#[test]
fn without_herdr_it_ends_as_herdr_does() {
    let w = lead("feat/x");
    w.with("herdr-down");
    assert_eq!(refused(&w, &["tests"]).1, 1);
}

// --- Another kind of agent ---

#[test]
fn another_kind_starts_in_its_own_way() {
    let w = lead("feat/x");
    w.settings("- Agent: other\n- Permissions: manual\n- Worker model: big hot (other)");
    assert!(starts(&["tests"])[0].ends_with("permissions manual, model big, effort hot"));
    let args = "--as=worker --checks=manual --brain=big --heat=hot";
    assert_eq!(started(&w).0, format!("herdr agent start feat-x-tests --kind other --pane pNew -- {args}"));
    assert_eq!(w.state().forgot, ["OTHER_LEADS"]);
    assert_eq!(refused(&w, &["docs", "--effort", "cold"]).0, "Other has no effort cold. Nothing was started");
}

/// It must never run with fewer checks than the project asks for.
#[test]
fn a_permission_mode_that_it_doesnt_have_stops_it() {
    let w = lead("feat/x");
    w.settings("- Agent: other\n- Permissions: acceptEdits");
    assert_eq!(refused(&w, &["tests"]).0, "Other can't accept edits alone. Nothing was started");
}

#[test]
fn a_kind_that_heel_doesnt_know_stops_it() {
    let w = lead("feat/x");
    w.settings("- Agent: nobody");
    let (why, status) = refused(&w, &["tests"]);
    assert!(why.starts_with("Heel doesn't work with the agent nobody yet, only with: claude"), "{why}");
    let end = ". Nothing was started: change Agent in the settings of app with heel-settings, or remove it";
    assert!(why.ends_with(end) && status == 1, "{why}");
}
