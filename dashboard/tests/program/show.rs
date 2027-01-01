//! `heel report`, `heel usage` and `heel settings` by the command and by /heel, through their scripts: live, as a list, and with the
//! pane beside the coordinator. Which screen it is with which words, and from which folder, is checked in src/show/tests/.

use crate::home::{Home, Said};
use crate::settings::settings;
use crate::terminal::Terminal;
use serde_json::{json, Value};
use std::os::unix::fs::symlink;
use std::process::Command;

pub fn heel(home: &Home, words: &[&str]) -> Command {
    home.script("bin/heel", words)
}

/// What /heel runs.
fn slash(home: &Home, words: &[&str]) -> Command {
    home.script("skills/heel/start.sh", words)
}

#[track_caller]
fn ends(home: &Home, status: i32, mut command: Command) -> Said {
    let said = home.ends(&mut command);
    assert_eq!(said.status, Some(status), "{command:?}: {said:?}");
    said
}

/// It went well, and this is all that it said, where something goes wrong too.
#[track_caller]
fn says(home: &Home, command: Command) -> String {
    let said = ends(home, 0, command);
    [said.out, said.words].concat()
}

/// One frame of 113 columns.
#[track_caller]
fn frame(home: &Home) -> String {
    let mut once = heel(home, &["report", "--once"]);
    once.env("COLUMNS", "113").env("LINES", "30");
    says(home, once)
}

#[track_caller]
fn in_order(text: &str, all: &[&str]) {
    all.iter()
        .fold(text, |rest, one| rest.split_once(one).unwrap_or_else(|| panic!("{one:?} isn't there, or out of order: {text}")).1);
}

/// The coordinator web-coord in w1 with its dashboard, whose session this is, in that folder.
fn in_w1(home: &Home, folder: &str) {
    home.is_installed();
    home.sets.borrow_mut().insert("HERDR_WORKSPACE_ID".into(), "w1".into());
    home.adds(
        "agents",
        &json!({"workspace_id": "w1", "tab_id": "w1:t1", "pane_id": "claude", "agent": "claude", "name": "web-coord", "agent_status": "working"}),
    );
    for (id, name, runs, [x, y, width, height]) in [
        ("claude", None, "claude", [0, 0, 195, 80]),
        ("t", Some("terminal"), "", [195, 0, 105, 40]),
        ("r", Some("report"), "python3 -I dashboard.py report", [195, 40, 105, 20]),
        ("u", Some("usage"), "python3 -I dashboard.py usage", [195, 60, 105, 20]),
    ] {
        home.adds(
            "panes",
            &json!({"pane_id": id, "workspace_id": "w1", "tab_id": "w1:t1", "label": name, "cwd": home.path(folder), "runs": runs,
                "rect": {"x": x, "y": y, "width": width, "height": height}}),
        );
    }
}

/// It has a worktree, and this runs in the project's own folder.
fn coordinator() -> Home {
    let home = Home::new();
    let tree = home.tree("web-coord");
    let of = json!({"is_linked_worktree": true, "repo_key": home.path("code/app/.git"), "checkout_path": tree});
    home.adds("workspaces", &json!({"workspace_id": "w1", "label": "coordinator", "agent_status": "idle", "worktree": of}));
    in_w1(&home, "worktrees/web-coord");
    home
}

/// It has no repository, and is in the folder desk.
fn in_place() -> Home {
    let home = Home::new();
    home.adds("workspaces", &json!({"workspace_id": "w1", "label": "desk-coord"}));
    in_w1(&home, "desk");
    home.goes_to("desk");
    home.adds(
        "agents",
        &json!({"workspace_id": "w1", "pane_id": "w1", "name": "trip-ideas", "agent_status": "blocked", "cwd": home.path("desk")}),
    );
    home
}

pub fn closed(home: &Home, ids: &[&str]) {
    home.changes("panes", |all| all.retain(|pane| !ids.contains(&pane["pane_id"].as_str().unwrap())));
}

/// What herdr was told to do since this was asked last, but for what it's only asked.
pub fn changes(home: &Home) -> Vec<String> {
    let does = |call: &&str| {
        let words: Vec<&str> = call.split(' ').collect();
        match words[..] {
            ["herdr", "pane", how, ..] => {
                ["split", "rename", "run", "swap", "close", "send", "resize", "focus"].iter().any(|it| how.starts_with(it))
            }
            ["herdr", "agent" | "workspace" | "tab", how, ..] => !how.starts_with('l'),
            _ => false,
        }
    };
    let all = home.text_of("fake/calls").lines().filter(does).map(str::to_owned).collect();
    home.write("fake/calls", "");
    all
}

#[track_caller]
pub fn unchanged(home: &Home) {
    assert_eq!(changes(home), [""; 0]);
}

fn panes(home: &Home) -> Vec<Value> {
    home.text_of("fake/panes").lines().map(|pane| serde_json::from_str(pane).unwrap()).collect()
}

#[test]
fn the_scripts_need_few_tools_and_no_python() {
    let home = Home::new(); // any call of python3 fails the test
    home.is_installed();
    std::fs::create_dir(home.path("few")).unwrap();
    for tool in ["bash", "cat", "dirname", "git", "readlink"] {
        let mut which = home.command("sh");
        which.args(["-c", "command -v \"$0\"", tool]);
        symlink(says(&home, which), home.path("few").join(tool)).unwrap();
    }
    let mut report = home.script("dashboard/show.sh", &["report"]);
    report.env("PATH", home.path("few"));
    ends(&home, 1, report).has("The report pane can't run without: herdr");
    ends(&home, 0, home.script("dashboard/show.sh", &["usage", "--once"]));
    ends(&home, 0, home.script("dashboard/show.sh", &["report", "--once"]));
    ends(&home, 0, home.script("dashboard/sidebar.sh", &[]));
}

#[test]
fn a_closed_pane_comes_back_alone_and_unfocused() {
    let home = coordinator();
    closed(&home, &["r", "t"]);
    in_order(&says(&home, slash(&home, &["report"])), &["layout: opened report", "**app** · 0 open", "Nothing open."]);
    let calls = home.text_of("fake/calls");
    let splits: Vec<&str> = calls.lines().filter(|call| call.starts_with("herdr pane split")).collect();
    assert!(splits.len() == 1 && splits[0].ends_with(" --no-focus"), "{calls}");
    assert!(calls.contains("/.local/bin/heel report"), "{calls}");
    let mut ours = panes(&home);
    ours.retain(|pane| !pane["label"].is_null());
    ours.sort_by_key(|pane| pane["rect"]["y"].as_i64());
    assert_eq!(ours.iter().map(|pane| pane["label"].as_str().unwrap()).collect::<Vec<_>>(), ["report", "usage"]);
    changes(&home);
    ends(&home, 0, slash(&home, &["report"]));
    unchanged(&home);
}

/// Four topics, each at another point, and a merged one.
fn some_work(home: &Home) {
    for (space, branch, status) in
        [("w2", "feat/a", "working"), ("w3", "fix/b", "blocked"), ("w4", "feat/c", "done"), ("w5", "feat/d", "done")]
    {
        home.topic(space, branch, status);
    }
    let head = home.git("rev-parse feat/c");
    home.git(&format!("config branch.feat/c.coordChecked {head}"));
    for (state, branch, number, title, more) in [
        ("open", "feat/c", 7, "c", json!({"statusCheckRollup": [{"conclusion": "SUCCESS"}], "headRefOid": head})),
        ("open", "feat/d", 8, "d", json!({"statusCheckRollup": [{"conclusion": "FAILURE"}]})),
        ("merged", "feat/old", 6, "feat: old", json!({})),
    ] {
        let mut pull = json!({"state": state, "branch": branch, "headRefName": branch, "number": number, "title": title});
        pull.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        home.adds("pulls", &pull);
    }
}

#[track_caller]
fn next_up(home: &Home, text: &str) {
    ends(home, 0, settings(home, &["next", "add", text]));
}

#[test]
fn the_list_says_what_the_pane_shows() {
    let home = coordinator();
    some_work(&home);
    next_up(&home, "Dark mode?");
    next_up(&home, "After merge: git pull and run ./install.sh (#6)");
    let list = "
**app** · 4 open · 1 needs you

- **fix-b**: needs you · no pull request yet
- **feat-c**: your review · #7 CI passed, reviewed
- **feat-a**: working · no pull request yet
- **feat-d**: CI failed · #8

**Merged**
- #6 feat: old

**For you, after a merge**
- git pull and run ./install.sh (#6)

**Next up**
- Dark mode?";
    assert_eq!(says(&home, heel(&home, &["report", "--chat"])).split_once('\n').unwrap().1, list);
    let rows = [
        "4 open",
        "fix-b",
        "needs you",
        "feat-c",
        "your review",
        "#7",
        "feat-a",
        "working",
        "feat-d",
        "CI failed",
        "#8",
        "merged",
        "#6",
        "feat: old",
    ];
    in_order(&frame(&home), &rows);
}

#[test]
fn other_arguments_start_nothing() {
    let home = coordinator();
    closed(&home, &["r"]);
    ends(&home, 1, slash(&home, &["reports"])).has("/heel report");
    ends(&home, 1, slash(&home, &["report", "usage"]));
    ends(&home, 1, slash(&home, &["terminal"])).lacks("/heel terminal");
    ends(&home, 2, heel(&home, &["report", "--chat", "--once"]));
    ends(&home, 2, heel(&home, &["report", "nonsense"]));
    ends(&home, 2, home.script("dashboard/show.sh", &["graph"])).has("usage: show.sh report|usage");
    ends(&home, 2, home.script("dashboard/show.sh", &[]));
    unchanged(&home);
}

#[test]
fn without_a_repository_it_lists_the_agents_beside_it() {
    let home = in_place();
    next_up(&home, "Book it");
    home.goes_to("/");
    let list = says(&home, slash(&home, &["report"]));
    in_order(&list, &["**desk** · 1 open · 1 needs you", "- **trip-ideas**: needs you", "**Next up**", "Book it"]);
    assert!(!list.contains("pull request"), "{list}");
    assert!(!home.text_of("fake/calls").contains("gh "));
    home.goes_to("desk");
    assert!(frame(&home).contains("trip-ideas"));
    // In a folder without one, away from the coordinator, there's nothing to report on.
    home.sets.borrow_mut().insert("HERDR_WORKSPACE_ID".into(), "".into());
    ends(&home, 1, slash(&home, &["report"])).has("No report here");
    ends(&home, 0, slash(&home, &["usage"]));
}

#[test]
fn in_any_terminal_it_runs_live() {
    let home = Home::new();
    home.is_installed();
    home.topic("w2", "feat/a", "working");
    let mut terminal = Terminal::runs(&home, &heel(&home, &["report"]), "");
    terminal.shows("feat-a");
    assert!(terminal.all().starts_with("\x1b[?1049h"), "{:?}", terminal.all());
    assert_eq!(terminal.ends_by(libc::SIGTERM).status, 0);
    unchanged(&home);
}

#[test]
fn in_a_folder_without_a_repository_the_workspaces_coordinator_counts() {
    let home = coordinator();
    home.topic("w2", "feat/a", "working");
    home.goes_to("plain");
    in_order(&frame(&home), &["app ", "1 open", "work    PR", "feat-a", "working"]);
    // Another project's folder is about that project.
    home.goes_to("code/other");
    home.git("init -q .");
    let other = frame(&home);
    in_order(&other, &["other ", "0 open"]);
    assert!(!other.contains("feat-a"), "{other}");
}

#[test]
fn without_one_either_its_own_folder_counts() {
    let home = in_place();
    home.goes_to("plain");
    in_order(&frame(&home), &["desk ", "1 open", "trip-ideas"]);
}

#[test]
fn a_coordinator_is_never_named_terminal() {
    let home = coordinator();
    let repo = home.path("code/app");
    ends(&home, 1, heel(&home, &["terminal"])).has("there is no terminal pane any more").lacks("heel layout");
    ends(&home, 1, heel(&home, &["terminal", repo.to_str().unwrap()]));
    assert!(!home.text_of("fake/calls").contains(" create "));
    unchanged(&home);
}

#[test]
fn what_is_typed_in_claude_starts_nothing_here() {
    let home = coordinator();
    let repo = home.path("code/app");
    ends(&home, 1, heel(&home, &["kickoff", repo.to_str().unwrap()])).has("type /heel kickoff <topic> in Claude");
    assert!(!home.text_of("fake/calls").contains(" create "));
    unchanged(&home);
}

/// In Claude it opens the table below the chat, and prints them as a list for it.
#[test]
fn settings_open_below_the_chat_until_the_user_is_done() {
    let home = coordinator();
    ends(&home, 0, settings(&home, &["set", "Review", "thorough"]));
    in_order(
        &says(&home, slash(&home, &["settings"])),
        &["layout: opened settings", "| Setting | Value | From |", "| Review | thorough: a full code review | **this project**"],
    );
    let runs = "herdr pane run p1 exec ~/.local/bin/heel settings --here";
    let tree = home.path("worktrees/web-coord");
    let split = format!("herdr pane split claude --direction down --ratio 0.55 --cwd {} --no-focus", tree.display());
    assert_eq!(changes(&home).into_iter().filter(|call| !call.contains("rename")).collect::<Vec<_>>(), [&split, runs]);
    let opened = panes(&home).into_iter().find(|pane| pane["label"] == "settings").expect("it isn't open");
    assert_eq!(["x", "width", "height"].map(|of| opened["rect"][of].as_i64().unwrap()), [0, 195, 36]);
    for word in ["settings", "config"] {
        in_order(&says(&home, slash(&home, &[word])), &["layout: the settings pane is there", "| Review |"]);
    }
    ends(&home, 0, heel(&home, &["layout"])).lacks("settings");
    unchanged(&home);
    // Once it's over, its pane is gone, or a shell is left there.
    home.changes("panes", |all| {
        all.iter_mut().filter(|pane| pane["label"] == "settings").for_each(|pane| pane["runs"] = json!(""))
    });
    ends(&home, 0, slash(&home, &["settings"])).has("layout: started the settings again");
    assert_eq!(changes(&home), [runs]);
}
