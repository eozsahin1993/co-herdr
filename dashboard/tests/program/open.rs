//! `heel open`, as typed and as the key in herdr runs it, and the skill's start.sh, which /heel runs: in a real terminal, with the real
//! git and with `heel init`. What they decide, in every case, is checked in src/open/tests/, and what init and resume do themselves in
//! init.rs and resume.rs.

use crate::home::{Home, Said};
use crate::init::{ends, first_time, has, has_no_table, lacks, repo, TABLE};
use crate::terminal::Terminal;
use serde_json::json;
use std::fs;
use std::path::Path;

const START_ONE: &str = "Start one? [Y/n]";
const TO_CLOSE: &str = "Press Enter to close this.";

/// The project has settings of its own, so the table of them doesn't come first.
fn with_settings() -> Home {
    let home = first_time();
    home.setting("Review: skim");
    home
}

/// A complete coordinator of the project in the workspace w1, and this process is its Claude. Its worktree.
fn running(home: &Home) -> String {
    let tree = home.tree("app-coord").to_str().unwrap().to_owned();
    space(home, "w1", &tree, "code/app");
    let argv = ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"];
    home.adds(
        "panes",
        &json!({"pane_id": "p-w1", "workspace_id": "w1", "cwd": tree, "runs": "", "agent": "claude", "pid": std::process::id(),
            "argv": argv}),
    );
    tree
}

/// A coordinator's workspace for that worktree of that repository.
fn space(home: &Home, id: &str, tree: &str, repo: &str) {
    let of = json!({"is_linked_worktree": true, "repo_key": home.path(repo).join(".git"), "checkout_path": tree});
    home.adds("workspaces", &json!({"workspace_id": id, "label": "coordinator", "agent_status": "idle", "worktree": of}));
}

/// A conversation on disk, c1, which the one in that worktree had.
fn chat(home: &Home, tree: &str, name: &str) {
    let project: String = tree.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let (title, user) = (json!({"type": "custom-title", "customTitle": name}), json!({"type": "user", "cwd": tree}));
    home.write(&format!("home/.claude/projects/{project}/c1.jsonl"), &format!("{title}\n{user}\n"));
}

#[track_caller]
fn nothing_started(home: &Home) {
    [" create ", "worktree open", "agent start"].iter().for_each(|call| home.not_called(call));
}

#[track_caller]
fn both_started(home: &Home) {
    ["app-coord", "app-general"].iter().for_each(|name| home.called(&format!("agent start {name} ")));
}

/// What herdr runs for the key, as it says where the user is.
#[track_caller]
fn key(home: &Home, context: &str) -> Said {
    let mut heel = home.script("bin/heel", &["open"]);
    heel.envs([("HERDR_PLUGIN_ID", "heel"), ("HERDR_PLUGIN_ACTION_ID", "open"), ("HERDR_PLUGIN_CONTEXT_JSON", context)]);
    let said = home.ends(&mut heel);
    assert_eq!(said.status, Some(0), "{said:#?}");
    said
}

fn is_in(folder: &str) -> String {
    json!({"focused_pane_cwd": folder, "workspace_cwd": "/"}).to_string()
}

/// What then runs in the small window.
fn window(home: &Home) -> Terminal {
    let its = [("HERDR_PLUGIN_ID", "heel"), ("HERDR_PLUGIN_ENTRYPOINT_ID", "open")];
    home.sets.borrow_mut().extend(its.map(|(name, value)| (name.into(), value.into())));
    Terminal::runs(home, &home.script("bin/heel", &["open"]), "")
}

/// The same, until it has asked that and got that answer.
#[track_caller]
fn answered(home: &Home, question: &str, answer: &str) -> Terminal {
    let mut it = window(home);
    it.draws(question);
    it.types(answer);
    it
}

#[track_caller]
fn heel(home: &Home, status: i32, words: &[&str]) -> Said {
    let said = home.ends(&mut home.script("bin/heel", &[&["open"], words].concat()));
    assert_eq!(said.status, Some(status), "{words:?}: {said:#?}");
    said
}

// --- The key, and typed ---

#[test]
fn a_running_one_is_gone_to() {
    let home = first_time();
    running(&home);
    // From a topic of the same project.
    let topic = home.tree("feat/x");
    key(&home, &is_in(topic.to_str().unwrap()));
    home.called("agent focus p-w1");
    home.not_called("plugin pane");
    nothing_started(&home);
    home.write("fake/calls", "");
    heel(&home, 0, &[]);
    home.called("agent focus p-w1");
}

#[test]
fn the_key_opens_the_window_if_none_runs() {
    let home = first_time();
    fs::create_dir(home.path("code/app/src")).unwrap();
    key(&home, &is_in(&format!("{}/src", repo(&home))));
    home.called(&format!("herdr plugin pane open --plugin heel --entrypoint open --cwd {}\n", repo(&home)));
    nothing_started(&home);
}

#[test]
fn the_first_time_the_settings_are_the_question() {
    let home = first_time();
    let left = |key: &str| {
        let mut it = window(&home);
        it.shows(TABLE);
        it.types(key);
        ends(it, 0)
    };
    lacks(&left("q"), &[TO_CLOSE, "Start one?"]);
    nothing_started(&home);
    lacks(&left("\r"), &["Start one?"]);
    both_started(&home);
}

/// Not even where the table can't be shown.
#[test]
fn nothing_starts_without_a_yes() {
    let home = first_time();
    has_no_table(&home);
    has(&ends(answered(&home, START_ONE, "n\r"), 0), &["can't be shown now", "Nothing was started."]);
    nothing_started(&home);
}

#[test]
fn with_settings_the_window_asks_itself() {
    let home = with_settings();
    let all = ends(answered(&home, START_ONE, "n\r"), 0);
    has(&all, &["There is no coordinator for app yet", "Nothing was started."]);
    nothing_started(&home);
    ends(answered(&home, START_ONE, "\r"), 0);
    both_started(&home);
}

#[test]
fn without_a_repository_only_a_yes_starts_one() {
    let home = first_time();
    home.goes_to("plain");
    has(&ends(answered(&home, "[y/N]", "\r"), 0), &["has no repository", "Nothing was started."]);
    nothing_started(&home);
}

#[test]
fn one_that_was_closed_comes_back_without_a_question() {
    let home = first_time();
    home.tree("app-coord");
    lacks(&ends(window(&home), 0), &["Start one?"]);
    home.called(&format!("worktree open --cwd {} --branch app-coord", repo(&home)));
    home.called("agent start app-coord ");
    home.not_called(" create ");
}

#[test]
fn what_goes_wrong_stays_until_its_read() {
    let home = first_time();
    home.tree("app-coord");
    home.tree("web-coord");
    let mut it = window(&home);
    it.draws(TO_CLOSE);
    assert_eq!(it.status(), None, "it's gone already");
    it.types("\r");
    has(&ends(it, 1), &["more than one coordinator"]);
    nothing_started(&home);
}

#[test]
fn typed_without_a_terminal_it_starts_nothing() {
    let home = first_time();
    heel(&home, 1, &[]).has(&format!("no coordinator of {} runs", repo(&home)));
    heel(&home, 2, &["--nonsense"]);
    heel(&home, 2, &["one", "two"]);
    heel(&home, 1, &["nowhere"]).has("can't open the folder");
    nothing_started(&home);
}

/// As after an update, whose program isn't there yet. Fetching it can take a while and go wrong, which nobody sees in the background.
#[test]
fn without_the_program_the_window_says_why() {
    let home = first_time();
    fs::create_dir(home.path("code/app/src")).unwrap();
    home.has_no_program();
    home.has_command("curl", "#!/bin/sh\nexit 37\n"); // as of a file:// that isn't there
    let source = format!("{}/src", repo(&home));
    key(&home, &is_in(&source));
    home.called(&format!("herdr plugin pane open --plugin heel --entrypoint open --cwd {source}\n"));
    key(&home, "{\"focused").lacks("jq:");
    home.called(&format!("herdr plugin pane open --plugin heel --entrypoint open --cwd {}\n", home.path("home").display()));
    heel(&home, 1, &[]).lacks(TO_CLOSE);
    let mut it = window(&home);
    it.draws(TO_CLOSE);
    assert_eq!(it.status(), None, "it's gone already");
    it.types("\r");
    has(&ends(it, 1), &["it isn't published yet"]);
    nothing_started(&home);
}

// --- /heel ---

/// Without a terminal, as Claude runs it.
#[track_caller]
fn slash_heel(home: &Home, status: i32) -> Said {
    let said = home.ends(&mut home.script("skills/heel/start.sh", &[]));
    assert_eq!(said.status, Some(status), "{said:#?}");
    said
}

#[test]
fn slash_heel_sets_the_project_up_the_first_time() {
    let home = first_time();
    slash_heel(&home, 0).has("coordinator app (app-coord in herdr): workspace wNew");
    both_started(&home);
}

/// And its namesake in another project is left alone: with two repositories in folders of the same name, both coordinators are app-coord.
#[test]
fn slash_heel_only_points_to_a_running_one() {
    let home = first_time();
    running(&home);
    let complete = ["already complete", "app-coord runs in herdr workspace coordinator (w1), and is app on the phone"];
    let said = slash_heel(&home, 0);
    complete.iter().for_each(|words| _ = said.has(words));
    let (other, tree) = (home.path("other/app"), home.path("other/wt").to_str().unwrap().to_owned());
    home.git(&format!("clone -q {} {}", home.path("origin.git").display(), other.display()));
    home.git(&format!("-C {} worktree add -q -b app-coord {tree} origin/main", other.display()));
    space(&home, "w2", &tree, "other/app");
    home.adds("panes", &json!({"pane_id": "p2", "workspace_id": "w2", "cwd": tree, "runs": ""}));
    chat(&home, &tree, "app");
    let said = slash_heel(&home, 0);
    complete.iter().for_each(|words| _ = said.has(words));
    said.lacks("w2");
    nothing_started(&home);
}

/// The size of the one that it's typed in isn't meant for this one.
#[test]
fn slash_heel_opens_a_closed_workspace_again() {
    let home = first_time();
    let tree = home.tree("app-coord");
    chat(&home, tree.to_str().unwrap(), "app");
    for name in ["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"] {
        home.sets.borrow_mut().insert(name.into(), "120000".into());
    }
    slash_heel(&home, 0).has("app-coord runs in herdr workspace coordinator (w-coordinator)");
    home.called(&format!("worktree open --cwd {} --branch app-coord --label coordinator --no-focus", repo(&home)));
    home.called("--resume c1");
    home.called("tab rename wNew:t1 coordinator");
    home.not_called(" create ");
    assert!(!home.path("fake/compact-env").exists(), "{}", home.text_of("fake/compact-env"));
}

#[test]
fn slash_heel_makes_no_repository_and_no_commit() {
    let home = first_time();
    home.goes_to("plain");
    slash_heel(&home, 1).has(&format!("heel --no-repo <name> {}", home.path("plain").display()));
    assert!(!home.path("plain/.git").exists(), "it made a repository");
    home.git("init -q");
    slash_heel(&home, 1).has("has no commit yet");
    nothing_started(&home);
}

/// With this, the description is in no session's context either.
#[test]
fn only_the_user_can_type_slash_heel() {
    let skill = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/heel/SKILL.md")).unwrap();
    assert!(skill.lines().any(|line| line == "disable-model-invocation: true"), "Claude could start it");
}
