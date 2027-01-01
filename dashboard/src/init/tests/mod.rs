//! `heel init` and `heel <name>` in a made-up herdr. In a real terminal and with the real git, they are in dashboard/tests/program/init.rs.

mod claude;
mod first;
mod words;

use super::{init, By, Last};
use crate::resume::Said;
use crate::start::Stop;
use crate::world::{and, World};
use serde_json::{json, Deserializer, Value};
use std::fs;

/// The project app, which Claude Code and the user know, in a herdr that this runs in.
fn herdr() -> World {
    let w = World::new();
    w.state().sets.insert("HERDR_ENV", "1".to_owned());
    w.write("heel/coordinator.md", "role\n");
    fs::create_dir_all(app(&w)).unwrap();
    knows(&w, &app(&w));
    for script in ["open.sh", "status-line.sh"] {
        w.script(&format!("heel/dashboard/{script}"), "#!/bin/sh\necho '{\"statusLine\": {}}'\n");
    }
    w.settings("- Review: skim");
    w
}

/// The same, where someone types the command in a terminal.
fn terminal() -> World {
    let w = herdr();
    w.with("terminal");
    w
}

fn app(w: &World) -> String {
    w.folder().join("code/app").to_string_lossy().into_owned()
}

/// A folder that is in no repository.
fn plain(w: &World, name: &str) -> String {
    let folder = w.folder().join(name).to_string_lossy().into_owned();
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Claude Code trusts only that folder.
fn knows(w: &World, folder: &str) {
    let notes = json!({"hasCompletedOnboarding": true, "projects": {folder: {"hasTrustDialogAccepted": true}}});
    w.write(".claude.json", &notes.to_string());
}

/// A coordinator app runs in w1, with all it needs, but for what is beside it.
fn running(w: &World) -> String {
    let folder = tree(w, "app-coord");
    w.space("w1", "app-coord");
    let argv = ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"];
    let pane = json!({"pane_id": "p1", "workspace_id": "w1", "tab_id": "w1:t1", "cwd": folder, "runs": "", "agent": "claude",
        "agent_status": "idle", "pid": 4000, "argv": argv, "rect": {"x": 0, "y": 0, "width": 300, "height": 80}});
    w.list("panes").push(pane);
    let agent = json!({"name": "app-coord", "pane_id": "p1", "workspace_id": "w1", "agent_status": "idle", "cwd": folder});
    w.list("agents").push(agent);
    folder
}

/// The folder of a branch's worktree.
fn tree(w: &World, branch: &str) -> String {
    let folder = w.tree(branch);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A conversation on disk, with that name.
fn chat(w: &World, folder: &str, name: &str) {
    let project: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let lines = [json!({"type": "custom-title", "customTitle": name}), json!({"type": "user", "cwd": folder})];
    w.write(&format!(".claude/projects/{project}/c1.jsonl"), &lines.map(|line| format!("{line}\n")).concat());
}

/// How it ends, and all that it says.
fn heel(by: By, words: &[&str]) -> (Result<Last, i32>, String) {
    let mut said = Said::new(false);
    let ended = init(by, words, &mut said).map_err(|Stop(why, status)| {
        said.lines.extend(Some(why).filter(|why| !why.is_empty()));
        status
    });
    (ended, said.lines.join("\n"))
}

#[track_caller]
fn starts(by: By, words: &[&str]) -> String {
    let (ended, said) = heel(by, words);
    assert_eq!(ended, Ok(Last::Ends), "{said}");
    said
}

/// It ends with status 1, and nothing has been opened or started.
#[track_caller]
fn refuses(w: &World, by: By, words: &[&str]) -> String {
    let (ended, said) = heel(by, words);
    assert_eq!(ended, Err(1), "{said}");
    nothing_started(w);
    said
}

#[track_caller]
fn has(said: &str, texts: &[&str]) {
    for text in texts {
        assert!(said.contains(text), "not there: {text}\n{said}");
    }
}

#[track_caller]
fn lacks(said: &str, texts: &[&str]) {
    for text in texts {
        assert!(!said.contains(text), "there: {text}\n{said}");
    }
}

fn calls(w: &World, text: &str) -> Vec<String> {
    w.calls().into_iter().filter(|call| call.contains(text)).collect()
}

#[track_caller]
fn called(w: &World, texts: &[&str]) {
    for text in texts {
        assert!(!calls(w, text).is_empty(), "not called: {text}\n{}", w.calls().join("\n"));
    }
}

#[track_caller]
fn not_called(w: &World, texts: &[&str]) {
    for text in texts {
        assert_eq!(calls(w, text), [""; 0], "called: {text}");
    }
}

#[track_caller]
fn nothing_started(w: &World) {
    not_called(w, &[" create ", "worktree open", "agent start", "agent prompt", "herdr server"]);
}

/// From here on, only new calls are there.
fn anew(w: &World) {
    w.says("calls", "");
}

/// The settings that the Claude of that one was started with, in its command.
#[track_caller]
fn given(w: &World, who: &str) -> Value {
    let call = calls(w, &format!("herdr agent start {who} ")).pop().unwrap_or_else(|| panic!("{who} wasn't started"));
    let (_, settings) = call.split_once(" --settings ").unwrap();
    Deserializer::from_str(settings).into_iter().next().unwrap().unwrap()
}

/// What comes behind the settings in that command.
#[track_caller]
fn behind(w: &World, who: &str) -> String {
    let call = calls(w, &format!("herdr agent start {who} ")).pop().unwrap_or_else(|| panic!("{who} wasn't started"));
    let (_, settings) = call.split_once(" --settings ").unwrap();
    let mut all = Deserializer::from_str(settings).into_iter::<Value>();
    all.next().unwrap().unwrap();
    settings[all.byte_offset()..].trim().to_owned()
}

fn project_settings(w: &World) -> String {
    fs::read_to_string(w.folder().join("heel/projects/app.md")).unwrap_or_default()
}

/// The lines in there that set something.
fn set(w: &World) -> Vec<String> {
    project_settings(w).lines().filter(|line| line.starts_with("- ")).map(str::to_owned).collect()
}

// --- What it starts ---

#[test]
fn by_name_it_starts_one_coordinator() {
    let w = herdr();
    w.state().missing.push("jq"); // that is only init's to say
    let folder = w.folder().join(".herdr/worktrees/app/web-coord").to_string_lossy().into_owned();
    let said = starts(By::Name, &["web", &app(&w)]);
    assert_eq!(
        said,
        format!(
            "coordinator web (web-coord in herdr): workspace wNew, pane pNew, branch web-coord from main, {folder}, permissions auto\n\
             settings: {}/heel/projects/app.md",
            w.folder().display()
        )
    );
    let app = app(&w);
    called(
        &w,
        &[
            &format!("herdr worktree create --cwd {app} --branch web-coord --base main --label web-coord --no-focus"),
            "herdr agent start web-coord --kind claude --pane pNew --timeout 60000 -- --remote-control web --name web --permission-mode auto \
             --append-system-prompt-file ",
            "herdr agent prompt web-coord You have just been started",
        ],
    );
    not_called(&w, &["herdr agent start web-general", "agent focus", "workspace create", "herdr worktree list"]);
    assert_eq!(set(&w), ["- Review: skim"], "it wrote settings nobody asked for");
    // One that is called like it in herdr too, and with the one that is in the way of another.
    has(&starts(By::Name, &["two-coord", &app]), &["coordinator two-coord (two-coord in herdr): "]);
    w.list("agents").push(json!({"name": "web-coord"}));
    has(&heel(By::Name, &["web", &app]).1, &["a live herdr agent is already named web-coord"]);
}

#[test]
fn in_a_plain_folder_it_works_there() {
    let w = herdr();
    let desk = plain(&w, "desk");
    let said = starts(By::Name, &["--no-repo", "desk", &desk]);
    assert_eq!(
        said,
        format!("coordinator desk (desk-coord in herdr): workspace wNew, pane pNew, {desk}, in place, permissions auto")
    );
    called(&w, &[&format!("workspace create --cwd {desk} --label desk-coord --no-focus"), "report --no-repo", "usage --no-repo"]);
    // init knows it by itself. A repository can be left alone too.
    has(
        &starts(By::Init, &[&desk]),
        &[&format!("general desk-general: workspace wNew, pane pNew, {desk}, in place"), "coordinator desk ("],
    );
    anew(&w);
    // Also one inside a repository, though herdr says the whole checkout.
    let notes = plain(&w, "code/app/notes");
    w.says("checkout", &app(&w));
    has(&starts(By::Name, &["--no-repo", "notes", &notes]), &[&format!("pane pNew, {notes}, in place")]);
    w.without("checkout");
    anew(&w);
    has(&starts(By::Init, &[&app(&w), "--no-repo"]), &["coordinator app (", ", in place"]);
    not_called(&w, &["worktree create"]);
    called(&w, &["--label app-coord ", "--label app-general "]);
}

#[test]
fn init_starts_both_in_their_places() {
    let w = herdr();
    let said = starts(By::Init, &[&app(&w)]);
    let folder = |who: &str| w.folder().join(".herdr/worktrees/app").join(who).to_string_lossy().into_owned();
    let place = |who: &str| format!("workspace wNew, pane pNew, branch {who} from main, {}", folder(who));
    let settings = w.folder().join("heel/projects/app.md");
    assert_eq!(
        said.lines().collect::<Vec<_>>(),
        [
            format!("general app-general: {}", place("app-general")),
            format!("coordinator app (app-coord in herdr): {}, permissions auto", place("app-coord")),
            format!("settings: {}", settings.display()),
        ]
    );
    // herdr groups them below the project, and each has its first tab's name.
    called(&w, &["--branch app-coord --base main --label coordinator ", "--branch app-general --base main --label general "]);
    assert_eq!(calls(&w, "tab rename"), ["herdr tab rename wNew:t1 coordinator", "herdr tab rename wNew:t1 general"]);
    not_called(&w, &["agent prompt app-general", "agent focus"]);
    // Of a project without a workspace in herdr, that is opened first.
    assert_eq!(calls(&w, "workspace create"), [""; 0]);
    let first = |what: &str| w.calls().iter().position(|call| call.contains(what)).unwrap();
    assert!(first("agent prompt app-coord") < first("--branch app-general"));
    let without = herdr();
    has(&starts(By::Init, &[&app(&without), "--no-general"]), &["coordinator app ("]);
    not_called(&without, &["--branch app-general", "agent start app-general"]);
}

/// The worktrees hang off the project's own workspace, so if that isn't open yet, it is before theirs.
#[test]
fn a_project_without_a_workspace_in_herdr_gets_one_first() {
    let w = herdr();
    let none = json!({"result": {"worktrees": [{"is_linked_worktree": false, "open_workspace_id": null}]}});
    w.says("herdr-says", &format!("worktree list --cwd {}\n0\n{none}\n", app(&w)));
    has(&starts(By::Init, &[&app(&w)]), &["coordinator app (app-coord in herdr)", "general app-general"]);
    let first = format!("herdr workspace create --cwd {} --label app --no-focus", app(&w));
    assert_eq!(calls(&w, "workspace create"), [first.as_str()]);
    let calls = w.calls();
    let is_at = |what: &str| calls.iter().position(|call| call.contains(what)).unwrap();
    assert!(is_at(&first) < is_at("--branch app-coord --base main"), "{calls:?}");
}

#[test]
fn a_topics_worktree_is_the_same_project() {
    let w = herdr();
    w.new_branch("feat/x");
    let topic = tree(&w, "feat/x");
    has(&starts(By::Init, &[&topic, "--no-general"]), &["coordinator app ("]);
    called(&w, &[&format!("worktree create --cwd {} --branch app-coord", app(&w))]);
}

#[test]
fn a_repository_that_was_made_here_begins_at_its_own_branch() {
    let w = herdr();
    w.with("no-remote");
    has(&starts(By::Init, &[&app(&w), "--no-general"]), &["branch app-coord from main"]);
}

/// Before anything is created, so that it doesn't stop with half of it up.
#[test]
fn what_is_in_the_way_is_said_first() {
    let w = herdr();
    let app = app(&w);
    w.new_branch("app-general");
    has(
        &refuses(&w, By::Init, &[&app]),
        &["branch app-general already exists in ", "(--no-general starts just the coordinator)"],
    );
    w.list("agents").push(json!({"name": "app-general"}));
    has(&refuses(&w, By::Init, &[&app]), &["a live herdr agent is already named app-general (--no-general starts just"]);
    w.new_branch("web-coord");
    has(&refuses(&w, By::Name, &["web", &app]), &["branch web-coord already exists in "]);
    has(&starts(By::Init, &[&app, "--no-general"]), &["coordinator app ("]);
}

#[test]
fn what_herdr_says_is_passed_on() {
    let w = herdr();
    w.says("start-errors", "no room for it\n");
    let (ended, said) = heel(By::Init, &[&app(&w)]);
    assert_eq!(ended, Err(1));
    let why = "Claude didn't come up ready in pane pNew (a trust or approval prompt?); check it in a terminal with: herdr agent read app-coord";
    assert_eq!(said, format!("no room for it\n{why}"));
    not_called(&w, &["agent prompt", "--branch app-general", "pane split"]);
    // The general session's.
    let w = herdr();
    let desk = plain(&w, "desk");
    w.says("start-errors", "\nnot this one\n");
    let (ended, said) = heel(By::Init, &[&desk]);
    assert_eq!(ended, Err(1), "{said}");
}

#[test]
fn a_tab_that_cant_be_named_stops_nothing() {
    let w = herdr();
    w.with("tab-rename-fails");
    has(&starts(By::Init, &[&app(&w)]), &["couldn't name the tab coordinator", "couldn't name the tab general"]);
    called(&w, &["agent prompt app-coord", "agent start app-general"]);
}

// --- Beside it ---

/// Exactly the calls that open the dashboard there, in order.
#[track_caller]
fn has_dashboard(w: &World, folder: &str, flag: &str) {
    let its = ["split", "rename", "run", "swap", "close"].map(|what| format!("herdr pane {what}"));
    let done: Vec<String> = w.calls().into_iter().filter(|call| its.iter().any(|one| call.starts_with(one))).collect();
    assert_eq!(
        done,
        [
            format!("herdr pane split pNew --direction right --ratio 0.55 --cwd {folder} --no-focus"),
            "herdr pane rename p1 report".to_owned(),
            format!("herdr pane run p1 ~/.local/bin/heel report{flag}"),
            format!("herdr pane split p1 --direction down --ratio 0.7 --cwd {folder} --no-focus"),
            "herdr pane rename p2 usage".to_owned(),
            format!("herdr pane run p2 ~/.local/bin/heel usage{flag}"),
        ]
    );
}

#[test]
fn a_coordinator_has_its_dashboard_before_its_first_message_and_general_has_none() {
    let w = herdr();
    starts(By::Init, &[&app(&w)]);
    has_dashboard(&w, &w.folder().join(".herdr/worktrees/app/app-coord").to_string_lossy(), "");
    let last = w.calls().into_iter().rfind(|call| call.contains("pane run") || call.contains("agent prompt"));
    assert!(last.unwrap().contains("agent prompt"));
    let w = herdr();
    let desk = plain(&w, "desk");
    starts(By::Name, &["--no-repo", "desk", &desk]);
    has_dashboard(&w, &desk, " --no-repo");
}

#[test]
fn without_all_of_its_dashboard_it_starts_all_the_same() {
    for fails in ["1", "2"] {
        let w = herdr();
        w.says("split-fails", fails);
        has(
            &starts(By::Name, &["web", &app(&w)]),
            &["heel: web-coord is up, but its dashboard didn't open completely", "coordinator web ("],
        );
        called(&w, &["agent prompt web-coord"]);
        assert_eq!(calls(&w, "herdr pane split").len().to_string(), fails);
    }
    let w = herdr();
    fs::remove_file(w.folder().join("heel/dashboard/open.sh")).unwrap();
    has(
        &starts(By::Name, &["web", &app(&w)]),
        &["no dashboard beside web-coord", "run Heel's install.sh again", "coordinator web ("],
    );
    not_called(&w, &["pane split"]);
}

// --- One that is there already ---

#[test]
fn a_second_time_it_brings_you_back() {
    let w = terminal();
    let folder = running(&w);
    chat(&w, &folder, "app");
    w.new_branch("app-general");
    let said = starts(By::Init, &[&app(&w), "--review", "none"]);
    has(&said, &["✓ the coordinator", "the settings in this command weren't used"]);
    not_called(&w, &["agent start app-coord ", "agent prompt"]);
    called(&w, &["pane split p1"]); // what was missing beside it
    assert_eq!((shown(&w), set(&w)), (vec!["app-coord".to_owned()], vec!["- Review: skim".to_owned()]));
}

/// Which agents or panes herdr was asked to show.
fn shown(w: &World) -> Vec<String> {
    let told = w.list("told");
    let focus = told.iter().filter(|request| request["method"] == "agent.focus");
    focus.map(|request| request["params"]["target"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn one_that_was_stopped_halfway_is_finished() {
    let w = terminal();
    running(&w);
    has(&starts(By::Init, &[&app(&w)]), &["✓ the coordinator\n✓ general, for questions that aren't tasks"]);
    called(&w, &["herdr agent prompt app-coord You have just been started", "herdr agent start app-general "]);
    not_called(&w, &["agent start app-coord "]);
    // Only for someone who types it: /heel is about the coordinator.
    let w = herdr();
    running(&w);
    has(&starts(By::Init, &[&app(&w)]), &["already complete"]);
    not_called(&w, &["agent start", "agent prompt", " create "]);
    assert_eq!(shown(&w), [""; 0]);
}

/// With a conversation that isn't where it's looked for, as with a CLAUDE_CONFIG_DIR.
#[test]
fn one_that_was_spoken_to_gets_no_second_first_message() {
    let w = terminal();
    running(&w);
    w.new_branch("app-general");
    let mut agents = w.list("agents");
    agents[0] = and(agents[0].take(), json!({"completion_seq": 7}));
    drop(agents);
    starts(By::Init, &[&app(&w)]);
    not_called(&w, &["agent prompt"]);
}

#[test]
fn a_general_session_without_its_claude_comes_back() {
    let w = terminal();
    let folder = running(&w);
    chat(&w, &folder, "app");
    w.space("w2", "app-general");
    let general = tree(&w, "app-general");
    w.list("panes").push(json!({"pane_id": "p2", "workspace_id": "w2", "tab_id": "w2:t1", "cwd": general, "runs": ""}));
    starts(By::Init, &[&app(&w)]);
    called(&w, &["herdr agent start app-general --kind claude --pane p2"]);
    not_called(&w, &["pane close p2", " create "]);
}

/// Another one could be started beside it.
#[test]
fn where_it_cant_be_told_whether_there_is_one_nothing_starts() {
    let w = herdr();
    w.says("no-list", "workspace.list");
    let (ended, said) = heel(By::Init, &[&app(&w)]);
    assert_eq!(ended, Err(1), "{said}");
    nothing_started(&w);
    let w = herdr();
    w.with("no-trees");
    refuses(&w, By::Init, &[&app(&w)]);
}
