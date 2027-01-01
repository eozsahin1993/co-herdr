//! `heel open` and /heel in a made-up herdr. In a real terminal, and with the `heel init` that they go on with, they are in
//! tests/test-open.sh and tests/test-start-skill.sh.

use super::logic::{call, folder_in, is_yes, By, Project, Wrong};
use super::{brings_back, in_claude, open, Last};
use crate::order::tests::{other, ours, sidebar};
use crate::resume::Said;
use crate::start::Stop;
use crate::world::{and, World};
use serde_json::{json, Value};
use std::fs;

/// The project app, in a herdr that this runs in.
fn herdr() -> World {
    let w = World::new();
    w.state().sets.insert("HERDR_ENV", "1".to_owned());
    w.write("heel/coordinator.md", "role\n");
    fs::create_dir_all(app(&w)).unwrap();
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

/// A branch with its worktree. Its folder.
fn worktree(w: &World, branch: &str) -> String {
    w.new_branch(branch);
    let folder = w.tree(branch);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// The same with its workspace, called like it, and a shell in the pane p-<workspace>.
fn space(w: &World, id: &str, branch: &str) -> String {
    w.space(id, branch);
    let folder = w.tree(branch);
    fs::create_dir_all(&folder).unwrap();
    pane(w, id, &folder, json!({}));
    folder
}

/// One that isn't in a worktree.
fn other_space(w: &World, id: &str, label: &str, folder: &str) {
    let git = json!({"is_linked_worktree": false, "repo_key": format!("{folder}/.git"), "checkout_path": folder});
    w.list("workspaces").push(json!({"workspace_id": id, "label": label, "worktree": git}));
    pane(w, id, folder, json!({}));
}

fn pane(w: &World, space: &str, folder: &str, more: Value) {
    let rect = json!({"x": 0, "y": 0, "width": 300, "height": 80});
    let new = json!({"pane_id": format!("p-{space}"), "workspace_id": space, "tab_id": format!("{space}:t1"), "cwd": folder, "runs": "",
        "agent_status": "unknown", "rect": rect});
    w.list("panes").push(and(new, more));
}

/// A complete coordinator runs in the pane of that workspace.
fn runs(w: &World, space: &str) {
    let argv = ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"];
    let its = json!({"agent": "claude", "agent_status": "idle", "pid": 4000, "argv": argv});
    let id = format!("p-{space}");
    let mut panes = w.list("panes");
    let pane = panes.iter_mut().find(|pane| pane["pane_id"] == id.as_str()).unwrap();
    *pane = and(pane.take(), its);
}

/// A conversation on disk, c1, with that name.
fn chat(w: &World, folder: &str, name: &str) {
    let project: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let lines = [json!({"type": "custom-title", "customTitle": name}), json!({"type": "user", "cwd": folder})];
    w.write(&format!(".claude/projects/{project}/c1.jsonl"), &lines.map(|line| format!("{line}\n")).concat());
}

fn is_in(w: &World, folder: &str) {
    w.state().folder = Some(folder.to_owned());
}

/// What /heel does, and all that it says.
fn slash_heel(words: &[&str]) -> (Result<Last, i32>, String) {
    let mut said = Said::new(false);
    let ended = in_claude(words, &mut said).map_err(|Stop(why, status)| {
        said.lines.extend(Some(why).filter(|why| !why.is_empty()));
        status
    });
    (ended, said.lines.join("\n"))
}

#[track_caller]
fn passes() -> String {
    let (ended, said) = slash_heel(&[]);
    assert_eq!(ended, Ok(Last::Ends), "{said}");
    said
}

#[track_caller]
fn stops(words: &[&str]) -> String {
    let (ended, said) = slash_heel(words);
    assert_eq!(ended, Err(1), "{said}");
    said
}

fn init(folder: &str) -> Last {
    Last::Becomes(vec!["init".to_owned(), folder.to_owned()])
}

/// How it goes on, or what it says and its status.
fn heel_open(words: &[&str], by: &By) -> Result<Last, (String, i32)> {
    open(words, by).map_err(|Stop(why, status)| (why, status))
}

#[track_caller]
fn has(said: &str, texts: &[&str]) {
    for text in texts {
        assert!(said.contains(text), "not there: {text}\n{said}");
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
fn nothing_started(w: &World) {
    for text in [" create ", "worktree open", "agent start", "heel init"] {
        assert_eq!(calls(w, text), [""; 0]);
    }
}

/// Which agents or panes herdr was asked to show.
fn shown(w: &World) -> Vec<String> {
    let told = w.list("told");
    let focus = told.iter().filter(|request| request["method"] == "agent.focus");
    focus.map(|request| request["params"]["target"].as_str().unwrap().to_owned()).collect()
}

// --- What it decides by ---

#[test]
fn it_takes_one_folder() {
    assert_eq!(call(&[]), Ok(None));
    assert_eq!(call(&["a"]), Ok(Some("a")));
    assert_eq!(call(&["--nonsense"]), Err(Wrong::Unknown("--nonsense")));
    assert_eq!(call(&["one", "two"]), Err(Wrong::Second("two")));
    let _w = herdr();
    assert_eq!(heel_open(&["-x"], &By::Typed), Err(("there is no flag -x. See: heel help open".to_owned(), 2)));
    let second = "open takes one folder, not also two. See: heel help open";
    assert_eq!(heel_open(&["one", "two"], &By::Typed), Err((second.to_owned(), 2)));
    for (folder, by) in [("/no/where", By::Typed), ("", By::Key(None)), ("/no/where", By::Key(Some("/no/where".to_owned())))] {
        let words = if by == By::Typed { vec![folder] } else { vec![] };
        assert_eq!(heel_open(&words, &by), Err((format!("can't open the folder {folder}"), 1)));
    }
}

#[test]
fn herdr_says_which_folder_the_user_is_in() {
    let both = json!({"focused_pane_cwd": "/a", "workspace_cwd": "/"});
    for (context, folder) in [
        (both.to_string(), Some("/a")),
        (json!({"focused_pane_cwd": null, "workspace_cwd": "/b"}).to_string(), Some("/b")),
        ("{}".to_owned(), None),
        ("null".to_owned(), None),
        ("no".to_owned(), None),
    ] {
        assert_eq!(folder_in(&context).as_deref(), folder, "{context}");
    }
}

#[test]
fn only_a_yes_is_one() {
    for yes in ["y", "Y", " yes \n", "YES"] {
        assert!(is_yes(Some(yes), false));
    }
    assert!(is_yes(Some("\n"), true) && !is_yes(Some("\n"), false));
    for no in [Some("n"), Some("no"), Some("yess"), Some("sure"), None] {
        assert!(!is_yes(no, true), "{no:?}");
    }
}

#[test]
fn a_project_is_where_its_git_folder_is() {
    for (common, folder) in [("/a/b/.git", "/a/b"), ("/a/b.git", "/a"), ("/.git", "/"), ("/", "/")] {
        assert_eq!(Project::folder_of(common), folder, "{common}");
    }
}

// --- One that is there ---

#[test]
fn a_running_one_is_only_pointed_to() {
    let w = herdr();
    space(&w, "w1", "app-coord");
    w.list("workspaces")[0]["label"] = json!("coordinator");
    runs(&w, "w1");
    let said = passes();
    has(&said, &["already complete", "app-coord runs in herdr workspace coordinator (w1), and is app on the phone"]);
    nothing_started(&w);
    // heel open goes there, by the key too.
    assert_eq!(heel_open(&[], &By::Key(Some(app(&w)))), Ok(Last::Ends));
    assert_eq!(heel_open(&[&app(&w)], &By::Typed), Ok(Last::Ends));
    assert_eq!(shown(&w), ["p-w1", "p-w1"]);
    nothing_started(&w);
}

#[test]
fn it_finds_one_with_another_name_from_a_topics_worktree() {
    let w = herdr();
    space(&w, "w1", "web-coord");
    runs(&w, "w1");
    let topic = worktree(&w, "feat/x");
    is_in(&w, &topic);
    has(&passes(), &["web-coord runs in herdr workspace web-coord (w1), and is web on the phone"]);
    assert_eq!(heel_open(&[], &By::Typed), Ok(Last::Ends));
    assert_eq!(shown(&w), ["p-w1"]);
    nothing_started(&w);
}

#[test]
fn one_in_the_folder_itself_counts() {
    let w = herdr();
    other_space(&w, "w1", "desk-coord", &app(&w));
    runs(&w, "w1");
    has(&passes(), &["desk-coord runs in herdr workspace desk-coord (w1)"]);
    // And in a folder without a repository.
    let desk = plain(&w, "desk");
    other_space(&w, "w2", "notes-coord", &desk);
    runs(&w, "w2");
    is_in(&w, &desk);
    let said = passes();
    has(&said, &["notes-coord runs in"]);
    assert!(!said.contains("desk-coord"), "{said}");
    nothing_started(&w);
}

/// As in a clone of a repo called my-coord: its own workspace is labeled like a coordinator's.
#[test]
fn a_repo_named_coord_isnt_taken_for_a_coordinator() {
    let w = herdr();
    w.goes_to("my-coord");
    let folder = plain(&w, "code/my-coord");
    other_space(&w, "w1", "my-coord", &folder);
    assert_eq!(slash_heel(&[]), (Ok(init(&folder)), String::new()));
}

#[test]
fn another_projects_coordinator_doesnt_count() {
    let w = herdr();
    let folder = space(&w, "w1", "app-coord");
    w.list("workspaces")[0]["worktree"]["repo_key"] = json!("/other/.git");
    runs(&w, "w1");
    // Nor one without a repository that works somewhere else.
    other_space(&w, "w2", "web-coord", &plain(&w, "other"));
    runs(&w, "w2");
    // This one's worktree is only there for the workspace.
    fs::remove_dir_all(folder).unwrap();
    assert_eq!(slash_heel(&[]), (Ok(init(&app(&w))), String::new()));
    assert_eq!(heel_open(&[], &By::Key(Some(app(&w)))), Ok(Last::Ends));
    assert_eq!(shown(&w), [""; 0]);
    called(&w, &["plugin pane open"]);
}

#[test]
fn one_without_its_claude_is_resumed() {
    let w = herdr();
    let folder = space(&w, "w1", "app-coord");
    chat(&w, &folder, "app");
    has(&passes(), &["app-coord: back, with its conversation, as app on the phone", "app-coord runs in"]);
    called(&w, &["--resume c1"]);
}

#[test]
fn one_that_cant_be_resumed_isnt_called_running() {
    let w = herdr();
    space(&w, "w1", "app-coord");
    let said = stops(&[]);
    has(&said, &["heel resume app-coord --fresh"]);
    assert!(!said.contains("runs in herdr"), "{said}");
    nothing_started(&w);
    // heel open may start a new conversation.
    w.with("terminal");
    assert_eq!(heel_open(&[], &By::Typed), Ok(Last::Ends));
    called(&w, &["agent start app-coord "]);
}

#[test]
fn a_closed_workspace_is_opened_again() {
    let w = herdr();
    let folder = worktree(&w, "app-coord");
    chat(&w, &folder, "app");
    let said = passes();
    has(&said, &["app-coord runs in herdr workspace coordinator (w-coordinator)"]);
    let opens = format!("worktree open --cwd {} --branch app-coord --label coordinator --no-focus", app(&w));
    called(&w, &[&opens, "--resume c1"]);
    assert_eq!(calls(&w, " create "), [""; 0]);
    assert!(w.state().forgot.contains(&"CLAUDE_CODE_AUTO_COMPACT_WINDOW".to_owned()));
}

#[test]
fn a_closed_one_without_its_conversation_starts_anew() {
    let w = herdr();
    worktree(&w, "app-coord");
    has(&passes(), &["app-coord: started with a new conversation"]);
    called(&w, &["agent start app-coord "]);
    assert_eq!(calls(&w, "--resume"), [""; 0]);
}

#[test]
fn with_several_closed_it_asks_which() {
    let w = herdr();
    worktree(&w, "app-coord");
    worktree(&w, "web-coord");
    worktree(&w, "app-general");
    let said = stops(&[]);
    has(&said, &["--branch app-coord ", "heel resume web-coord --fresh", "more than one coordinator"]);
    assert!(!said.contains("app-general"), "{said}");
    nothing_started(&w);
    // Whoever says which one gets it.
    let project = Project { folder: app(&w), common: Some(w.common()) };
    let wanted = |who: &str| brings_back(&project, Some(who), true, &mut Said::new(false)).map_err(|Stop(why, _)| why);
    assert_eq!(wanted("none-coord"), Ok(None));
    assert_eq!(wanted("web-coord"), Ok(Some(true)));
    called(&w, &["--branch web-coord "]);
}

#[test]
fn one_whose_worktree_is_gone_isnt_there() {
    let w = herdr();
    fs::remove_dir_all(worktree(&w, "app-coord")).unwrap();
    assert_eq!(slash_heel(&[]).0, Ok(init(&app(&w))));
}

/// Nothing starts as if there was none.
#[test]
fn what_cant_be_told_stops_it() {
    let w = herdr();
    space(&w, "w1", "app-coord");
    w.says("no-list", "workspace.list");
    let said = "not now\nherdr didn't list its workspaces, so nothing was started.";
    assert_eq!(stops(&[]), said);
    w.with("terminal");
    assert_eq!(heel_open(&[], &By::Typed), Err((said.replace('\n', "\nheel: "), 1)));
    w.says("no-list", "pane.list");
    other_space(&w, "w2", "desk-coord", &app(&w));
    assert_eq!(stops(&[]), said);
    w.without("no-list");
    w.list("workspaces").clear();
    w.with("no-trees");
    assert!(stops(&[]).ends_with("\ngit didn't list the worktrees, so nothing was started."));
    nothing_started(&w);
}

/// Else it would ask whether to start one in the folder itself, though the project may have one.
#[test]
fn a_git_that_cant_tell_isnt_taken_for_no_repository() {
    let w = herdr();
    w.with("terminal");
    let refused = "fatal: detected dubious ownership in repository at '/code/app'";
    let too_long = "no answer within 30 seconds";
    for (how, words, why) in [("git-refuses", refused, refused), ("git-hangs", "", too_long)] {
        w.says(how, words);
        let said = format!("git can't tell whether {} is in a repository, so nothing was started: {why}", app(&w));
        assert_eq!(stops(&[]), said);
        for by in [By::Typed, By::Window] {
            assert_eq!(heel_open(&[], &by), Err((said.clone(), 1)));
        }
        w.without("calls");
        assert_eq!(heel_open(&[], &By::Key(Some(app(&w)))), Ok(Last::Ends));
        called(&w, &[&format!("herdr plugin pane open --plugin heel --entrypoint open --cwd {}", app(&w))]);
        w.without(how);
    }
    assert_eq!(w.files().text("asked"), None);
    nothing_started(&w);
}

#[test]
fn a_window_that_opens_late_is_waited_for() {
    let w = herdr();
    w.says("herdr-late", "plugin pane open");
    assert_eq!(heel_open(&[], &By::Key(Some(app(&w)))), Ok(Last::Ends));
}

#[test]
fn one_that_herdr_doesnt_open_is_said() {
    let w = herdr();
    worktree(&w, "app-coord");
    w.says("no-worktree", "it's locked");
    let said = "it's locked\nherdr couldn't open the worktree of app-coord, so nothing was started.";
    assert_eq!(stops(&[]), said);
    w.with("terminal");
    let said = said.replace("\n", "\nheel: ");
    assert_eq!(heel_open(&[], &By::Typed), Err((said, 1)));
}

// --- None yet ---

#[test]
fn the_key_opens_the_window_if_none_runs() {
    let w = herdr();
    let inside = plain(&w, "code/app/src");
    assert_eq!(heel_open(&[], &By::Key(Some(inside))), Ok(Last::Ends));
    called(&w, &[&format!("herdr plugin pane open --plugin heel --entrypoint open --cwd {}", app(&w))]);
    nothing_started(&w);
}

#[test]
fn outside_herdr_init_does_it() {
    let w = herdr();
    w.state().sets.remove("HERDR_ENV");
    assert_eq!(heel_open(&[], &By::Typed), Ok(init(&app(&w))));
    has(&stops(&[]), &["Open the project in herdr"]);
    assert_eq!(w.calls().iter().filter(|call| call.starts_with("herdr")).count(), 0);
}

#[test]
fn without_a_repository_or_a_commit_it_makes_none() {
    let w = herdr();
    let folder = plain(&w, "a b");
    is_in(&w, &folder);
    has(&stops(&[]), &["isn't a git repository", &format!("heel --no-repo <name> {}", folder.replace(' ', "\\ "))]);
    w.with("terminal");
    is_in(&w, &app(&w));
    w.with("no-commit");
    has(&stops(&[]), &["has no commit yet", "type /heel in Claude again"]);
    let no = "has no commit yet, and the coordinator's worktree needs one, so nothing was started";
    has(&heel_open(&[], &By::Typed).unwrap_err().0, &[no]);
    nothing_started(&w);
}

#[test]
fn a_first_one_starts_only_with_a_yes() {
    let w = herdr();
    let ends = |starts: bool| if starts { Last::Ends } else { Last::Says("Nothing was started.".to_owned()) };
    w.write("heel/projects/app.md", "- Review: skim\n");
    assert_eq!(heel_open(&[], &By::Typed).unwrap_err().1, 1); // there is nobody to ask
    w.with("terminal");
    for (types, starts) in [("n\n", false), ("", false), ("y", false), ("\n", true), ("y\n", true)] {
        w.says("types", types);
        w.without("calls");
        assert_eq!(heel_open(&[], &By::Window), Ok(ends(starts)));
        assert_eq!(calls(&w, "heel init").len(), usize::from(starts), "{types:?}");
    }
    has(&w.files().text("asked").unwrap(), &["There is no coordinator for app yet", "Start one? [Y/n] "]);
    // Where there is no repository, Enter is no yes.
    let folder = plain(&w, "notes");
    for (types, starts) in [("\n", false), ("yes\n", true)] {
        w.says("types", types);
        w.without("calls");
        assert_eq!(heel_open(&[&folder], &By::Window), Ok(ends(starts)));
        assert_eq!(calls(&w, "heel init").len(), usize::from(starts), "{types:?}");
    }
    has(&w.files().text("asked").unwrap(), &["There is no coordinator for notes yet", "Start one? [y/N] "]);
}

/// Without settings of its own, the table of the settings comes first, and is the question.
#[test]
fn a_new_project_isnt_asked_about_twice() {
    let w = herdr();
    w.with("terminal");
    assert_eq!(heel_open(&[], &By::Typed), Ok(Last::Ends));
    assert_eq!(w.files().text("asked"), None);
    called(&w, &[&format!("heel init {}", app(&w))]);
    // What it ends with counts, and it has said why.
    w.says("init-ends", "3");
    assert_eq!(heel_open(&[], &By::Typed), Err((String::new(), 3)));
}

#[test]
fn where_none_can_start_that_is_said_before_the_question() {
    let w = herdr();
    w.with("terminal");
    let home = w.folder().to_string_lossy().into_owned();
    has(&heel_open(&[&home], &By::Typed).unwrap_err().0, &["isn't a project, so nothing was started"]);
    has(&heel_open(&["/"], &By::Typed).unwrap_err().0, &["/ isn't a project"]);
    w.state().missing.push("jq");
    has(&heel_open(&[], &By::Typed).unwrap_err().0, &["jq isn't installed, so nothing was started"]);
    assert_eq!(w.files().text("asked"), None);
    nothing_started(&w);
}

// --- /heel with a word ---

#[test]
fn a_word_shows_that_pane() {
    let _w = herdr();
    for word in ["report", "usage", "settings", "config"] {
        assert_eq!(slash_heel(&[word]).0, Ok(Last::Becomes(vec![word.to_owned(), "--chat".to_owned()])));
    }
    for words in [&["nonsense"][..], &["report", "now"], &[""]] {
        has(&stops(words), &["Nothing was started: in Claude, type /heel to start"]);
    }
}

#[test]
fn one_that_it_opens_again_gets_its_place_in_the_sidebar() {
    let w = herdr();
    w.with("lists-new");
    other(&w, "o1", "o1");
    ours(&w, "g", "general");
    ours(&w, "a", "a");
    worktree(&w, "app-coord");
    passes();
    assert_eq!(calls(&w, "worktree open ").len(), 1);
    assert_eq!(sidebar(&w), "o1 g w-coordinator a");
}
