//! `heel layout`, and the same by dashboard/open.sh, with the real git and real processes. What it does with which panes is checked in
//! src/layout/tests/.

use crate::home::{Home, Said};
use crate::show::{changes, closed, heel, unchanged};
use serde_json::json;
use std::process::Stdio;

/// The coordinator web-coord in w1 with its panes, whose workspace this is.
fn coordinator() -> Home {
    let home = Home::new();
    home.is_installed();
    home.sets.borrow_mut().insert("HERDR_WORKSPACE_ID".into(), "w1".into());
    another(&home, "w1", "web-coord", "claude");
    let program = home.heel(&[]).get_program().to_str().unwrap().to_owned();
    for (id, name, runs, [x, y, width, height]) in [
        ("claude", None, "claude --name web".to_owned(), [0, 0, 195, 80]),
        ("r", Some("report"), format!("{program} report"), [195, 0, 105, 40]),
        ("u", Some("usage"), format!("{program} usage"), [195, 40, 105, 40]),
    ] {
        home.adds(
            "panes",
            &json!({"pane_id": id, "workspace_id": "w1", "tab_id": "w1:t1", "label": name, "cwd": home.path("worktrees/web-coord"),
                "runs": runs, "rect": {"x": x, "y": y, "width": width, "height": height}}),
        );
    }
    home
}

/// A coordinator of this project in a workspace and a worktree of its own.
fn another(home: &Home, space: &str, name: &str, pane: &str) {
    let of = json!({"is_linked_worktree": true, "repo_key": home.path("code/app/.git"), "checkout_path": home.tree(name)});
    home.adds("workspaces", &json!({"workspace_id": space, "label": "coordinator", "agent_status": "idle", "worktree": of}));
    home.adds(
        "agents",
        &json!({"workspace_id": space, "pane_id": pane, "agent": "claude", "name": name, "agent_status": "idle"}),
    );
}

/// Nothing runs in that pane any more.
fn a_shell(home: &Home, id: &str) {
    home.changes("panes", |all| all.iter_mut().filter(|pane| pane["pane_id"] == id).for_each(|pane| pane["runs"] = json!("")));
}

#[track_caller]
fn layout(home: &Home, words: &[&str]) -> Said {
    home.write("fake/calls", "");
    let said = home.ends(&mut heel(home, &[&["layout"], words].concat()));
    assert_eq!(said.status, Some(0), "{words:?}: {said:?}");
    said
}

#[test]
fn after_a_restart_of_herdr_what_is_missing_comes_back() {
    let home = coordinator();
    a_shell(&home, "r");
    closed(&home, &["u"]);
    layout(&home, &["report"]).has("started the report again").lacks("usage");
    layout(&home, &[]).has("layout: opened usage");
    let tree = home.path("worktrees/web-coord");
    assert_eq!(
        changes(&home),
        [
            &*format!("herdr pane split r --direction down --ratio 0.7 --cwd {} --no-focus", tree.display()),
            "herdr pane rename p1 usage",
            "herdr pane run p1 ~/.local/bin/heel usage",
        ]
    );
    layout(&home, &[]).has("layout: all panes are there");
    unchanged(&home);
    for (wrong, why) in [
        (&["layout", "nonsense"][..], "layout doesn't know nonsense"),
        (&["layout", "report", "usage"], "layout takes one pane at most"),
    ] {
        let said = home.ends(&mut heel(&home, wrong));
        assert_eq!(said.status, Some(2), "{wrong:?}");
        said.has(why);
    }
}

#[test]
fn it_needs_the_dashboard_and_herdr() {
    let home = Home::new();
    home.clones_heel();
    let fails = |why: &str| {
        let said = home.ends(&mut heel(&home, &["layout"]));
        assert_eq!(said.status, Some(1), "{said:?}");
        said.has(why);
    };
    fails("run Heel's install.sh again");
    home.sets.borrow_mut().insert("HERDR_ENV".into(), "".into());
    fails("in a terminal inside herdr");
}

/// Sessions from before go on calling it so.
#[test]
fn by_its_old_path_it_takes_the_words_of_that() {
    let home = coordinator();
    a_shell(&home, "r");
    closed(&home, &["u"]);
    home.write("fake/calls", "");
    let said = home.ends(&mut home.script("dashboard/open.sh", &["--only", "report"]));
    assert_eq!(said.status, Some(0), "{said:?}");
    said.has("started the report again").lacks("usage");
    assert_eq!(changes(&home), ["herdr pane run r ~/.local/bin/heel report"]);
    let said = home.ends(&mut home.script("dashboard/open.sh", &["--nonsense"]));
    assert_eq!(said.status, Some(2), "{said:?}");
    said.has("usage: open.sh ");
}

/// As from another coordinator: herdr's workspace is that of who runs it, and its panes are all there.
#[test]
fn in_another_coordinators_folder_it_is_about_that_one() {
    let home = coordinator();
    a_shell(&home, "r");
    another(&home, "w2", "other-coord", "c2");
    for name in ["report", "usage"] {
        home.adds(
            "panes",
            &json!({"pane_id": format!("{name}2"), "workspace_id": "w2", "tab_id": "w2:t1", "label": name,
                "cwd": home.path("worktrees/other-coord"), "runs": format!("bash /u/.local/bin/heel {name}"),
                "rect": {"x": 0, "y": 0, "width": 9, "height": 9}}),
        );
    }
    home.sets.borrow_mut().insert("HERDR_WORKSPACE_ID".into(), "w2".into());
    home.goes_to("worktrees/other-coord");
    layout(&home, &[]).has("layout: all panes are there").lacks("for the coordinator in");
    unchanged(&home);
    home.goes_to("worktrees/web-coord/src");
    let whose = format!("layout: for the coordinator in {} (herdr workspace w1)", home.path("worktrees/web-coord").display());
    layout(&home, &[]).has(&whose).has("started the report again");
    assert_eq!(changes(&home), ["herdr pane run r ~/.local/bin/heel report"]);
}

#[test]
fn several_at_once_open_nothing_twice() {
    let home = coordinator();
    closed(&home, &["u"]);
    let all: Vec<_> =
        (0..4).map(|_| heel(&home, &["layout"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()).collect();
    let said: Vec<String> = all
        .into_iter()
        .map(|one| {
            let end = one.wait_with_output().unwrap();
            let said = String::from_utf8([end.stdout, end.stderr].concat()).unwrap();
            assert!(end.status.success(), "{said}");
            said
        })
        .collect();
    let calls = home.text_of("fake/calls");
    assert_eq!(calls.lines().filter(|call| call.starts_with("herdr pane split")).count(), 1, "{calls}");
    let with = |texts: &[&str]| said.iter().filter(|one| texts.iter().any(|text| one.contains(text))).count();
    assert_eq!(with(&["layout: opened usage"]), 1, "{said:?}");
    assert_eq!(with(&["already at work", "all panes are there"]), 3, "{said:?}");
    let state = std::fs::read_dir(home.path("home/.config/heel/state")).unwrap();
    let left: Vec<_> =
        state.map(|one| one.unwrap().file_name()).filter(|name| name.to_string_lossy().contains("panes-w1")).collect();
    assert!(left.is_empty(), "{left:?}");
}
