//! `heel settings` in a terminal: the table, with the keys and clicks that a user gives it. What each value means and what a flip writes is
//! checked in src/settings/tests/mod.rs, and how it looks in table.rs beside that.

use crate::home::{soon, Home};
use crate::settings::settings;
use crate::terminal::Terminal;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const SHARED: &str = "home/.config/heel/settings.md";
const OWN: &str = "home/.config/heel/projects/app.md";
const DOWN: &str = "\x1b[B";
const RIGHT: &str = "\x1b[C";
const LEFT: &str = "\x1b[D";
const TAB: &str = "\t";
const ENTER: &str = "\r";
const ESC: &str = "\x1b";
const CTRL_C: &str = "\x03";

#[track_caller]
fn set(home: &Home, words: &[&str]) {
    let said = home.ends(&mut settings(home, &[&["set"], words].concat()));
    assert_eq!(said.status, Some(0), "{words:?}: {said:?}");
}

fn home() -> Home {
    let home = Home::new();
    home.clones_heel();
    home
}

fn some_settings() -> Home {
    let home = home();
    for words in [["--shared", "set", "Review", "skim"], ["--shared", "set", "Workers", "3"]] {
        assert_eq!(home.ends(&mut settings(&home, &words)).status, Some(0));
    }
    home
}

fn table(home: &Home, words: &[&str]) -> Terminal {
    Terminal::runs(home, &home.script("dashboard/show.sh", &[&["settings"], words].concat()), "")
}

/// Nothing if the file isn't there.
fn text(home: &Home, file: &str) -> String {
    fs::read_to_string(home.path(file)).unwrap_or_default()
}

/// The settings in that file.
fn lines(home: &Home, file: &str) -> Vec<String> {
    text(home, file).lines().filter(|line| line.starts_with("- ")).map(str::to_owned).collect()
}

/// The user is done with it.
#[track_caller]
fn done(terminal: Terminal) {
    assert_eq!(terminal.ends(|it| it.types("q")).status, 0);
}

/// The same after something went wrong. It says so once more and ends with 1, unless that was there to read for a second already.
fn done_after_that(terminal: Terminal) {
    terminal.ends(|it| it.types("q"));
}

/// Killed, so nothing was left for the end.
fn killed(terminal: Terminal) {
    terminal.ends_by(libc::SIGKILL);
}

#[test]
fn a_flip_is_saved_at_once_and_u_takes_it_back() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Settings for  app   all projects");
    it.types(RIGHT);
    it.shows("Saved for app. It was skim.");
    killed(it);
    assert_eq!(lines(&home, OWN), ["- Review: thorough"]);
    let mut it = table(&home, &[]);
    it.shows("this project · others: skim");
    it.types(RIGHT);
    it.shows("Saved for app");
    it.types("u");
    it.shows("it's thorough again");
    killed(it);
    assert_eq!(lines(&home, OWN), ["- Review: thorough"]);
    assert_eq!(lines(&home, SHARED), ["- Review: skim", "- Workers: 3"]);
}

#[test]
fn flips_in_a_row_are_one_change() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Review");
    it.types(&RIGHT.repeat(4));
    it.shows("It was skim.");
    it.types("u");
    it.shows("it's skim again");
    done(it);
    assert!(!text(&home, OWN).contains("Review"), "{}", text(&home, OWN));
}

/// All projects got the project's value in between. Its own line has to come back all the same.
#[test]
fn undo_goes_all_the_way_back() {
    let home = some_settings();
    set(&home, &["Review", "thorough"]);
    let mut it = table(&home, &[]);
    it.shows("this project");
    it.types(&[TAB, RIGHT].concat());
    it.shows("Saved for all projects");
    it.types(&[TAB, LEFT, LEFT].concat());
    it.shows("It was thorough");
    for back in ["it's thorough again", "it's skim again"] {
        it.types("u");
        it.shows(back);
    }
    done(it);
    assert_eq!(lines(&home, OWN), ["- Review: thorough"]);
    assert_eq!(lines(&home, SHARED), ["- Review: skim", "- Workers: 3"]);
}

/// Its line was above another one, and is there again.
#[test]
fn undo_leaves_the_file_as_it_was() {
    let home = home();
    set(&home, &["Resume", "off"]);
    set(&home, &["PRs", "stacked"]);
    let before = home.text_of(OWN);
    let mut it = table(&home, &[]);
    it.clicks_row("Resume");
    it.types(RIGHT);
    it.shows("app follows all projects again");
    it.types("u");
    it.shows("it's off again");
    done(it);
    assert_eq!(home.text_of(OWN), before);
}

#[test]
fn undo_leaves_what_another_session_set() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Review");
    it.types(RIGHT);
    it.shows("It was skim.");
    soon("saved", || text(&home, OWN).contains("- Review: thorough").then_some(()));
    set(&home, &["Review", "none"]);
    it.shows("‹ none ›");
    it.types("u");
    it.shows("Not undone: Review was changed elsewhere");
    done_after_that(it);
    assert!(text(&home, OWN).contains("- Review: none"), "{}", text(&home, OWN));
}

#[test]
fn a_model_and_an_effort_can_be_typed() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Review");
    it.types(&DOWN.repeat(9));
    it.shows("The model of leads");
    it.types(&[ENTER, "opus xhigh", ENTER].concat());
    it.shows("Saved for app. It was default");
    it.shows("‹ xhigh ›");
    done(it);
    assert_eq!(lines(&home, OWN), ["- Lead model: opus", "- Lead effort: xhigh"]);
}

#[test]
fn all_projects_are_another_tab() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Review");
    it.types(TAB);
    it.shows("only app");
    it.types(RIGHT);
    it.shows("Saved for all projects. It was skim.");
    done(it);
    assert!(text(&home, SHARED).contains("- Review: thorough"), "{}", text(&home, SHARED));
    assert!(!text(&home, OWN).contains("Review"), "{}", text(&home, OWN));
}

#[test]
fn the_mouse_does_the_same() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.clicks(" all projects ");
    it.shows("only app");
    it.clicks_row("PRs ");
    it.clicks(" stacked ");
    it.shows("Saved for all projects");
    it.clicks(" app ");
    it.shows("tab all projects");
    it.clicks_row("Permissions ");
    it.shows("▌ Permissions ");
    it.clicks_in("Permissions ", " ›");
    it.shows("Saved for app");
    it.ends_by(libc::SIGTERM);
    assert!(text(&home, SHARED).contains("- PRs: stacked"), "{}", text(&home, SHARED));
    let own = lines(&home, OWN);
    assert!(own.len() == 1 && own[0].starts_with("- Permissions: "), "{own:?}");
}

/// A busy computer can get all of it at once.
#[test]
fn keys_and_clicks_count_in_their_order() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    let (row, _) = it.shows("PRs ");
    it.types(&format!("{RIGHT}\x1b[<0;3;{row}M\x1b[<0;3;{row}m{ENTER}"));
    it.shows("‹ thorough ›");
    it.shows("‹ stacked ›");
    done(it);
    assert_eq!(lines(&home, OWN), ["- Review: thorough", "- PRs: stacked"]);
}

#[test]
fn another_model_can_be_typed() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Review");
    it.types(&DOWN.repeat(9));
    it.shows("The model of leads");
    it.types(ENTER);
    it.shows("Type a model");
    it.types("claude-opus-5x\x7f");
    it.types(ENTER);
    it.shows("Saved for app");
    it.types(ENTER);
    it.types("nothing");
    it.shows("nothing");
    it.types(ESC);
    it.shows("enter type a model");
    it.ends_by(libc::SIGTERM);
    assert_eq!(lines(&home, OWN), ["- Lead model: claude-opus-5"]);
}

#[test]
fn what_cant_be_is_refused_and_said() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("Review");
    it.types(&DOWN.repeat(4));
    it.shows("How many leads");
    it.types(&[ENTER, "0", ENTER].concat());
    it.shows("Not saved: Busy at once can be");
    done_after_that(it);
    assert!(!text(&home, OWN).contains("Workers"), "{}", text(&home, OWN));
}

#[test]
fn the_defaults_say_what_they_are_now() {
    let home = home();
    let mut it = table(&home, &[]);
    it.shows("default (opus)");
    it.shows("default (xhigh)");
    it.ends_by(libc::SIGTERM);
}

/// `heel init` runs it before it starts anything. Its exit status says whether to go on.
#[test]
fn the_first_look_goes_on_with_enter_and_not_with_q() {
    let home = home();
    home.goes_to("desk"); // no repository, no settings, and not in herdr
    home.sets.borrow_mut().insert("HERDR_ENV".into(), "".into());
    let mut it = table(&home, &["--start"]);
    for text in ["Settings for  desk   all projects", "This is how it will work here", "enter start"] {
        it.shows(text);
    }
    assert_eq!(it.ends(|it| it.types(ENTER)).status, 0);
    for keys in ["q", CTRL_C] {
        let mut it = table(&home, &["--start"]);
        it.shows("q start nothing");
        assert_eq!(it.ends(|it| it.types(keys)).status, 3, "{keys:?}");
    }
    let mut it = table(&home, &["--start"]);
    it.shows("q start nothing");
    assert_eq!(it.ends_by(libc::SIGTERM).status, 3);
    assert!(!home.path("home/.config/heel").exists(), "it wrote something");
    // Only what was changed is written, and before it goes on.
    let mut it = table(&home, &["--start"]);
    it.shows("Merge");
    assert_eq!(it.ends(|it| it.types(&[DOWN, RIGHT, ENTER].concat())).status, 0);
    assert_eq!(lines(&home, "home/.config/heel/projects/desk.md"), ["- Merge: me"]);
    assert_eq!(text(&home, SHARED), "");
}

/// The last flip is written, however it ends, and the terminal is as before.
#[test]
fn it_ends_without_losing_a_flip() {
    for end in ["q", CTRL_C, "a signal"] {
        let home = some_settings();
        let mut it = table(&home, &[]);
        it.shows("Review");
        it.types(RIGHT);
        it.shows("‹ thorough ›");
        let left = if end == "a signal" { it.ends_by(libc::SIGTERM) } else { it.ends(|it| it.types(end)) };
        assert!(text(&home, OWN).contains("- Review: thorough"), "after {end:?}: {}", text(&home, OWN));
        assert!(left.status == 0 && left.input, "after {end:?}: {}", left.status);
    }
}

#[test]
fn what_someone_else_changes_shows() {
    let home = some_settings();
    let mut it = table(&home, &[]);
    it.shows("‹ single ›");
    set(&home, &["PRs", "stacked"]);
    it.shows("‹ stacked ›");
    it.ends_by(libc::SIGTERM);
}

#[test]
fn outside_a_project_there_is_one_tab() {
    let home = some_settings();
    home.goes_to("desk");
    let mut it = table(&home, &[]);
    it.shows("Settings for  all projects");
    it.types(&[TAB, RIGHT].concat());
    it.shows("Saved for all projects");
    it.ends_by(libc::SIGTERM);
    assert!(text(&home, SHARED).contains("- Review: thorough"), "{}", text(&home, SHARED));
    assert!(!home.path("home/.config/heel/projects").exists(), "it made a project of it");
}

#[test]
fn settings_that_cant_be_read_are_said() {
    let home = some_settings();
    fs::set_permissions(home.path(SHARED), fs::Permissions::from_mode(0o0)).unwrap();
    let said = home.ends(&mut home.script("dashboard/show.sh", &["settings"]));
    assert_eq!(said.status, Some(1), "{said:?}");
    said.has("heel: the settings can't be read").has("settings.md");
}
