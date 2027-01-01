//! `heel init` and `heel <name>` as someone types them: in a real terminal, with the real git, what others ask there, and Ctrl-C. And what
//! bin/heel hands over. All else that they do is checked in src/init/tests/.

use crate::home::{soon, Home, Said};
use crate::terminal::Terminal;
use serde_json::json;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::{env, fs};

const DOWN: &str = "\x1b[B";
const RIGHT: &str = "\x1b[C";
const CTRL_C: &str = "\x03";
/// What is above the table of the settings, before the first coordinator of a project starts.
pub const TABLE: &str = "how it will work here";
const STOPPED: &str = "Stopped. Run the same command again, and it goes on from there.";

/// Heel is installed, and Claude knows the project, and GitHub the user. Nobody has looked at the project's settings yet.
pub fn first_time() -> Home {
    let home = Home::new();
    home.is_installed();
    home.write("home/.config/heel/coordinator.md", "role\n");
    let mut knows = json!({"hasCompletedOnboarding": true, "projects": {}});
    knows["projects"][repo(&home)] = json!({"hasTrustDialogAccepted": true});
    home.write("home/.claude.json", &knows.to_string());
    home.git("remote set-url origin https://github.com/example/app.git");
    home
}

/// The same, and the settings were looked at.
fn ready() -> Home {
    let home = first_time();
    home.setting("Review: skim");
    home
}

pub fn repo(home: &Home) -> String {
    home.path("code/app").to_str().unwrap().to_owned()
}

/// In a terminal.
fn typed(home: &Home, words: &[&str]) -> Terminal {
    Terminal::runs(home, &home.script("bin/heel", words), "")
}

/// Without one, as in a script.
#[track_caller]
fn heel(home: &Home, status: i32, words: &[&str]) -> Said {
    let said = home.ends(&mut home.script("bin/heel", words));
    assert_eq!(said.status, Some(status), "{words:?}: {said:#?}");
    said
}

/// How it ended, once it has. All that the terminal got.
#[track_caller]
pub fn ends(terminal: Terminal, status: i32) -> String {
    let (its, all) = terminal.ends_by_itself();
    assert_eq!(its, status, "{all}");
    all
}

#[track_caller]
pub fn has(all: &str, texts: &[&str]) {
    texts.iter().for_each(|text| assert!(all.contains(text), "no {text:?} in {all}"));
}

#[track_caller]
pub fn lacks(all: &str, texts: &[&str]) {
    texts.iter().for_each(|text| assert!(!all.contains(text), "{text:?} in {all}"));
}

#[track_caller]
fn nothing_started(home: &Home) {
    [" create ", "agent start", "herdr server"].iter().for_each(|call| home.not_called(call));
}

/// Those that are there now, by the real git.
fn branches(home: &Home) -> String {
    home.git("for-each-ref --format=%(refname:lstrip=2) refs/heads").replace('\n', " ")
}

fn sets(home: &Home, name: &str, value: &str) {
    home.sets.borrow_mut().insert(name.into(), value.into());
}

#[test]
fn in_a_terminal_it_starts_both_and_shows_the_coordinator() {
    let home = ready();
    let all = ends(typed(&home, &["init"]), 0);
    has(&all, &["✓ the coordinator", "✓ general, for questions that aren't tasks"]);
    lacks(&all, &["Trust", "GitHub", "workspace wNew", "herdr opened"]);
    for call in ["agent start app-coord ", "agent start app-general ", "agent focus app-coord"] {
        home.called(&format!("herdr {call}"));
    }
    assert_eq!(branches(&home), "app-coord app-general main");
}

#[test]
fn outside_herdr_it_starts_it_and_becomes_it() {
    let home = ready();
    home.write("fake/herdr-down", "");
    sets(&home, "HERDR_ENV", "");
    has(&ends(typed(&home, &["init"]), 0), &["herdr is running", "To leave: ctrl+b, then q", "herdr opened"]);
    home.called("herdr server");
}

/// What Claude Code and gh ask, they ask themselves, in the same terminal.
#[test]
fn others_ask_their_own_questions() {
    let home = ready();
    home.write("home/.claude.json", r#"{"hasCompletedOnboarding": true}"#);
    home.write("fake/gh-logged-out", "");
    let answers = |answer: &str| {
        let mut it = typed(&home, &["init"]);
        it.draws("Trust this folder?");
        it.types(answer);
        it
    };
    sets(&home, "HERDR_ENV", "");
    has(&ends(answers("no\r"), 1), &["nothing was started"]);
    nothing_started(&home);
    sets(&home, "HERDR_ENV", "1");
    let all = ends(answers("yes\r"), 0);
    has(&all, &["Claude Code asks whether you trust this folder", "This is GitHub's own login"]);
    home.called(&format!("claude /exit in {}", repo(&home)));
    home.called("gh auth login --hostname github.com --web --git-protocol https");
    home.called("herdr agent start app-coord ");
}

/// That command begins what it does with those words, and doesn't end by itself. All else it does as before.
fn is_slow(home: &Home, command: &str, words: &str) {
    let (began, real) = (home.path("began"), made_up(command));
    let slow = format!("case \"$*\" in \"{words}\"*) : >'{}'; exec sleep 50 ;; esac", began.display());
    home.has_command(command, &format!("#!/bin/sh\n{slow}\nexec '{}' \"$@\"\n", real.display()));
}

fn made_up(command: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fakes").join(command)
}

#[test]
fn ctrl_c_says_how_to_go_on() {
    let home = ready();
    home.write("fake/gh-logged-out", "");
    let stops = || {
        let mut it = typed(&home, &["init"]);
        it.until("begun", |_| home.path("began").exists().then_some(()));
        it.types(CTRL_C);
        has(&ends(it, 130), &[STOPPED]);
        fs::remove_file(home.path("began")).unwrap();
    };
    // While another program has the terminal.
    is_slow(&home, "gh", "auth login --hostname");
    stops();
    nothing_started(&home);
    // And while it waits for herdr. How the same command goes on from there is in src/init/tests/mod.rs.
    fs::remove_file(home.path("bin/gh")).unwrap();
    fs::remove_file(home.path("fake/gh-logged-out")).unwrap();
    is_slow(&home, "herdr", "agent start app-coord");
    stops();
    home.not_called("agent start app-general");
    assert_eq!(branches(&home), "app-coord main");
}

#[test]
fn what_is_changed_in_the_settings_counts() {
    let home = first_time();
    let own = || fs::read_to_string(home.path("home/.config/heel/projects/app.md")).unwrap_or_default();
    let mut it = typed(&home, &["init"]);
    it.shows(TABLE);
    it.types(DOWN);
    it.types(RIGHT);
    soon("changed", || own().contains("\n- Merge: me\n").then_some(()));
    it.types("\r");
    has(&ends(it, 0), &["✓ the settings"]);
    assert_eq!(own().lines().filter(|line| line.starts_with("- ")).collect::<Vec<_>>(), ["- Merge: me"]);
    home.called("herdr agent start app-coord ");
}

#[test]
fn leaving_the_settings_starts_nothing() {
    let home = first_time();
    for key in ["q", CTRL_C] {
        let mut it = typed(&home, &["init"]);
        it.shows(TABLE);
        it.types(key);
        let all = ends(it, 1);
        has(&all, &["Nothing was started."]);
        lacks(&all, &["Stopped."]);
        nothing_started(&home);
    }
}

/// The dashboard that is installed is another one, as after an update, whose program isn't there yet and can't be had.
pub fn has_no_table(home: &Home) {
    let other = home.path("other/dashboard");
    fs::create_dir_all(&other).unwrap();
    for one in fs::read_dir(home.path("heel/dashboard")).unwrap().map(|one| one.unwrap()) {
        if one.file_name() != "bin" {
            symlink(one.path(), other.join(one.file_name())).unwrap();
        }
    }
    let link = home.path("home/.config/heel/dashboard");
    fs::remove_file(&link).unwrap();
    symlink(other, link).unwrap();
    home.has_command("curl", "#!/bin/sh\nexit 6\n");
}

#[test]
fn without_the_table_the_defaults_count() {
    let home = first_time();
    has_no_table(&home);
    has(&ends(typed(&home, &["init"]), 0), &["can't be shown now, so what is set counts, or else the defaults"]);
    home.called("herdr agent start app-coord ");
}

#[test]
fn without_a_terminal_nothing_is_asked() {
    let home = ready();
    home.write("home/.claude.json", "{}");
    home.write("fake/gh-logged-out", "");
    heel(&home, 0, &["init", &repo(&home)]).has("coordinator app (app-coord in herdr): workspace wNew");
    ["claude /exit", "gh auth login", "agent focus"].iter().for_each(|call| home.not_called(call));
}

#[test]
fn by_name_it_writes_its_flags_down_and_starts_one() {
    let home = ready();
    let tree = home.path("fake/worktrees/web-coord");
    heel(&home, 0, &["web", &repo(&home), "--merge", "coordinator", "--compact-at", "150k"]).has(&format!(
        "coordinator web (web-coord in herdr): workspace wNew, pane pNew, branch web-coord from main, {}, permissions auto, \
         compacts at 150000 tokens",
        tree.display()
    ));
    assert!(home.text_of("home/.config/heel/projects/app.md").contains("\n- Merge: me\n"));
    assert_eq!(branches(&home), "main web-coord");
    // As a folder is typed.
    home.goes_to("code");
    heel(&home, 0, &["two", "app/../../code/app"]);
    home.called(&format!("worktree create --cwd {} --branch two-coord", repo(&home)));
}

#[test]
fn a_wrong_call_starts_nothing() {
    let home = ready();
    heel(&home, 2, &["web", "--nonsense"]).has("heel: there is no flag --nonsense. See: heel help name");
    heel(&home, 2, &["init", &repo(&home), "extra"]);
    let plain = home.path("home");
    heel(&home, 1, &["web", plain.to_str().unwrap()]).has(&format!("heel: {} is not a git repository", plain.display()));
    home.goes_to("home");
    has(&ends(typed(&home, &["init"]), 1), &["isn't a project, so nothing was started"]);
    home.goes_to("new");
    home.git("init -q");
    heel(&home, 1, &["init", home.path("new").to_str().unwrap()]).has("has no commit yet");
    nothing_started(&home);
}

/// As when heel runs in a coordinator that compacts early, or the user's shell exports these.
#[test]
fn a_size_in_the_callers_environment_is_not_passed_on() {
    let home = ready();
    for name in ["CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", "CLAUDE_CODE_AUTO_COMPACT_WINDOW"] {
        sets(&home, name, "120000");
    }
    heel(&home, 0, &["init", &repo(&home)]);
    home.called("agent start app-general ");
    home.not_called("autoCompactWindow");
    heel(&home, 0, &["web", &repo(&home)]);
    home.called("agent start web-coord ");
    assert!(!home.path("fake/compact-env").exists(), "{}", home.text_of("fake/compact-env"));
}

#[test]
fn the_default_branch_of_a_local_repository_counts() {
    let home = ready();
    home.goes_to("trunk");
    home.git("init -q");
    home.git("symbolic-ref HEAD refs/heads/trunk");
    home.git("commit -q --allow-empty -m first");
    heel(&home, 0, &["init", home.path("trunk").to_str().unwrap()]).has("branch trunk-coord from trunk");
}

/// As right after get.sh, in the same terminal window: herdr and Claude are in ~/.local/bin, which isn't on the PATH yet.
#[test]
fn what_is_beside_heel_is_found_without_the_path() {
    let home = ready();
    for (folder, commands) in [("home/.local/bin", ["herdr", "claude"]), ("few", ["gh", "curl"])] {
        fs::create_dir_all(home.path(folder)).unwrap();
        commands.iter().for_each(|one| symlink(made_up(one), home.path(folder).join(one)).unwrap());
    }
    let path = env::split_paths(&home.sets.borrow()["PATH".as_ref() as &std::ffi::OsStr]).collect::<Vec<_>>();
    // What else is needed can be beside a herdr or a claude of whoever runs the tests.
    for needed in ["jq", "git"] {
        let found = path.iter().map(|folder| folder.join(needed)).find(|one| one.is_file()).expect(needed);
        symlink(found, home.path("few").join(needed)).unwrap();
    }
    let without = path.into_iter().filter(|folder| ["herdr", "claude"].iter().all(|one| !folder.join(one).exists()));
    let few = env::join_paths([home.path("few")].into_iter().chain(without)).unwrap();
    home.sets.borrow_mut().insert("PATH".into(), few);
    let none = home.ends(home.command("sh").args(["-c", "command -v herdr claude"]));
    assert_eq!(none.out, "", "one is on the PATH");
    heel(&home, 0, &["init", &repo(&home)]);
    home.called("herdr agent start app-coord ");
}
