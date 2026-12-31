//! open.sh in a made-up world. That `heel layout` runs it, with the real git and real processes, is in tests/test-layout.sh.

use super::logic::{is_screen, is_usual_prompt, share_above_settings, Screen};
use super::{again, lay_out};
use crate::ask::lock;
use crate::shared::prompt::Empty;
use crate::start::Stop;
use crate::world::World;
use serde_json::{json, Value};
use std::fs;

/// The coordinator web-coord in w1, whose workspace this is, with its panes, below a terminal that an earlier version opened.
pub fn coordinator() -> World {
    let w = World::new();
    w.space("w1", "web-coord");
    w.list("workspaces").last_mut().unwrap()["label"] = json!("coordinator");
    w.state().sets.insert("HERDR_WORKSPACE_ID", "w1".to_owned());
    fs::create_dir_all(folder(&w)).unwrap();
    w.list("agents")
        .push(json!({"workspace_id": "w1", "pane_id": "claude", "agent": "claude", "name": "web-coord", "agent_status": "idle"}));
    pane(&w, "claude", None, "claude --name web", [0, 0, 195, 80]);
    pane(&w, "t", Some("terminal"), "", [195, 0, 105, 40]);
    pane(&w, "r", Some("report"), "python3 -I dashboard.py report", [195, 40, 105, 20]);
    pane(&w, "u", Some("usage"), "python3 -I dashboard.py usage", [195, 60, 105, 20]);
    w
}

pub fn folder(w: &World) -> String {
    w.tree("web-coord")
}

/// With what runs in it, or "" for a shell, and from where to where it goes.
fn pane(w: &World, id: &str, name: Option<&str>, runs: &str, [x, y, width, height]: [i64; 4]) {
    let rect = json!({"x": x, "y": y, "width": width, "height": height});
    let new = json!({"pane_id": id, "workspace_id": "w1", "tab_id": "w1:t1", "label": name, "cwd": folder(w), "runs": runs, "rect": rect});
    w.list("panes").push(new);
}

/// The user closed these.
pub fn closed(w: &World, ids: &[&str]) {
    w.list("panes").retain(|pane| !ids.contains(&pane["pane_id"].as_str().unwrap()));
}

fn change(w: &World, id: &str, what: &str, is: Value) {
    w.list("panes").iter_mut().filter(|pane| pane["pane_id"] == id).for_each(|pane| pane[what] = is.clone());
}

/// A shell sits in it, with that on its screen.
fn shows(w: &World, id: &str, screen: &str) {
    change(w, id, "runs", json!(""));
    w.says(&format!("screen-{id}"), screen);
}

/// What it says, in one text.
fn layout_of(words: &[&str]) -> String {
    let mut said = vec![];
    if let Err(Stop(why, _)) = lay_out(words, &mut |line| said.push(line.to_owned())) {
        panic!("{words:?}: {why}, after {said:?}");
    }
    said.join("\n")
}

fn layout() -> String {
    layout_of(&[])
}

fn only(name: &str) -> String {
    layout_of(&["--only", name])
}

fn refused(words: &[&str]) -> (String, i32) {
    let Err(Stop(why, status)) = lay_out(words, &mut |_| ()) else { panic!("{words:?}: it was fine") };
    (why, status)
}

/// What herdr was told to do since this was asked last, but for what it's only asked.
pub fn changes(w: &World) -> Vec<String> {
    let does = |call: &String| {
        let mut words = call.split(' ').skip(1);
        let (what, how) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        if what == "pane" {
            !["list", "get", "read", "layout", "process-info"].contains(&how)
        } else {
            how != "list"
        }
    };
    let all = w.calls().into_iter().filter(|call| call.starts_with("herdr ")).filter(does).collect();
    w.says("calls", "");
    all
}

pub fn unchanged(w: &World) {
    assert_eq!(changes(w), [""; 0]);
}

/// Our panes from top to bottom, with a star where something runs.
fn column(w: &World) -> String {
    let mut ours: Vec<Value> = w.list("panes").iter().filter(|pane| !pane["label"].is_null()).cloned().collect();
    ours.sort_by_key(|pane| pane["rect"]["y"].as_i64());
    let shown = |pane: &Value| format!("{}{}", pane["label"].as_str().unwrap(), if pane["runs"] == "" { "" } else { "*" });
    ours.iter().map(shown).collect::<Vec<_>>().join(" ")
}

#[test]
fn nothing_missing_changes_nothing() {
    let w = coordinator();
    assert_eq!(layout(), "all panes are there");
    unchanged(&w);
}

#[test]
fn each_closed_pane_comes_back_in_its_place() {
    for (id, name) in [("r", "report"), ("u", "usage")] {
        let w = coordinator();
        closed(&w, &[id]);
        assert_eq!(layout(), format!("opened {name}"));
        assert_eq!(column(&w), "terminal report* usage*");
        let splits: Vec<String> = changes(&w).into_iter().filter(|call| call.starts_with("herdr pane split")).collect();
        assert_eq!(splits.len(), 1);
        assert!(splits[0].ends_with(&format!(" --cwd {} --no-focus", folder(&w))), "{splits:?}");
        layout();
        unchanged(&w);
    }
}

#[test]
fn only_the_pane_that_makes_room_changes_its_size() {
    let heights = |w: &World| {
        let mut ours: Vec<Value> = w.list("panes").iter().filter(|pane| !pane["label"].is_null()).cloned().collect();
        ours.sort_by_key(|pane| pane["rect"]["y"].as_i64());
        ours.iter().map(|pane| pane["rect"]["height"].as_i64().unwrap()).collect::<Vec<_>>()
    };
    let w = coordinator();
    closed(&w, &["u"]);
    layout();
    assert_eq!(heights(&w), [40, 14, 6]);
    closed(&w, &["r"]);
    layout();
    assert_eq!(heights(&w), [40, 4, 2]);
}

#[test]
fn no_terminal_is_opened() {
    let w = coordinator();
    closed(&w, &["t"]);
    assert_eq!(layout(), "all panes are there");
    unchanged(&w);
    closed(&w, &["r", "u"]);
    assert_eq!(layout(), "opened report, usage");
    assert_eq!(column(&w), "report* usage*");
    assert_eq!(refused(&["--only", "terminal"]).1, 2);
}

#[test]
fn several_closed_panes_come_back_too() {
    let w = coordinator();
    closed(&w, &["r", "u"]);
    layout();
    assert_eq!(column(&w), "terminal report* usage*");
}

#[test]
fn after_a_restart_of_herdr_the_screens_start_again() {
    let w = coordinator();
    change(&w, "r", "runs", json!(""));
    change(&w, "u", "runs", json!(""));
    assert_eq!(layout(), "all panes are there, started the report again, started the usage again");
    assert_eq!(changes(&w), ["herdr pane run r ~/.local/bin/heel report", "herdr pane run u ~/.local/bin/heel usage"]);
    layout();
    unchanged(&w);
}

#[test]
fn a_busy_pane_is_left_alone() {
    let w = coordinator();
    change(&w, "r", "runs", json!("vim notes"));
    change(&w, "t", "runs", json!("npm test"));
    assert!(layout().contains("the report pane runs something else"));
    unchanged(&w);
}

#[test]
fn a_shell_in_another_folder_is_left_alone() {
    let w = coordinator();
    change(&w, "r", "runs", json!(""));
    change(&w, "r", "cwd", json!(w.folder()));
    assert!(layout().contains("in another folder: left alone"));
    unchanged(&w);
}

/// With each of these in the report's pane, that is left alone.
fn left_alone(w: &World, screens: &[&str]) {
    for screen in screens {
        shows(w, "r", &format!("{screen}\n\n"));
        let said = layout();
        let why = "something may be typed in the report pane: left alone. If not, run there: heel report";
        assert!(said.contains(why), "started behind: {screen}");
        unchanged(w);
    }
}

#[test]
fn a_line_being_typed_is_left_alone() {
    let screens = [
        "me@mac web-coord % git sta",
        "app ❯ ls",
        "➜  web-coord git sta",
        "➜  web-coord git:(main) ✗ ls",
        "➜  web-coord git:(main) ls",
        "me@mac web-coord % echo hi >",
        "mac:web-coord me$ ls",
        "me@box:~/web-coord$ ls",
        "[me@box web-coord]$ ls",
        "odd prompt",
    ];
    left_alone(&coordinator(), &screens);
}

#[test]
fn a_line_that_goes_on_is_left_alone() {
    let w = coordinator();
    for more in
        [">", "dquote>", "quote>", "for>", "cmdsubst>", "heredoc>", "for dquote>", "> me@mac web-coord %", "dquote> web-coord"]
    {
        left_alone(&w, &[&format!("me@mac web-coord % rm -rf foo \\\n{more}")]);
    }
    // Even where our own command came after the same before.
    left_alone(&w, &["> ~/.local/bin/heel report\nme@mac web-coord % rm -rf foo \\\n>"]);
}

#[test]
fn a_long_line_that_wraps_is_left_alone() {
    let screens = [
        "me@mac web-coord % echo one two three\nfour $(date)",
        "me@mac web-coord % rm -rf one two\n../web-coord",
        "me@mac web-coord % rm -rf one two\nweb-coord",
        "me@mac web-coord % echo 100\n%",
    ];
    left_alone(&coordinator(), &screens);
}

#[test]
fn text_that_ends_like_a_prompt_is_left_alone() {
    let screens = [
        "➜  web-coord ls ../web-coord",
        "➜  web-coord echo $(date)",
        "➜  web-coord git:(main) echo $(date)",
        "➜  web-coord echo ✗",
        "me@mac web-coord % ls ../web-coord",
        "me@mac web-coord % echo %",
        "me@box:~/web-coord$ echo $",
    ];
    left_alone(&coordinator(), &screens);
}

#[test]
fn two_spaces_or_an_unknown_prompt_are_left_alone() {
    let screens = [
        "me@mac web-coord %  echo $(date)",
        "me@mac web-coord %  [ -e x ]",
        "me@mac web-coord %  cat >",
        "odd: echo $(date)",
        "odd: [ -e x ]",
        "odd: cat >",
        "odd: ls web-coord",
        "❯",
        "%",
        "$",
        "me@mac other %",
        "➜  other",
        "",
        "➜  web-coord git:()",
        "➜  web-coord git:(a b)",
        "➜  web-coord ✗",
        "@mac web-coord %",
        "me@ web-coord %",
        "me@mac web-coord %\u{a0}",
    ];
    left_alone(&coordinator(), &screens);
}

#[test]
fn a_pane_that_is_scrolled_up_is_left_alone() {
    let w = coordinator();
    change(&w, "r", "scrolled", json!(3));
    left_alone(&w, &["me@mac web-coord %"]);
    change(&w, "r", "scrolled", json!(0));
    assert!(layout().contains("started the report again"));
}

#[test]
fn a_usual_empty_prompt_starts_it_again() {
    let w = coordinator();
    let debian = format!("me@box:{}$", folder(&w).replace(&*w.folder().to_string_lossy(), "~"));
    for line in [
        "me@mac web-coord %",
        "mac:web-coord me$",
        &debian,
        "[me@box web-coord]$",
        "➜  web-coord",
        "➜  web-coord git:(main)",
        "➜  web-coord git:(fix/a-b) ✗",
    ] {
        shows(&w, "r", &format!("me@mac web-coord % heel report\n{line} \n\n"));
        assert!(layout().contains("started the report again"), "not started at: {line}");
    }
}

/// As the shells show it: a folder in the home folder, that one itself, and one that only begins like it.
#[test]
fn a_prompt_has_the_folder_as_its_shell_shows_it() {
    for (line, folder, is_it) in [
        ("me@box:~/web$", "/home/me/web", true),
        ("me@box:/home/me/web$", "/home/me/web", false),
        ("me@box:~$", "/home/me", true),
        ("me@mac ~ %", "/home/me", true),
        ("me@mac me %", "/home/me", false),
        ("me@box:/home/me2$", "/home/me2", true),
        ("me@mac me2 %", "/home/me2", true),
        ("me@mac my web %", "/home/me/my web", true),
        ("me@mac x.y %", "/srv/x.y", true),
        ("me@mac xzy %", "/srv/x.y", false),
    ] {
        assert_eq!(is_usual_prompt(line, folder, "/home/me"), is_it, "{line} in {folder}");
    }
}

/// heel resume passes on how an empty prompt looks here, as it has just learned it. Nothing is typed or sent behind anything else.
#[test]
fn with_any_prompt_only_an_empty_one_starts_it_again() {
    let w = coordinator();
    let empty = Empty::of("❯\n-- INSERT --");
    // Also as the program sees it that is asked for the other workspace.
    w.state().sets.insert("HERDR_WORKSPACE_ID", "w7".to_owned());
    let layout = || {
        let mut said = vec![];
        assert!(again("w1", Some(&empty), &mut |line| said.push(line.to_owned())), "{said:?}");
        said.join("\n")
    };
    for screen in
        ["❯ git commit -m \"half a\n-- INSERT --", "web on main\n❯ ls\n-- INSERT --", "❯", "❯\n-- NORMAL --", "odd prompt"]
    {
        shows(&w, "r", &format!("{screen}\n\n"));
        assert!(layout().contains("layout: something may be typed in the report pane: left alone"), "started behind: {screen}");
        unchanged(&w);
    }
    shows(&w, "r", "❯ make\ndone\nweb on main took 2h\n❯ \n-- INSERT --\n\n");
    let said = layout();
    assert!(said.starts_with("layout: ") && said.contains("started the report again"), "{said}");
    assert_eq!(changes(&w), ["herdr pane run r ~/.local/bin/heel report"]);
    // What stops it is said too.
    let mut said = vec![];
    assert!(!again("w9", None, &mut |line| said.push(line.to_owned())));
    assert!(said.len() == 1 && said[0].starts_with("layout: "), "{said:?}");
}

/// As from another coordinator: herdr's workspace is that of who runs it, and its panes are all there.
#[test]
fn in_another_coordinators_folder_it_is_about_that_one() {
    let w = coordinator();
    change(&w, "r", "runs", json!(""));
    w.space("w2", "other-coord");
    fs::create_dir_all(w.tree("other-coord")).unwrap();
    w.list("agents").push(json!({"workspace_id": "w2", "pane_id": "c2", "agent": "claude", "name": "other-coord"}));
    for name in ["report", "usage"] {
        let runs = format!("bash /u/.local/bin/heel {name}");
        w.list("panes").push(json!({"pane_id": format!("{name}2"), "workspace_id": "w2", "label": name, "runs": runs}));
    }
    w.state().sets.insert("HERDR_WORKSPACE_ID", "w2".to_owned());
    w.state().on = "other-coord".to_owned();
    assert_eq!(layout_of(&["--folder"]), "all panes are there");
    unchanged(&w);
    w.state().on = "web-coord".to_owned();
    assert_eq!(layout(), "all panes are there", "without that word, it's about its own");
    let said = layout_of(&["--folder"]);
    assert!(said.starts_with(&format!("for the coordinator in {} (herdr workspace w1)\n", folder(&w))), "{said}");
    assert!(said.contains("started the report again"));
    assert_eq!(changes(&w), ["herdr pane run r ~/.local/bin/heel report"]);
    // In a folder of nobody's, it's about its own again.
    w.space("w3", "feat/x");
    fs::create_dir_all(w.tree("feat/x")).unwrap();
    w.state().on = "feat/x".to_owned();
    assert_eq!(layout_of(&["--folder", "--only", "usage"]), "the usage pane is there");
    unchanged(&w);
}

#[test]
fn the_users_own_panes_are_left_alone() {
    let w = coordinator();
    pane(&w, "mine", None, "", [100, 0, 95, 80]);
    pane(&w, "named", Some("logs"), "", [0, 0, 300, 80]);
    change(&w, "named", "tab_id", json!("w1:t2"));
    layout();
    unchanged(&w);
    closed(&w, &["u"]);
    layout();
    let calls = changes(&w);
    assert_eq!(calls.iter().filter(|call| call.starts_with("herdr pane split")).count(), 1);
    assert!(calls[0].starts_with("herdr pane split r --direction down --ratio 0.7 "), "{calls:?}");
    let runs = |id: &str| calls.iter().any(|call| call.starts_with(&format!("herdr pane run {id} ")));
    assert!(!runs("mine") && !runs("named") && !runs("t"));
}

#[test]
fn without_a_clear_place_nothing_opens() {
    let odd = |change: &dyn Fn(&World), why: &str| {
        let w = coordinator();
        change(&w);
        assert_eq!(layout(), format!("a pane is missing, but {why}, so none was opened"));
        unchanged(&w);
    };
    let usage = "python3 -I dashboard.py usage";
    // All of ours closed, and a pane of the user's beside Claude.
    odd(
        &|w| {
            closed(w, &["t", "r", "u"]);
            pane(w, "mine", None, "", [195, 0, 105, 80]);
        },
        "other panes are where it goes",
    );
    odd(
        &|w| {
            closed(w, &["r"]);
            change(w, "u", "tab_id", json!("w1:t2"));
        },
        "the panes are in different tabs",
    );
    // The usage is above the terminal, or at the left of Claude.
    for place in [[195, -20, 105, 20], [-50, 60, 50, 20]] {
        odd(
            &|w| {
                closed(w, &["r", "u"]);
                pane(w, "u", Some("usage"), usage, place);
            },
            "the panes were moved",
        );
    }
    odd(
        &|w| {
            closed(w, &["u"]);
            w.with("zoomed");
        },
        "a pane is zoomed",
    );
}

/// What was started again by then is said with that.
#[test]
fn what_it_did_before_is_said_too() {
    let w = coordinator();
    closed(&w, &["u"]);
    w.with("zoomed");
    change(&w, "r", "runs", json!(""));
    assert_eq!(layout(), "a pane is missing, but a pane is zoomed, so none was opened; started the report again");
    w.without("zoomed");
    change(&w, "r", "runs", json!(""));
    assert_eq!(layout(), "opened usage, started the report again");
}

#[test]
fn two_panes_of_one_name_are_pointed_out() {
    let w = coordinator();
    closed(&w, &["t"]);
    pane(&w, "r2", Some("report"), "", [0, 0, 10, 10]);
    assert_eq!(layout(), "more than one pane is named report, so nothing was changed: rename or close one");
    pane(&w, "s", Some("settings"), "", [0, 0, 10, 10]);
    pane(&w, "s2", Some("settings"), "", [0, 0, 10, 10]);
    pane(&w, "l", Some("logs"), "", [0, 0, 10, 10]);
    pane(&w, "l2", Some("logs"), "", [0, 0, 10, 10]);
    assert!(layout().starts_with("more than one pane is named report and settings, "));
    unchanged(&w);
}

#[test]
fn what_herdr_doesnt_do_is_said() {
    let cant = |w: &World, words: &[&str], why: &str| assert_eq!(refused(words), (why.to_owned(), 1), "{:?}", w.calls());
    let w = coordinator();
    closed(&w, &["u"]);
    w.with("rename-fails");
    cant(&w, &[], "herdr couldn't name the usage pane: it ended with status 1, without a word");
    assert_eq!(column(&w), "terminal report*");
    assert_eq!(w.list("panes").len(), 3, "the one without its name is closed again");
    w.without("rename-fails");
    w.says("split-fails", "2");
    cant(&w, &[], "herdr couldn't open the usage pane: no room");
    w.with("herdr-down");
    cant(&w, &[], "herdr didn't list the workspaces: it ended with status 1, without a word");
    cant(&w, &["claude", "/"], "herdr didn't list the panes: it ended with status 1, without a word");
}

/// Whoever gave up on it would leave a pane without a name, and the next run would open another one, or would leave the focus where a
/// swap has put it.
#[test]
fn a_slow_herdr_is_waited_for() {
    for late in ["pane split", "pane rename", "pane swap", "pane run"] {
        let w = coordinator();
        closed(&w, &["r"]);
        change(&w, "claude", "focused", json!(true));
        w.says("herdr-late", late);
        assert_eq!(layout(), "opened report", "{late}");
        assert_eq!(column(&w), "terminal report* usage*", "{late}");
        assert_eq!(w.list("told").last().unwrap()["params"]["pane_id"], "claude", "{late}");
        assert_eq!(only("settings"), "opened settings", "{late}");
        assert_eq!(w.list("panes").len(), 5, "{late}");
        changes(&w);
        assert_eq!((layout(), only("settings")), ("all panes are there".to_owned(), "the settings pane is there".to_owned()));
        unchanged(&w);
    }
}

#[test]
fn without_a_repository_the_screens_know_it() {
    let w = coordinator();
    *w.list("workspaces") = vec![json!({"workspace_id": "w1", "label": "desk-coord"})];
    closed(&w, &["u"]);
    change(&w, "r", "runs", json!(""));
    layout();
    let calls = changes(&w);
    assert!(calls.contains(&"herdr pane run r ~/.local/bin/heel report --no-repo".to_owned()), "{calls:?}");
    assert!(calls.contains(&"herdr pane run p1 ~/.local/bin/heel usage --no-repo".to_owned()), "{calls:?}");
    shows(&w, "r", "odd");
    assert!(layout().contains("If not, run there: heel report --no-repo"));
}

#[test]
fn only_in_a_coordinators_workspace() {
    let w = coordinator();
    w.space("w2", "feat/x");
    let elsewhere = |space: &str, why: &str| {
        w.state().sets.insert("HERDR_WORKSPACE_ID", space.to_owned());
        assert_eq!(refused(&[]), (why.to_owned(), 1));
        unchanged(&w);
    };
    elsewhere("w2", "this isn't a coordinator's workspace: run it in a terminal in one");
    elsewhere("w9", "herdr doesn't know workspace w9");
    elsewhere("", "run this in a terminal inside herdr");
}

/// As in a clone of a repo called my-coord: its own workspace is labeled like a coordinator's.
#[test]
fn a_main_checkout_named_coord_is_no_coordinators() {
    let w = coordinator();
    let tree = json!({"is_linked_worktree": false, "checkout_path": "/x/my-coord"});
    *w.list("workspaces") = vec![json!({"workspace_id": "w1", "label": "my-coord", "worktree": tree})];
    *w.list("agents") = vec![json!({"workspace_id": "w1", "pane_id": "claude", "agent": "claude", "agent_status": "idle"})];
    closed(&w, &["r"]);
    assert_eq!(refused(&[]).0, "this isn't a coordinator's workspace: run it in a terminal in one");
    unchanged(&w);
}

/// If herdr lost its name, the only agent of its kind there is the coordinator. With two of them it isn't clear.
#[test]
fn a_coordinator_without_its_name_is_still_one() {
    let w = coordinator();
    w.agent("claude", json!({"name": null}));
    closed(&w, &["t", "r", "u"]);
    assert_eq!(layout(), "opened report, usage");
    closed(&w, &["p1", "p2"]);
    pane(&w, "c2", None, "claude", [195, 0, 105, 80]);
    w.list("agents").push(json!({"workspace_id": "w1", "pane_id": "c2", "agent": "claude"}));
    assert_eq!(layout(), "a pane is missing, but other panes are where it goes, so none was opened");
    assert_eq!(only("settings"), "no pane opened, as it isn't clear which one is Claude's. In any terminal: heel settings");
}

#[test]
fn two_at_once_open_nothing_twice() {
    let w = coordinator();
    closed(&w, &["u"]);
    assert_eq!(lock::locked("panes-w1", layout).unwrap(), "already at work on this workspace");
    unchanged(&w);
    assert_eq!(layout(), "opened usage");
}

#[test]
fn one_pane_by_name_leaves_the_others_closed() {
    let w = coordinator();
    closed(&w, &["t", "u"]);
    assert_eq!(only("report"), "the report pane is there");
    unchanged(&w);
    // Each on its own first, right beside Claude, and then the other one in its place, in whatever order they come.
    for (first, second) in [("report", "usage"), ("usage", "report")] {
        let w = coordinator();
        closed(&w, &["t", "r", "u"]);
        assert_eq!(only(first), format!("opened {first}"));
        assert_eq!(column(&w), format!("{first}*"));
        let calls = changes(&w);
        assert!(calls[0].starts_with("herdr pane split claude --direction right --ratio 0.55 "), "{calls:?}");
        assert_eq!(only(second), format!("opened {second}"));
        assert_eq!(column(&w), "report* usage*");
    }
}

/// A real swap in herdr focuses the pane, and goes to its workspace.
#[test]
fn the_focus_goes_back_after_a_swap() {
    let focuses = |w: &World| {
        let told = std::mem::take(&mut *w.list("told"));
        assert!(told.iter().all(|one| one["method"] == "pane.focus"), "{told:?}");
        told.iter().map(|one| one["params"]["pane_id"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    let w = coordinator();
    closed(&w, &["r"]);
    change(&w, "claude", "focused", json!(true));
    assert_eq!(only("report"), "opened report");
    assert_eq!(focuses(&w), ["claude"]);
    // The user is in another workspace: the coordinator's tab gets its own back first.
    let w = coordinator();
    closed(&w, &["r"]);
    change(&w, "u", "focused", json!(true));
    w.list("panes")
        .push(json!({"pane_id": "far", "workspace_id": "w9", "tab_id": "w9:t1", "cwd": "/", "runs": "", "focused": true}));
    assert_eq!(only("report"), "opened report");
    assert_eq!(focuses(&w), ["u", "far"]);
    // If that can't be done, it's said, and all else is.
    let w = coordinator();
    closed(&w, &["r"]);
    change(&w, "claude", "focused", json!(true));
    w.says("socket-says", "");
    assert_eq!(only("report"), "the focus moved to the new pane, and couldn't be given back\nopened report");
}

#[test]
fn the_screens_are_known_however_they_run() {
    for (command, is_it) in [
        ("bash /u/.local/bin/heel report", true),
        ("bash /x/dashboard/pane.sh report", true),
        ("bash /x/dashboard/show.sh report --no-repo", true),
        ("/x/dashboard/bin/heel-0123456789ab report --no-repo", true),
        // Open since before the program was called heel, and before it was one.
        ("/x/dashboard/bin/heel-panes-0123456789ab report", true),
        ("python3 -I dashboard.py report", true),
        ("/x/dashboard/bin/heel-0123456789ab usage", false),
        ("/x/dashboard/bin/heel- report", false),
        ("/x/dashboard/bin/heel-xyz report", false),
        ("vim report", false),
        ("wheel report", false),
        ("", false),
    ] {
        assert_eq!(is_screen(command, Screen::Report), is_it, "{command}");
    }
}

#[test]
fn a_new_coordinator_gets_its_panes_by_its_own_pane() {
    let w = coordinator();
    closed(&w, &["t", "r", "u"]);
    w.list("agents").clear(); // herdr can list it only later
    let place = folder(&w);
    assert_eq!(layout_of(&["claude", &place, "--no-repo"]), "opened report, usage");
    assert_eq!(column(&w), "report* usage*");
    assert!(changes(&w).iter().any(|call| call.ends_with("heel report --no-repo")));
    assert_eq!(refused(&["nobody", &place]).0, "herdr doesn't know pane nobody");
    assert_eq!(refused(&["claude", "/nowhere"]).0, "can't tell which folder this coordinator works in");
}

#[test]
fn wrong_calls_are_refused() {
    let w = coordinator();
    for words in [
        &["claude"][..],
        &["--only"],
        &["--only", "logs"],
        &["--only", "report", "x"],
        &["a", "b", "c"],
        &["a", "b", "--no-repo", "c"],
        &["--folder", "a", "b"],
    ] {
        let (why, status) = refused(words);
        assert!(why.starts_with("usage: open.sh ") && status == 2, "{words:?}: {why}");
    }
    unchanged(&w);
}

/// It's below Claude, and goes with the table that runs there.
#[test]
fn the_settings_open_below_the_chat() {
    let w = coordinator();
    assert_eq!(only("settings"), "opened settings");
    let place = folder(&w);
    let calls = [
        format!("herdr pane split claude --direction down --ratio 0.55 --cwd {place} --no-focus"),
        "herdr pane rename p1 settings".to_owned(),
        "herdr pane run p1 exec ~/.local/bin/heel settings --here".to_owned(),
    ];
    assert_eq!(changes(&w), calls);
    assert_eq!(only("settings"), "the settings pane is there");
    assert_eq!(layout(), "all panes are there");
    unchanged(&w);
    // Once it's over, its pane is gone, or a shell is left there.
    change(&w, "p1", "runs", json!(""));
    assert_eq!(only("settings"), "started the settings again");
    assert_eq!(changes(&w), ["herdr pane run p1 exec ~/.local/bin/heel settings --here"]);
    shows(&w, "p1", "me@mac web-coord % ls");
    assert_eq!(only("settings"), "the settings pane runs something else: left alone. In any terminal: heel settings");
    closed(&w, &["p1"]);
    w.with("zoomed");
    assert_eq!(only("settings"), "no pane opened, as a pane is zoomed. In any terminal: heel settings");
    unchanged(&w);
}

#[test]
fn claude_keeps_enough_room_above_the_settings() {
    for (height, share) in [(80.0, 0.55), (0.0, 0.5), (30.0, 0.34), (54.0, 0.34), (55.0, 0.35), (100.0, 0.64), (200.0, 0.7)] {
        assert_eq!(share_above_settings(height), share, "{height}");
    }
}

/// A script that hasn't moved still has a list of its own.
#[test]
fn herdr_calls_a_coordinators_agent_the_same_as_the_scripts_do() {
    let load = fs::read_to_string(crate::clone().join("agents/load.sh")).unwrap();
    assert!(load.contains(&format!("\ncoordinator_agent={}\n", crate::agents::COORDINATORS)));
}
