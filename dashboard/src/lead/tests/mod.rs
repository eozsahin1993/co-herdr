//! start-lead.sh in a made-up world. What needs the real git, several starts at once or one that is killed is in
//! dashboard/tests/real/start.rs and dashboard/tests/program/queue.rs.

mod again;
mod place;

use super::data::{self, set_up};
use super::{start_lead, view, Stop};
use crate::ask::queue;
use crate::order::tests::{other, ours, sidebar};
use crate::repo::Repo;
use crate::world::{shell, World};
use serde_json::{json, Value};
use std::fs;

/// A coordinator's pane, in the main checkout.
fn world() -> World {
    let w = World::new();
    w.state().sets.insert("HERDR_ENV", "1".to_owned());
    w
}

/// All that it says, and why it ends, if it fails.
fn said(words: &[&str]) -> (Vec<String>, Option<(String, i32)>) {
    let mut lines = vec![];
    let end = start_lead(words, &mut |line| lines.push(line.to_owned()));
    (lines, end.err().map(|Stop(why, status)| (why, status)))
}

/// What it says.
#[track_caller]
fn starts(words: &[&str]) -> Vec<String> {
    let (lines, failed) = said(words);
    assert_eq!(failed, None, "{words:?}: {lines:?}");
    lines
}

/// Why it doesn't, with status 1, and that it said nothing before.
#[track_caller]
fn fails(words: &[&str]) -> String {
    let (lines, failed) = said(words);
    let (why, status) = failed.unwrap_or_else(|| panic!("{words:?} went well: {lines:?}"));
    assert_eq!((lines, status), (vec![], 1), "{words:?}: {why}");
    why
}

/// The same for one that made nothing, neither a worktree nor a lead.
#[track_caller]
fn refused(w: &World, words: &[&str]) -> String {
    let before = made(w);
    let why = fails(words);
    assert_eq!(made(w), before, "{words:?}: {why}");
    why
}

fn made(w: &World) -> usize {
    ["worktree create", "worktree open", "agent start", "agent prompt"]
        .iter()
        .map(|call| w.called(&format!("herdr {call}")))
        .sum()
}

/// What the last one was started with, but for its settings, and those.
fn started(w: &World) -> (String, Value) {
    let call = w.calls().into_iter().rfind(|call| call.starts_with("herdr agent start ")).expect("none was started");
    let (words, file) = call.split_once(" --settings ").unwrap_or((&call, ""));
    let settings = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok());
    (words.to_owned(), settings.unwrap_or_default())
}

fn path(w: &World, name: &str) -> String {
    w.folder().join(".herdr/worktrees/app").join(name).to_string_lossy().into_owned()
}

/// A file with a brief, of several lines and with what a shell or JSON could trip over.
fn brief(w: &World, name: &str) -> String {
    w.write(&format!("{name}.md"), &format!("{}\n\n", text(name)));
    w.folder().join(format!("{name}.md")).to_string_lossy().into_owned()
}

fn text(name: &str) -> String {
    format!("From the coordinator: {name}\n\n> it's \"50%\" $HOME \\n off\n\n## Done")
}

fn queued() -> Vec<String> {
    queue::read().unwrap().into_iter().filter_map(|entry| entry.branch).collect()
}

#[test]
fn it_starts_a_lead_on_a_new_branch() {
    let w = world();
    let folder = path(&w, "fix-login-timeout");
    assert_eq!(
        starts(&["fix/login-timeout"]),
        [format!("lead fix-login-timeout: branch fix/login-timeout from origin/main, pane pNew, {folder}, permissions auto, model default")]
    );
    let new = "herdr worktree create --workspace wMain --branch fix/login-timeout --base origin/main";
    let calls = w.calls();
    let at = |call: &str| calls.iter().position(|one| one == call).unwrap_or_else(|| panic!("no {call}: {calls:?}"));
    // With all that the remote has by then. The tab is the lead's, beside those of its workers.
    assert!(at("git fetch --quiet origin") < at(&format!("{new} --path {folder} --label fix-login-timeout --no-focus")));
    at("herdr tab rename tNew lead");
    assert_eq!(started(&w).0, "herdr agent start fix-login-timeout --kind claude --pane pNew -- --permission-mode auto");
    // It keeps its notifications, and hands its work over.
    let settings = started(&w).1;
    let turns = w.folder().join("code/app/.git/worktrees/fix-login-timeout/turns/fix-login-timeout.json");
    assert_eq!((&settings["env"]["HEEL_REVIEW_HOOK"], &settings["env"]["TURN_FILE"]), (&json!("1"), &json!(turns)));
    assert_eq!((&settings["preferredNotifChannel"], &settings["permissions"]), (&Value::Null, &Value::Null));
    assert_eq!(w.state().forgot, ["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"]);
}

/// So docs/coordinator isn't taken for the coordinator's.
#[test]
fn the_workspace_is_named_with_the_type() {
    let w = world();
    for name in ["docs-coordinator", "docs-general"] {
        starts(&[&name.replacen('-', "/", 1)]);
        assert_eq!(w.calls().iter().filter(|call| call.contains(&format!("--label {name} --no-focus"))).count(), 1);
    }
}

#[test]
fn it_begins_at_the_branch_that_is_said() {
    let w = world();
    w.space("w1", "feat/lower");
    w.commit("feat/lower");
    w.push("feat/lower");
    assert!(starts(&["fix/x", "--base", "feat/lower"])[0].contains("branch fix/x from origin/feat/lower, "));
    assert_eq!(w.head("fix/x"), w.head("feat/lower"));
}

#[test]
fn some_names_cant_be() {
    let w = world();
    for bad in ["no-type", "Fix/x", "fix/", "fix/X", "fix/x/y", "fix/-x", "fix/\u{fc}", "/x", "fix1/x", "", "fix/x\n"] {
        assert_eq!(refused(&w, &[bad]), "branch must look like <type>/<slug>, e.g. fix/login-timeout", "{bad:?}");
    }
    for bad in ["fix/a-slug-that-is-much-too-long-for-herdr", "fix/v1.2"] {
        let why =
            format!("{} is too long for a herdr name (32 characters at most) or has other characters", bad.replace('/', "-"));
        assert_eq!(refused(&w, &[bad]), why);
    }
    for bad in ["fix/coord", "fix/my-coord"] {
        assert!(refused(&w, &[bad]).contains("is a coordinator's"));
    }
    assert!(refused(&w, &["try/new-colors"]).starts_with("no topic can be called try/"));
    for fine in ["fix/coord-role", "tryout/1", "fix/a_b", "fix/a-slug-with-32-characters-xx"] {
        starts(&[fine]);
    }
}

#[test]
fn wrong_calls_are_refused() {
    let w = world();
    let all = [
        &[][..],
        &["fix/x", "--nonsense"],
        &["fix/x", "--nonsense", "x"],
        &["fix/x", "--effort=high"],
        &["fix/x", "--brief"],
        &["fix/x", "--base", ""],
        &["fix/x", "--again", "p1", "--base", "main"],
        &["fix/x", "--again", "p1", "--setup", "true"],
        &["fix/x", "--again", "p1", "--brief", "x.md"],
    ];
    for words in all {
        assert_eq!(said(words), (vec![], Some((view::USAGE.to_owned(), 2))), "{words:?}");
    }
    w.state().sets.insert("HEEL_WORKER", "1".to_owned());
    assert!(refused(&w, &["fix/x"]).contains("only a lead starts workers"));
    w.state().sets.clear();
    assert_eq!(refused(&w, &["fix/x"]), "run this from inside a herdr pane");
}

/// What the script itself says of that is the same.
#[test]
fn the_usage_is_that_of_the_script() {
    let script = fs::read_to_string(crate::clone().join("skills/heel-kickoff/start-lead.sh")).unwrap();
    let words = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let there: Vec<&str> =
        script.lines().map(|line| line.trim_start_matches('#')).skip_while(|line| !line.contains("  start-lead.sh")).collect();
    let there = words(&there.join(" "));
    let usage = view::USAGE.trim_start_matches("usage: ").replace(", or start", " start");
    assert_eq!(there[..words(&usage).len()], words(&usage));
}

// --- Its setup ---

#[test]
fn the_setup_runs_in_the_worktree_before_the_lead() {
    let w = world();
    let run = w.folder().join("run");
    let setup = format!("pwd >where; echo \"$PWD\" >>where; echo installing; echo a warning >&2; cat; : >{}", run.display());
    assert_eq!(starts(&["fix/x", "--setup", &setup]).len(), 1);
    let folder = path(&w, "fix-x");
    assert_eq!(fs::read_to_string(format!("{folder}/where")).unwrap(), format!("{folder}\n{folder}\n"));
    assert!(run.exists());
    // It leaves none of what it printed behind.
    assert_eq!(fs::read_dir(w.folder().join("heel/state")).unwrap().count(), 0);
}

#[test]
fn a_failed_setup_starts_no_lead() {
    let w = world();
    let log = |name: &str| w.folder().join(format!("heel/state/app.{name}.setup.log")).to_string_lossy().into_owned();
    let there = |name: &str| {
        format!("the setup failed in {}; the worktree is there, without a lead. All it printed: {}", path(&w, name), log(name))
    };
    assert_eq!(fails(&["fix/x", "--setup", "false"]), there("fix-x"));
    assert_eq!(fails(&["fix/y", "--setup", "seq 1000 1999; exit 7"]), there("fix-y"));
    assert_eq!(fs::read_to_string(log("fix-y")).unwrap().lines().count(), 1000);
    // How to start again is said, as it wasn't queued.
    let then = ". The brief wasn't sent. To start it again, remove that worktree and the branch fix/z first";
    assert_eq!(fails(&["fix/z", "--setup", "kill -9 $$", "--brief", &brief(&w, "z")]), there("fix-z") + then);
    assert_eq!((w.called("herdr agent start"), queued()), (0, vec![]));
}

/// They can be thousands of lines, of which the last ones say what went wrong.
#[test]
fn only_the_last_lines_of_a_failed_setup_are_shown() {
    let w = world();
    let shown = |command: &str| {
        let folder = w.folder().to_string_lossy();
        set_up(&Repo::here().unwrap(), "fix-x", &folder, command).unwrap_err().1
    };
    let last: Vec<String> = (1985..2000).map(|line| line.to_string()).collect();
    assert_eq!(shown("seq 1000 1999; exit 7"), last.join("\n"));
    assert_eq!(shown("echo out; echo err >&2; printf 'no end'; exit 1"), "out\nerr\nno end");
    assert_eq!(shown("false"), "");
}

// --- What it runs on ---

#[test]
fn it_gets_the_projects_permission_mode_and_model() {
    let w = world();
    w.settings("- Permissions: manual\n- Worker model: sonnet low\n- Lead model: opus xhigh");
    assert!(starts(&["fix/x"])[0].ends_with(", permissions manual, model opus, effort xhigh"));
    assert!(started(&w).0.ends_with(" -- --permission-mode manual --model opus --effort xhigh"));
    // Those for all projects count too.
    w.settings("- Lead model: sonnet");
    w.write("heel/settings.md", "- Permissions: acceptEdits\n- Lead model: opus\n");
    assert!(starts(&["fix/y"])[0].ends_with(", permissions acceptEdits, model sonnet"), "the project's own goes first");
}

#[test]
fn it_gets_the_message_color() {
    let w = world();
    starts(&["fix/x"]);
    assert_eq!(started(&w).1["theme"], Value::Null);
    w.settings("- Message color: theme");
    starts(&["fix/y"]);
    assert_eq!(started(&w).1["theme"], "custom:heel-theme");
}

/// What was given for one topic, or what the settings say, or else the agent's own.
#[test]
fn a_model_for_one_topic_beats_the_setting() {
    let w = world();
    let mut n = 0;
    let mut with = |setting: &str, words: &[&str]| {
        w.settings(setting);
        n += 1;
        let said = starts(&[&[&format!("fix/n{n}")[..]], words].concat())[0].split_once(", model ").unwrap().1.to_owned();
        let args = started(&w).0.split_once("--permission-mode auto").unwrap().1.trim_start().to_owned();
        (said, args)
    };
    let both = |said: &str, args: &str| (said.to_owned(), args.to_owned());
    assert_eq!(with("", &[]), both("default", ""));
    assert_eq!(with("- Lead model: default\n- Lead effort: max", &[]), both("default, effort max", "--effort max"));
    let set = "- Lead model: sonnet high";
    assert_eq!(with(set, &["--effort", "low"]), both("sonnet, effort low", "--model sonnet --effort low"));
    assert_eq!(with(set, &["--model", "opus"]), both("opus, effort high", "--model opus --effort high"));
    assert_eq!(with(set, &["--model", "opus", "--effort", "max"]), both("opus, effort max", "--model opus --effort max"));
    assert_eq!(with(set, &["--model", "default", "--effort", "default"]), both("default", ""));
    let auto = "- Lead model: auto";
    assert_eq!(with(auto, &[]), both("default (Lead model is auto, and no --model was given)", ""));
    assert_eq!(with(auto, &["--model", "opus"]), both("opus", "--model opus"));
    // From before there was a Lead model: then it was for both.
    assert_eq!(with("- Worker model: sonnet", &[]), both("sonnet", "--model sonnet"));
}

/// It would run all the same, on its default and without a word.
#[test]
fn a_model_or_an_effort_that_cant_be_stops_it() {
    let w = world();
    let why = "Claude Code has no effort hihg, only low, medium, high, xhigh, max. Nothing was started";
    assert_eq!(refused(&w, &["fix/x", "--effort", "hihg"]), why);
    let word =
        |bad: &str| format!("a Lead model and effort are one word each, such as opus and xhigh, not: {bad}. Nothing was started");
    for bad in ["opus high", "-p"] {
        assert_eq!(refused(&w, &["fix/x", "--model", bad]), word(bad));
    }
    for bad in ["opus (cheap)", "--continue"] {
        w.settings(&format!("- Lead model: {bad}"));
        assert_eq!(refused(&w, &["fix/x"]), word(bad));
    }
    w.settings("- Lead model: opus hihg");
    assert_eq!(refused(&w, &["fix/x"]), why);
}

#[test]
fn settings_that_cant_be_read_stop_it() {
    let w = world();
    fs::create_dir_all(w.folder().join("heel/projects/app.md")).unwrap();
    assert_eq!(refused(&w, &["fix/x"]), "can't read Agent in the settings of app");
}

// --- Another kind of agent ---

#[test]
fn another_kind_starts_in_its_own_way() {
    let w = world();
    w.settings("- Agent: other\n- Permissions: manual\n- Lead model: big hot (other)");
    assert!(starts(&["fix/x"])[0].ends_with("permissions manual, model big, effort hot"));
    let args = "--as=lead --checks=manual --brain=big --heat=hot";
    assert_eq!(started(&w).0, format!("herdr agent start fix-x --kind other --pane pNew -- {args}"));
    assert_eq!(w.state().forgot, ["OTHER_LEADS"]);
    assert_eq!(refused(&w, &["fix/y", "--effort", "cold"]), "Other has no effort cold. Nothing was started");
    for bad in ["nobody", "load", "../claude"] {
        w.settings(&format!("- Agent: {bad}"));
        let why = refused(&w, &["fix/y"]);
        assert!(why.starts_with(&format!("Heel doesn't work with the agent {bad} yet, only with: claude")), "{why}");
        assert!(
            why.ends_with(". Nothing was started: change Agent in the settings of app with heel-settings, or remove it"),
            "{why}"
        );
    }
}

/// Neither Claude's models, set for all projects, nor its efforts.
#[test]
fn another_kind_never_gets_what_was_set_for_claude() {
    let w = world();
    w.write("heel/settings.md", "- Lead model: sonnet high\n");
    assert!(starts(&["fix/x"])[0].ends_with("model sonnet, effort high"), "it isn't set for all projects");
    w.settings("- Agent: other");
    assert!(starts(&["fix/y"])[0].ends_with("model default"));
    assert!(started(&w).0.ends_with(" -- --as=lead --checks=auto"));
}

// --- What goes wrong on the way ---

#[test]
fn without_herdr_or_the_remote_it_ends_as_they_do() {
    let w = world();
    w.with("herdr-down");
    assert!(refused(&w, &["fix/x"]).starts_with("herdr agent list: "));
    w.without("herdr-down");
    w.with("offline");
    assert!(refused(&w, &["fix/x"]).starts_with("git fetch: "));
    w.without("offline");
    assert_eq!(fails(&["fix/x", "--base", "none"]), "herdr worktree create: git refuses it");
    assert_eq!(w.called("herdr agent start"), 0);
}

/// How its brief gets to it is said, as a command that works.
#[test]
fn a_lead_that_doesnt_come_up_didnt_get_its_brief() {
    let w = world();
    w.says("start-errors", "timed out\n");
    let file = brief(&w, "it's $x");
    let why = fails(&["fix/x", "--brief", &file]);
    let begin = "Claude didn't come up ready in pane pNew (a trust prompt?); check it with: herdr agent read fix-x. \
                 This brief wasn't sent. If it needs it, once it's ready: ";
    let command = why.strip_prefix(begin).unwrap_or_else(|| panic!("{why}"));
    let ran = shell(&format!("tell-agent.sh() {{ printf '%s|' \"$@\"; cat; }}; {command}"), &[], "");
    assert_eq!(ran, (true, format!("fix-x|-|{}", text("it's $x"))));
    assert_eq!(w.called("herdr agent prompt"), 0);
    // The same for one whose name is taken by then.
    w.topic("w2", "fix/y", "idle");
    let file = brief(&w, "y");
    let how = format!("This brief wasn't sent. If it needs it, once it's ready: tell-agent.sh fix-y - < {file}");
    assert_eq!(refused(&w, &["fix/y", "--brief", &file]), format!("a live herdr agent is already named fix-y. {how}"));
    assert_eq!(refused(&w, &["fix/y"]), "a live herdr agent is already named fix-y");
}

#[test]
fn a_tab_that_keeps_its_name_stops_nothing() {
    let w = world();
    w.with("tab-rename-fails");
    starts(&["fix/x"]);
}

#[test]
fn a_brief_that_isnt_there_starts_nothing() {
    let w = world();
    let none = w.folder().join("none").to_string_lossy().into_owned();
    assert_eq!(refused(&w, &["fix/x", "--brief", &none]), format!("can't read the brief in {none}. Nothing was started"));
    w.write("empty", " \n\t\n");
    let empty = w.folder().join("empty").to_string_lossy().into_owned();
    let why = format!("there is nothing in {empty}, which should be the brief. Nothing was started");
    assert_eq!(refused(&w, &["fix/x", "--brief", &empty]), why);
    // What a lead would get with a sign in place of a letter.
    fs::write(w.folder().join("latin"), b"one\nf\xfcr\n").unwrap();
    let latin = w.folder().join("latin").to_string_lossy().into_owned();
    assert_eq!(data::brief(&latin).unwrap_err().to_string(), "line 2 isn't UTF-8");
    assert_eq!(refused(&w, &["fix/x", "--brief", &latin]), format!("can't read the brief in {latin}. Nothing was started"));
}

/// It would be known only once the worktree and the lead are there, and each retry would end the same.
#[test]
fn a_brief_that_no_command_can_have_starts_nothing() {
    let w = world();
    w.with("leads-run");
    let most = crate::ask::longest_word();
    w.write("long", &"ü".repeat(most / 2 + 1));
    let long = w.folder().join("long").to_string_lossy().into_owned();
    let has = 2 * (most / 2 + 1);
    let why = |branch: &str| {
        let why = format!("the brief for {branch} has {has} bytes, and it can have {most} at most");
        format!("{why}. Nothing was started. Put the rest into a file that it names")
    };
    assert_eq!(refused(&w, &["fix/x", "--brief", &long]), why("fix/x"));
    assert_eq!(queued(), Vec::<String>::new());
    // Also one that an older Heel has queued. With another brief, it starts.
    w.queue(&json!([{"branch": "fix/late", "at": 1, "brief": "ü".repeat(most / 2 + 1)}]));
    assert_eq!(refused(&w, &["fix/late"]), why("fix/late"));
    assert_eq!(queued(), ["fix/late"]);
    w.write("most", &"a".repeat(most));
    let fits = w.folder().join("most").to_string_lossy().into_owned();
    assert_eq!(starts(&["fix/late", "--brief", &fits]).len(), 2);
    assert_eq!(queued(), Vec::<String>::new());
}

#[test]
fn a_worktree_that_is_there_already_stops_it() {
    let w = world();
    let folder = path(&w, "fix-x");
    fs::create_dir_all(&folder).unwrap();
    assert_eq!(refused(&w, &["fix/x"]), format!("{folder} already exists"));
}

#[test]
fn it_goes_after_general_and_the_coordinator_in_the_sidebar() {
    let w = world();
    w.with("lists-new");
    ours(&w, "a", "a");
    ours(&w, "c", "coordinator");
    other(&w, "o1", "o1");
    ours(&w, "g", "general");
    starts(&["fix/x"]);
    assert_eq!(sidebar(&w), "g c a o1 w-fix-x");
}
