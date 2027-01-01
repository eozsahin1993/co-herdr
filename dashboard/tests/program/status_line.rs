//! dashboard/status-line.sh, as Claude Code and the user's shell have to do with it. Which limits count, which line is the user's own and
//! what the setting says is checked in src/status_line/tests/.

use crate::home::{soon, Home};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

const USERS: &str = "home/.claude/settings.json";
const LIMITS: &str = "home/.config/heel/state/limits.json";

fn home() -> Home {
    let home = Home::new();
    home.is_installed();
    home
}

fn script(home: &Home, words: &[&str]) -> Command {
    home.script("dashboard/status-line.sh", words)
}

/// Runs it as Claude Code does, with that on its input. All that it says, where something goes wrong too.
#[track_caller]
fn given(home: &Home, status: i32, mut command: Command, input: &str) -> String {
    home.write("input", input);
    let said = home.ends(command.stdin(File::open(home.path("input")).unwrap()));
    assert_eq!(said.status, Some(status), "{said:?}");
    [said.out, said.words].concat()
}

/// What it shows with that input.
#[track_caller]
fn shows(home: &Home, input: &Value) -> String {
    given(home, 0, script(home, &[]), &format!("{input}\n"))
}

/// In the project, as that is told.
fn in_app(home: &Home, more: (&str, Value)) -> Value {
    let folder = home.path("code/app");
    let mut input = json!({"cwd": folder, "workspace": {"project_dir": folder}});
    input[more.0] = more.1;
    input
}

fn five(used: u64, resets: u64) -> Value {
    json!({"five_hour": {"used_percentage": used, "resets_at": resets}})
}

fn saved(home: &Home) -> Value {
    serde_json::from_str::<Value>(&home.text_of(LIMITS)).unwrap()["rate_limits"].clone()
}

fn has_line(home: &Home, settings: &str, command: &str) {
    home.write(settings, &json!({"statusLine": {"type": "command", "command": command}}).to_string());
}

#[test]
fn the_users_own_line_gets_the_input_and_shows() {
    let home = home();
    has_line(&home, USERS, r#"cat >"$HOME/got"; printf "\033[32mmine\033[0m\ntwo""#);
    let input = in_app(&home, ("rate_limits", five(12, 2_000_000_000)));
    assert_eq!(shows(&home, &input), "\x1b[32mmine\x1b[0m\ntwo");
    assert_eq!(home.text_of("home/got"), home.text_of("input"));
    assert_eq!(saved(&home), five(12, 2_000_000_000));
}

/// The input is larger than a pipe holds, so writing it to one that nobody reads always fails.
#[test]
fn a_line_that_reads_none_of_its_input_shows_too() {
    let home = home();
    let input = in_app(&home, ("more", json!("x".repeat(1_000_000)))).to_string();
    for (line, status) in [("echo mine", 0), ("echo mine; exit 3", 3)] {
        has_line(&home, USERS, line);
        assert_eq!(given(&home, status, script(&home, &[]), &input), "mine");
    }
}

/// TMPDIR stays as it was when the session began, and people clear such folders.
#[test]
fn the_users_own_line_shows_without_a_temporary_folder() {
    let home = home();
    has_line(&home, USERS, "cat");
    let mut line = script(&home, &[]);
    line.env("TMPDIR", home.path("no/such"));
    assert_eq!(given(&home, 0, line, "{\"a\": 1}\n"), r#"{"a": 1}"#);
}

/// For a session in no project, and for one that is started without saying where.
#[test]
fn the_folder_it_runs_in_counts_if_none_is_told() {
    let home = home();
    has_line(&home, USERS, "echo user");
    home.write("here/.claude/settings.json", r#"{"statusLine": {"type": "command", "command": "echo here", "padding": 3}}"#);
    home.goes_to("here");
    assert_eq!(shows(&home, &json!({})), "here");
    let settings = given(&home, 0, script(&home, &["--settings"]), "");
    assert_eq!(serde_json::from_str::<Value>(&settings).unwrap()["statusLine"]["padding"], 3);
}

/// Every open session writes it, whenever it likes.
#[test]
fn many_at_once_leave_a_whole_file() {
    let home = home();
    let all: Vec<_> = (1..=12)
        .map(|used| {
            let input = format!("input-{used}");
            home.write(&input, &json!({"rate_limits": five(used, 2_000_000_000)}).to_string());
            script(&home, &[]).stdin(File::open(home.path(&input)).unwrap()).spawn().unwrap()
        })
        .collect();
    for mut one in all {
        assert!(one.wait().unwrap().success());
    }
    let used = saved(&home)["five_hour"]["used_percentage"].as_u64().unwrap();
    assert_eq!(saved(&home), five(used, 2_000_000_000));
    let there: Vec<_> = fs::read_dir(home.path("home/.config/heel/state")).unwrap().map(|one| one.unwrap().file_name()).collect();
    assert_eq!(there, ["limits.json"]);
}

#[test]
fn a_failing_line_still_fails() {
    let home = home();
    has_line(&home, USERS, "exit 3");
    given(&home, 3, script(&home, &[]), "{}\n");
}

#[test]
fn this_script_as_the_users_own_does_not_loop() {
    let home = home();
    has_line(&home, USERS, &format!("'{}'", home.path("heel/dashboard/status-line.sh").display()));
    assert_eq!(shows(&home, &in_app(&home, ("rate_limits", five(12, 2_000_000_000)))), "");
}

/// The shell Claude Code runs it in takes the command apart.
#[test]
fn a_folder_with_a_space_or_outside_home_works() {
    let home = Home::new();
    home.clones_heel(); // it's installed in none but that folder
    for place in ["home/my config", "else where", "home/conf"].map(|place| home.path(place)) {
        fs::create_dir_all(place.join("heel")).unwrap();
        symlink(home.path("heel/dashboard"), place.join("heel/dashboard")).unwrap();
        let there = |mut command: Command| {
            command.env("XDG_CONFIG_HOME", &place);
            command
        };
        let settings = given(&home, 0, there(script(&home, &["--settings", home.path("").to_str().unwrap()])), "");
        let line = serde_json::from_str::<Value>(&settings).unwrap()["statusLine"]["command"].as_str().unwrap().to_owned();
        let mut shell = home.command("/bin/sh");
        shell.args(["-c", &line]);
        given(&home, 0, there(shell), &json!({"rate_limits": five(5, 9_999_999_999)}).to_string());
        let limits = fs::read_to_string(place.join("heel/state/limits.json")).unwrap_or_default();
        assert!(limits.contains("9999999999"), "the limits went elsewhere: {line}");
    }
}

/// As after a `git pull` that changed the program. A session that starts then would go without its status line for as long as it's open.
#[test]
fn without_the_program_there_is_no_line_until_it_is_fetched() {
    let home = home();
    has_line(&home, USERS, "echo mine");
    home.has_no_program();
    let fetch = home.path("heel/dashboard/fetch.sh");
    let fetched = home.path("fetched");
    home.has_command("fetch", &format!("#!/bin/sh\ntouch '{}'\n", fetched.display()));
    fs::rename(home.path("bin/fetch"), &fetch).unwrap();
    assert_eq!(shows(&home, &json!({})), "");
    soon("fetched for the next time", || Path::new(&fetched).exists().then_some(()));
    let settings = given(&home, 0, script(&home, &["--settings", home.path("code/app").to_str().unwrap()]), "");
    let line = format!("'{}'", home.path("home/.config/heel/dashboard/status-line.sh").display());
    assert_eq!(settings, format!(r#"{{"statusLine":{{"type":"command","command":"{line}"}}}}"#));
}
