//! `heel init` where something is still missing: the logins, herdr, and a look at the settings.

use super::*;
use crate::order::tests::{other, ours, sidebar};
use crate::world::BEGIN;

#[test]
fn with_nothing_to_ask_it_asks_nothing() {
    let w = terminal();
    let said = starts(By::Init, &[&app(&w)]);
    // Whoever typed it is there now, so there are no numbers of panes.
    assert_eq!(said, "✓ the coordinator\n✓ general, for questions that aren't tasks");
    not_called(&w, &["claude /exit", "gh auth login", "heel settings", "herdr server"]);
    called(&w, &["herdr agent start app-coord ", "herdr agent start app-general "]);
    assert_eq!(shown(&w), ["app-coord"]);
}

/// Now it's typed outside herdr, which doesn't run yet.
fn without_herdr(w: &World) {
    w.state().sets.remove("HERDR_ENV");
    w.with("herdr-down");
}

#[test]
fn outside_herdr_it_starts_it_and_opens_it() {
    let w = terminal();
    without_herdr(&w);
    let (ended, said) = heel(By::Init, &[&app(&w)]);
    assert_eq!(ended, Ok(Last::Herdr), "{said}");
    has(&said, &["✓ herdr is running", "Opening herdr. To leave: ctrl+b, then q"]);
    called(&w, &["herdr server"]);
    // Without a terminal nobody is there to see it.
    w.without("terminal");
    let desk = plain(&w, "desk");
    let said = starts(By::Init, &[&desk]);
    has(&said, &["To see it, open herdr in a terminal: herdr\ncoordinator desk ("]);
}

#[test]
fn a_herdr_that_doesnt_come_up_is_named() {
    let w = terminal();
    without_herdr(&w);
    w.with("no-start");
    let (ended, said) = heel(By::Init, &[&app(&w)]);
    assert_eq!((ended, said.as_str()), (Err(1), "herdr didn't start, so nothing else was. Try it by itself: herdr"));
    not_called(&w, &[" create ", "agent start"]);
    assert!(w.state().now - BEGIN >= 15.0, "it gives it some time");
}

// --- Claude Code ---

#[test]
fn what_claude_asks_comes_before_anything_starts() {
    let w = terminal();
    let app = app(&w);
    w.write(".claude.json", r#"{"hasCompletedOnboarding": true}"#);
    for answer in ["no", "esc"] {
        w.says("answers", answer);
        let said = refuses(&w, By::Init, &[&app]);
        has(
            &said,
            &["Claude Code asks whether you trust this folder", "nothing was started: Claude needs an answer to that first"],
        );
    }
    // Below a folder that the user trusts, it asks nothing, and notes no yes for this one.
    for answer in ["yes", "trusted above"] {
        let w = terminal();
        w.write(".claude.json", r#"{"hasCompletedOnboarding": true}"#);
        w.says("answers", answer);
        has(&starts(By::Init, &[&super::app(&w)]), &["✓ Claude knows the project\n✓ the coordinator"]);
        called(&w, &[&format!("claude /exit in {}", super::app(&w)), "agent start app-coord "]);
        not_called(&w, &["claude auth login"]);
    }
}

#[test]
fn a_missing_login_is_asked_for() {
    let w = terminal();
    w.with("logged-out");
    w.says("answers", "yes");
    has(&starts(By::Init, &[&app(&w)]), &["You aren't logged in to Claude yet", "✓ Claude knows the project"]);
    called(&w, &["claude auth login"]);
    not_called(&w, &["claude /exit"]);
    // One that was never used asks for all of it itself.
    let w = terminal();
    let desk = plain(&w, "desk");
    fs::remove_file(w.folder().join(".claude.json")).unwrap();
    w.with("logged-out");
    w.says("answers", "yes");
    has(&starts(By::Init, &[&desk]), &["Claude Code is new here"]);
    not_called(&w, &["claude auth login"]);
}

#[test]
fn without_a_terminal_nothing_is_asked() {
    let w = herdr();
    let app = app(&w);
    w.write(".claude.json", r#"{"hasCompletedOnboarding": true}"#);
    w.with("gh-logged-out");
    fs::remove_file(w.folder().join("heel/projects/app.md")).unwrap();
    has(&starts(By::Init, &[&app]), &["coordinator app (app-coord in herdr): workspace wNew"]);
    not_called(&w, &["claude /exit", "gh auth", "heel settings"]);
    assert_eq!(shown(&w), [""; 0]);
    w.with("logged-out");
    anew(&w);
    let desk = plain(&w, "desk");
    for (by, words) in [(By::Init, vec![desk.as_str()]), (By::Name, vec!["web", &app])] {
        has(&refuses(&w, by, &words), &["Claude isn't logged in, so nothing was started: in a terminal, run claude and log in"]);
    }
    not_called(&w, &["claude auth login"]);
    // One that can't say is no reason to stop.
    w.with("old-claude");
    starts(By::Name, &["web", &app]);
}

// --- GitHub ---

#[test]
fn github_is_logged_in_to_the_way_the_project_does() {
    for (url, how) in [
        ("https://github.com/example/app.git", "https"),
        ("git@github.com:example/app.git", "ssh --skip-ssh-key"),
        ("ssh://git@github.com/example/app.git", "ssh --skip-ssh-key"),
        ("git@github.com-work:example/app.git", "ssh --skip-ssh-key"),
    ] {
        let w = terminal();
        w.is_at(url);
        w.with("gh-logged-out");
        has(&starts(By::Init, &[&app(&w), "--no-general"]), &["This is GitHub's own login", "✓ GitHub\n✓ the coordinator"]);
        let login = calls(&w, "gh auth login --hostname");
        assert_eq!(login, [format!("gh auth login --hostname github.com --web --git-protocol {how}")], "{url}");
    }
}

#[test]
fn without_github_it_goes_on_and_says_so() {
    for (url, with, says) in [
        ("git@github.com:example/app.git", "gh-declined", "can't open pull requests until you run: gh auth login"),
        ("git@gitlab.com:example/app.git", "", "The project is on gitlab.com. If that's a GitHub of your own"),
        ("/srv/origin.git", "", "This project isn't on GitHub yet. Pull requests and CI need it there."),
        ("", "", "This project isn't on GitHub yet."),
    ] {
        let w = terminal();
        w.is_at(url);
        w.with("gh-logged-out");
        w.with(if with.is_empty() { "nothing-more" } else { with });
        has(&starts(By::Init, &[&app(&w)]), &[says]);
        called(&w, &["agent start app-coord "]);
        assert_eq!(calls(&w, "gh auth login --hostname").is_empty(), with.is_empty(), "{url}");
    }
    let w = terminal();
    w.state().missing.push("gh");
    has(&starts(By::Init, &[&app(&w)]), &["gh isn't installed, and pull requests go through it"]);
    // A folder has nothing to do with it.
    let w = terminal();
    w.with("gh-logged-out");
    let desk = plain(&w, "desk");
    knows(&w, &desk);
    lacks(&starts(By::Init, &[&desk]), &["GitHub"]);
    not_called(&w, &["gh "]);
}

// --- The settings ---

/// Nothing was set for the project yet.
fn first_time() -> World {
    let w = terminal();
    fs::remove_file(w.folder().join("heel/projects/app.md")).unwrap();
    w
}

#[test]
fn the_first_time_the_settings_are_shown() {
    let w = first_time();
    has(&starts(By::Init, &[&app(&w)]), &["✓ the settings\n✓ the coordinator"]);
    called(&w, &[&format!("heel settings --start in {}", app(&w)), "agent start app-coord "]);
    assert_eq!(project_settings(&w), "");
    // What is changed there counts, for both.
    let w = first_time();
    w.says("table-sets", "- Permissions: manual\n- Coordinator model: opus\n");
    starts(By::Init, &[&app(&w)]);
    called(&w, &["--name app --permission-mode manual ", "--name app-general --permission-mode manual ", " --model opus"]);
    // Settings in the command are answer enough.
    let w = first_time();
    starts(By::Init, &[&app(&w), "--review", "thorough"]);
    not_called(&w, &["heel settings"]);
}

#[test]
fn leaving_the_settings_starts_nothing() {
    for status in ["130", "143", "3"] {
        let w = first_time();
        w.says("table-ends", status);
        let said = refuses(&w, By::Init, &[&app(&w)]);
        assert_eq!(said, "Nothing was started. To start it after all, run the same command again.");
    }
    // A herdr that this has just started goes again.
    let w = first_time();
    without_herdr(&w);
    w.says("table-ends", "130");
    let (ended, _) = heel(By::Init, &[&app(&w)]);
    assert_eq!((ended, calls(&w, "herdr server")), (Err(1), vec!["herdr server".to_owned(), "herdr server stop".to_owned()]));
    // But not one that was there before, and only took too long to answer: all that runs in it would end.
    let w = first_time();
    w.state().sets.remove("HERDR_ENV");
    w.says("herdr-slow", "workspace list");
    w.says("table-ends", "130");
    let (ended, _) = heel(By::Init, &[&app(&w)]);
    assert_eq!((ended, calls(&w, "herdr server")), (Err(1), vec!["herdr server".to_owned()]));
    // In the window of herdr's key there is no command to run again.
    let w = first_time();
    w.state().sets.insert("HERDR_PLUGIN_ENTRYPOINT_ID", "open".to_owned());
    w.says("table-ends", "130");
    assert_eq!(starts(By::Init, &[&app(&w)]), "");
    nothing_started(&w);
}

#[test]
fn without_the_table_the_defaults_count() {
    let none = "The table of the settings can't be shown now, so what is set counts, or else the defaults";
    for status in ["1", "2"] {
        let w = first_time();
        w.says("table-ends", status);
        has(&starts(By::Init, &[&app(&w)]), &[none, "✓ the coordinator"]);
    }
    // Whoever pressed the key may have meant another project.
    let window = |types: &str| {
        let w = first_time();
        w.state().sets.insert("HERDR_PLUGIN_ENTRYPOINT_ID", "open".to_owned());
        w.says("table-ends", "1");
        w.says("types", types);
        w
    };
    let w = window("n\n");
    has(&starts(By::Init, &[&app(&w)]), &[none, "Nothing was started"]);
    nothing_started(&w);
    has(&w.files().text("asked").unwrap(), &["app"]);
    let w = window("y\n");
    has(&starts(By::Init, &[&app(&w)]), &["✓ the coordinator"]);
    // Without a repository `heel open` has asked already.
    let w = window("");
    let desk = plain(&w, "desk");
    knows(&w, &desk);
    has(&starts(By::Init, &[&desk]), &["✓ the coordinator"]);
    assert_eq!(w.files().text("asked"), None);
}

#[test]
fn what_is_no_project_is_refused() {
    let w = terminal();
    let home = w.folder().to_string_lossy().into_owned();
    has(&refuses(&w, By::Init, &[&home]), &["isn't a project, so nothing was started", "heel init ~/code/website"]);
    has(&refuses(&w, By::Init, &["/"]), &["name must match"]);
    w.with("no-commit");
    has(&refuses(&w, By::Init, &[&app(&w)]), &["has no commit yet"]);
    w.without("no-commit");
    w.state().missing.push("jq");
    has(&refuses(&w, By::Init, &[&app(&w)]), &["jq"]);
}

/// General first in herdr's sidebar, then the coordinator, then the topics, each where the project's first one was.
#[test]
fn they_get_their_places_in_the_sidebar() {
    let in_order = |by: By, words: &[&str], before: &[(&str, &str)]| {
        let w = herdr();
        w.with("lists-new");
        for (id, label) in before {
            if id.starts_with('o') {
                other(&w, id, label)
            } else {
                ours(&w, id, label)
            }
        }
        starts(by, words);
        sidebar(&w)
    };
    let all = [("o1", "o1"), ("a", "a"), ("o2", "coordinator"), ("b", "b"), ("o3", "o3")];
    assert_eq!(in_order(By::Init, &[], &all[..1]), "o1 w-general w-coordinator");
    assert_eq!(in_order(By::Init, &[], &all), "o1 w-general w-coordinator a o2 b o3");
    assert_eq!(in_order(By::Init, &["--no-general"], &[("a", "a"), ("o1", "o1")]), "w-coordinator a o1");
    assert_eq!(in_order(By::Name, &["web"], &[("o1", "o1"), ("g", "general"), ("a", "a")]), "o1 g w-web-coord a");
    // Without a repository too.
    let w = herdr();
    w.with("lists-new");
    other(&w, "o1", "o1");
    let desk = plain(&w, "desk");
    knows(&w, &desk);
    starts(By::Init, &[&desk]);
    assert_eq!(sidebar(&w), "o1 w-desk-general w-desk-coord");
}

/// It's only looks.
#[test]
fn they_start_also_where_herdr_cant_move_them() {
    let w = herdr();
    w.with("lists-new");
    w.state().sets.remove("HERDR_SOCKET_PATH");
    ours(&w, "a", "a");
    starts(By::Init, &[]);
    assert_eq!(sidebar(&w), "a w-coordinator w-general");
}
