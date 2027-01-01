//! show.sh in a made-up world: which screen it goes on with, from which folder, and what it says before. What the screens and the lists
//! look like then, and the real ones in a terminal, is in dashboard/tests/program/show.rs.

use super::logic::{Call, Wrong};
use super::{logic, next, Next};
use crate::layout::logic::Screen;
use crate::layout::tests::{changes, closed, coordinator, folder, unchanged};
use crate::start::Stop;
use crate::world::World;
use serde_json::json;

const NOT_OURS: &str = "layout: no pane opened, as this isn't a coordinator's session";

/// What it goes on with, and what it says before that.
fn goes_on<'a>(words: &[&'a str]) -> (Next<'a>, Vec<String>) {
    let mut said = vec![];
    match next(words, &mut |line| said.push(line.to_owned())) {
        Ok(next) => (next, said),
        Err(Stop(why, _)) => panic!("{words:?}: {why}, after {said:?}"),
    }
}

/// Why it doesn't, its status, and what it says before that.
fn ends(words: &[&str]) -> (String, i32, Vec<String>) {
    let mut said = vec![];
    let Err(Stop(why, status)) = next(words, &mut |line| said.push(line.to_owned())) else { panic!("{words:?}: it was fine") };
    (why, status, said)
}

fn beside(screen: Screen, flags: &[&str]) -> Next<'static> {
    let has = |flag| flags.contains(&flag);
    Next::Beside(Call { screen, no_repo: has("--no-repo"), once: has("--once"), chat: has("--chat") })
}

/// The folder that the program went to.
fn is_in(w: &World) -> String {
    w.state().folder.clone().unwrap_or_default()
}

/// A folder in no repository, and the program is in it.
fn in_a_plain_folder(w: &World, name: &str) -> String {
    let folder = w.folder().join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.to_string_lossy().into_owned();
    w.state().folder = Some(folder.clone());
    folder
}

/// The coordinator has no code repository, and its workspace is in that folder.
fn in_place(w: &World, folder: &str) {
    w.list("workspaces").retain(|space| space["workspace_id"] != "w1");
    w.list("workspaces").push(json!({"workspace_id": "w1", "label": "desk-coord"}));
    w.list("panes").iter_mut().for_each(|pane| pane["cwd"] = json!(folder));
}

#[test]
fn a_list_has_its_pane_beside_the_coordinator() {
    let w = coordinator();
    for (id, screen) in [("r", Screen::Report), ("u", Screen::Usage)] {
        let words = [screen.name(), "--chat"];
        let there = format!("layout: the {} pane is there", screen.name());
        assert_eq!(goes_on(&words), (beside(screen, &["--chat"]), vec![there, String::new()]));
        unchanged(&w);
        closed(&w, &[id]);
        let opened = format!("layout: opened {}", screen.name());
        assert_eq!(goes_on(&words), (beside(screen, &["--chat"]), vec![opened, String::new()]));
        assert!(changes(&w).iter().any(|call| call.contains("pane split") && call.ends_with("--no-focus")));
        assert_eq!(is_in(&w), folder(&w));
    }
}

#[test]
fn the_list_comes_also_when_the_pane_cant_open() {
    let w = coordinator();
    closed(&w, &["r"]);
    w.with("zoomed");
    for (word, then) in [("report", beside(Screen::Report, &["--chat"])), ("settings", Next::List)] {
        let (next, said) = goes_on(&[word, "--chat"]);
        assert_eq!(next, then);
        assert!(said[0].starts_with("layout: ") && said[0].contains("a pane is zoomed"), "{said:?}");
        assert_eq!(said[1..], [""]);
        unchanged(&w);
    }
}

#[test]
fn in_another_session_there_is_only_the_list() {
    let w = coordinator();
    w.space("w2", "feat/a");
    w.state().on = "feat/a".to_owned();
    let only_said = || vec![NOT_OURS.to_owned(), String::new()];
    for space in ["w2", ""] {
        w.state().sets.insert("HERDR_WORKSPACE_ID", space.to_owned());
        assert_eq!(goes_on(&["report", "--chat"]), (beside(Screen::Report, &["--chat"]), only_said()));
        assert_eq!(goes_on(&["usage", "--chat"]), (beside(Screen::Usage, &["--chat"]), only_said()));
        assert_eq!(goes_on(&["settings", "--chat"]), (Next::List, only_said()));
        assert_eq!(w.state().on, "feat/a"); // it stays where it is
    }
    unchanged(&w);
}

#[test]
fn live_it_says_nothing_and_opens_nothing() {
    let w = coordinator();
    closed(&w, &["r", "u"]);
    for flags in [&[][..], &["--once"], &["--no-repo"], &["--no-repo", "--once"], &["--once", "--no-repo"]] {
        for screen in [Screen::Report, Screen::Usage] {
            let words = [&[screen.name()], flags].concat();
            assert_eq!(goes_on(&words), (beside(screen, flags), vec![]));
        }
    }
    for (flags, what) in [(&[][..], None), (&["--here"], Some("--here")), (&["--start"], Some("--start"))] {
        assert_eq!(goes_on(&[&["settings"], flags].concat()), (Next::Settings(what), vec![]));
    }
    unchanged(&w);
}

#[test]
fn in_a_plain_folder_the_workspaces_coordinator_counts() {
    let w = coordinator();
    in_a_plain_folder(&w, "plain");
    assert_eq!(goes_on(&["report", "--once"]).0, beside(Screen::Report, &["--once"]));
    assert_eq!(is_in(&w), folder(&w));
    // One without a repository of its own, too.
    let desk = in_a_plain_folder(&w, "desk");
    in_place(&w, &desk);
    in_a_plain_folder(&w, "plain");
    assert_eq!(goes_on(&["report", "--once"]).0, beside(Screen::Report, &["--once", "--no-repo"]));
    assert_eq!(is_in(&w), desk);
}

#[test]
fn away_from_a_coordinator_a_plain_folder_has_no_report() {
    let w = coordinator();
    in_a_plain_folder(&w, "plain");
    w.state().sets.remove("HERDR_WORKSPACE_ID");
    let why = "No report here: this folder has no repository, and this isn't a coordinator's workspace";
    assert_eq!(ends(&["report"]), (why.to_owned(), 1, vec![]));
    assert_eq!(ends(&["report", "--chat"]), (why.to_owned(), 1, vec![NOT_OURS.to_owned(), String::new()]));
    assert_eq!(goes_on(&["usage"]).0, beside(Screen::Usage, &["--no-repo"]));
}

/// Such as that of a vault of notes, which is only its backup.
#[test]
fn a_repository_that_a_coordinator_is_in_without_a_worktree_counts_as_none() {
    let w = coordinator();
    let main = w.common().trim_end_matches("/.git").to_owned();
    std::fs::create_dir_all(format!("{main}/notes")).unwrap();
    in_place(&w, &main);
    for folder in [main.clone(), format!("{main}/notes")] {
        w.state().folder = Some(folder);
        assert_eq!(goes_on(&["report"]).0, beside(Screen::Report, &["--no-repo"]));
    }
    // Another project's folder is about that one, however it's called.
    w.state().folder = Some(format!("{main}-2"));
    assert_eq!(goes_on(&["report"]).0, beside(Screen::Report, &[]));
}

#[test]
fn what_is_missing_is_said() {
    let w = coordinator();
    let says = |name: &str, tools: &str| {
        let why = format!("The {name} pane can't run without: {tools}\nInstall that, then run in a terminal: heel {name}");
        (String::new(), 1, vec![why])
    };
    w.state().missing = vec!["herdr", "git"];
    assert_eq!(ends(&["report", "--no-repo"]), says("report", "herdr, git"));
    assert_eq!(ends(&["usage", "--no-repo"]), says("usage", "git"));
    assert_eq!(ends(&["settings"]), says("settings", "git"));
    w.state().missing = vec!["herdr"];
    assert_eq!(ends(&["report"]), says("report", "herdr"));
    assert_eq!(goes_on(&["usage"]).0, beside(Screen::Usage, &[]));
}

#[test]
fn what_doesnt_fit_is_refused() {
    let _w = coordinator();
    let wrong = |words: &[&str]| logic::call(Screen::Report, words).unwrap_err();
    let together = |flags: &str| Wrong::Together(flags.to_owned());
    assert_eq!(wrong(&["--chat", "--once"]), together("--chat --once"));
    assert_eq!(wrong(&["--no-repo", "--chat"]), together("--no-repo --chat"));
    assert_eq!(wrong(&["--once", "--once"]), together("--once --once"));
    assert_eq!(wrong(&["--chat", "nonsense", "--else"]), Wrong::Unknown("nonsense".to_owned()));
    let see = "See: heel help report";
    assert_eq!(ends(&["report", "x"]), (format!("heel: report doesn't know x. {see}"), 2, vec![]));
    assert_eq!(
        ends(&["report", "--chat", "--once"]),
        (format!("heel: these don't go together: --chat --once. {see}"), 2, vec![])
    );
    for words in [&[][..], &["terminal"], &["settings", "--once"], &["settings", "--here", "--start"]] {
        let (why, status, said) = ends(words);
        assert!(why.starts_with("usage: show.sh report|usage "), "{why}");
        assert_eq!((status, said), (2, vec![]));
    }
}

/// The skill runs start.sh with each of them, and Claude Code asks the user first for what the skill doesn't name.
#[test]
fn every_screen_can_be_asked_for_in_claude() {
    let skill = include_str!("../../../../skills/heel/SKILL.md");
    for screen in [Screen::Report, Screen::Usage, Screen::Settings] {
        assert!(skill.contains(&format!("start.sh\" {})", screen.name())), "{}", screen.name());
    }
}
