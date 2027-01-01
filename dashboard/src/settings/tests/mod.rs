//! The settings, side by side in one process: each check has a folder of its own and calls what settings.sh calls. They have
//! the names that they had in tests/test-settings.sh and tests/test-flip.sh. What needs the program itself is in
//! dashboard/tests/program/settings.rs. In a folder of its own, so that a change of the tests alone needs no new program.

mod disk;
mod table;

use super::data::agents::Agents;
use super::data::editor::{called, Editor};
use super::data::files::{change_places, IN_STEPS, IS_LATER, TRIES};
use super::data::place::Place;
use super::logic::catalog::{Key, KEYS};
use super::logic::commands::{Told, Wrong};
use super::logic::in_force::Project;
use super::view::print;
use crate::starter::is_at_the_top;
use crate::world::World;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A made-up world with settings, and a project "app" in it. The one that this runs in is another.
struct App {
    world: World,
    place: Place,
    /// What the last call printed, and what it said was wrong.
    out: String,
}

/// A call of settings.sh in one text, with " | " between its words.
fn words(call: &str) -> Vec<&str> {
    call.split(" | ").collect()
}

/// The settings and rules in a text.
fn items(text: &str) -> String {
    text.lines().filter(|line| line.starts_with("- ")).collect::<Vec<_>>().join("\n")
}

impl App {
    fn new() -> Self {
        let world = World::new();
        world.goes_to("here");
        let [data, queue] = ["heel", "queue.sh"].map(|name| world.folder().join(name).to_string_lossy().into_owned());
        let place = Place { data, agents: Agents { apart: false }, queue, patience: Duration::from_secs(30) };
        App { world, place, out: String::new() }
    }

    fn call_in(&mut self, project: &str, args: &[&str]) -> Option<Wrong> {
        let args: Vec<&str> = ["--project", project].iter().chain(args).copied().collect();
        self.heard(called(&self.place, &args))
    }

    fn heard(&mut self, (told, wrong): (Vec<Told>, Option<Wrong>)) -> Option<Wrong> {
        let mut lines: Vec<String> = told.iter().map(|told| print::text(told, false)).collect();
        if let Some(Wrong::Said(why)) = &wrong {
            lines.push(format!("settings.sh: {why}"));
        }
        self.out = lines.join("\n");
        wrong
    }

    /// It passes with those words, for that project.
    #[track_caller]
    fn passes_in(&mut self, project: &str, args: &[&str]) -> &str {
        let wrong = self.call_in(project, args);
        assert_eq!(wrong, None, "{args:?}");
        &self.out
    }

    #[track_caller]
    fn passes(&mut self, call: &str) -> &str {
        self.passes_in("app", &words(call))
    }

    #[track_caller]
    fn refuses(&mut self, call: &str) -> &str {
        let wrong = self.call_in("app", &words(call));
        assert!(matches!(wrong, Some(Wrong::Said(_))), "{call}: {wrong:?} {}", self.out);
        &self.out
    }

    #[track_caller]
    fn is_no_call(&mut self, call: &[&str]) {
        assert_eq!(self.call_in("app", call), Some(Wrong::Usage), "{call:?}");
    }

    #[track_caller]
    fn is(&mut self, key: &str, value: &str) {
        assert_eq!(self.passes_in("app", &["get", key]), value, "{key}");
    }

    #[track_caller]
    fn has(&self, text: &str) {
        assert!(self.out.contains(text), "no {text:?} in:\n{}", self.out);
    }

    #[track_caller]
    fn lacks(&self, text: &str) {
        assert!(!self.out.contains(text), "{text:?} in:\n{}", self.out);
    }

    fn file(&self) -> String {
        format!("{}/projects/app.md", self.place.data)
    }

    fn notes(&self) -> String {
        format!("{}/projects/notes/app.md", self.place.data)
    }

    fn shared(&self) -> String {
        format!("{}/settings.md", self.place.data)
    }

    #[track_caller]
    fn read(&self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    fn write(&self, path: &str, content: &str) {
        fs::create_dir_all(PathBuf::from(path).parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// The project's file, written by hand, as settings.sh refuses a wrong value.
    fn by_hand(&self, key: &str, value: &str) {
        self.write(&self.file(), &format!("- {key}: {value}\n"));
    }

    /// The settings and rules in the project's file.
    fn lines(&self) -> String {
        items(&fs::read_to_string(self.file()).unwrap_or_default())
    }

    fn shared_lines(&self) -> String {
        items(&fs::read_to_string(self.shared()).unwrap_or_default())
    }

    fn noted(&self) -> String {
        items(&fs::read_to_string(self.notes()).unwrap_or_default())
    }

    /// The project's lines, but for the empty one that says that its Worker model is for workers alone.
    fn pinned(&self) -> String {
        self.lines().lines().filter(|line| *line != "- Lead model:").collect::<Vec<_>>().join("\n")
    }

    /// All files there, with what is in them.
    fn all(&self) -> Vec<(PathBuf, String)> {
        fn look(folder: PathBuf, found: &mut Vec<(PathBuf, String)>) {
            for entry in fs::read_dir(folder).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(path, found);
                } else {
                    found.push((path.clone(), fs::read_to_string(path).unwrap()));
                }
            }
        }
        let mut found = Vec::new();
        look(PathBuf::from(&self.place.data), &mut found);
        found.retain(|(path, _)| !path.to_string_lossy().contains("/state/"));
        found.sort();
        found
    }

    /// The table, and a setting's fields in its line there, from 1 on.
    #[track_caller]
    fn field(&mut self, key: &str, number: usize) -> String {
        self.passes("table");
        let line = self.out.lines().find(|line| line.starts_with(&format!("setting\t{key}\t")));
        line.unwrap_or_else(|| panic!("no {key}")).split('\t').nth(number - 1).unwrap().to_owned()
    }

    /// A project's file from before, with a bit of everything.
    fn old_file(&self) -> &'static str {
        self.write(&self.file(), OLD_FILE);
        OLD_FILE
    }

    /// Files from when Worker model was for leads too.
    fn older_models(&self) {
        self.write(&self.shared(), "# All projects\n\n- Review: skim\n- Worker model: opus\n- a rule\n");
        self.write(&self.file(), "# app\n\n- Worker model: sonnet\n\n  but opus for the parser\n- Merge: me\n");
        self.write(&self.web(), "# web\n\n- Merge: me\n");
    }

    fn web(&self) -> String {
        format!("{}/projects/web.md", self.place.data)
    }

    /// Tidy up, with someone else at work: `work` gets the file that is about to be looked at the last time, or was just now.
    fn tidy_with(&mut self, work: impl FnMut(&str, bool) + 'static) -> Option<Wrong> {
        let editor = Editor::new(&self.place, &Project::named("app"));
        *editor.files.meanwhile.borrow_mut() = Some(Box::new(work));
        self.heard(editor.run(&["tidy"]))
    }
}

/// A text without its first lines, the title and the words below it.
fn body(text: &str) -> String {
    text.lines().skip(4).collect::<Vec<_>>().join("\n")
}

fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn mode(path: &str, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

const OLD_FILE: &str = r#"# app

What the coordinator follows in this project. Tell it to change something, or edit this file.

- Review: skim
- Setup: npm ci && printf '%s\n' "\t"
- Merge: me
- Two at a time at most
  when CI is slow

## Mine

Some words of my own.

- PRs: stacked
- Compact at: 200k
  as the chats are long here

## Next up

- Merge: should leads do it?
- After merge: in a terminal, run it (#4)
  and then once more

## Below

- the last rule
"#;

// --- Set, get, add, remove ---

#[test]
fn the_usage_is_at_the_top() {
    assert!(is_at_the_top(print::USAGE, include_str!("../mod.rs")));
}

#[test]
fn set_replaces_only_its_own_line() {
    let mut app = App::new();
    app.passes("set | Review | skim");
    app.passes("set | Workers | 2");
    app.passes("add | Review: the old way is a line of its own");
    app.passes("set | Review by | me");
    app.passes("set | Workers | 3");
    assert_eq!(app.lines(), "- Review: skim\n- Workers: 3");
    assert_eq!(app.noted(), "- Review: the old way is a line of its own\n- Review by: me");
}

#[test]
fn an_added_line_keeps_its_backslashes_and_percents() {
    let mut app = App::new();
    app.passes(r#"add | use printf "%s\n" & never echo"#);
    assert_eq!(app.noted(), r#"- use printf "%s\n" & never echo"#);
}

#[test]
fn other_lines_with_backslashes_survive_a_set_and_a_remove() {
    let mut app = App::new();
    app.passes(r"add | split on \t");
    app.passes("set | Setup | x");
    app.passes("remove | Setup");
    assert_eq!(app.noted(), r"- split on \t");
}

#[test]
fn a_key_with_a_backslash_matches_only_itself() {
    let mut app = App::new();
    app.passes(r"add | a\tb: one");
    app.is(r"a\tb", "one");
    app.passes(r"remove | a\tb");
    assert_eq!(app.noted(), "");
}

#[test]
fn add_works_again_when_the_file_exists() {
    let mut app = App::new();
    app.passes("add | one");
    app.passes("add | two");
    assert_eq!(app.noted(), "- one\n- two");
}

#[test]
fn remove_takes_out_one_setting() {
    let mut app = App::new();
    app.passes("set | Review | skim");
    app.passes("set | Merge | me");
    app.passes("remove | Review");
    assert_eq!(app.lines(), "- Merge: me");
}

#[test]
fn a_line_break_cant_add_a_setting() {
    let mut app = App::new();
    app.passes("add | one\n- Merge: me");
    app.passes("--shared | add | two\n- Review: none");
    app.is("Merge", "you");
    app.is("Review", "skim");
}

#[test]
fn a_setting_added_as_a_line_is_a_setting() {
    let mut app = App::new();
    app.passes("add | Merge: me");
    app.is("Merge", "me");
    app.passes("--shared | add | Workers: 2");
    app.is("Workers", "2");
}

#[test]
fn a_folder_may_have_any_name() {
    let mut app = App::new();
    for name in ["a list b", "a once b", "-x", "it's $HOME & co"] {
        let path = |folder: &str| format!("{}/projects/{folder}{name}.md", app.place.data);
        app.write(&path(""), "- Review: none\n- a rule\n\n## Next up\n\n- an idea\n");
        let notes = path("notes/");
        app.passes_in(name, &["set", "Merge", "me"]);
        app.passes_in(name, &["add", "a rule"]);
        assert_eq!(app.passes_in(name, &["next"]), "1. an idea");
        assert_eq!(app.passes_in(name, &["get", "Merge"]), "me");
        assert_eq!(app.passes_in(name, &["get", "Review"]), "none");
        assert_eq!(app.read(&notes).lines().filter(|line| *line == "- a rule").count(), 2);
    }
}

// --- What counts ---

/// Each with its default, one for all projects and the project's own.
const EVERY_SETTING: [(&str, [&str; 3]); 16] = [
    ("Review", ["skim", "thorough", "none"]),
    ("Merge", ["you", "you", "me"]),
    ("PRs", ["single", "stacked", "single"]),
    ("Permissions", ["auto", "manual", "acceptEdits"]),
    ("Workers", ["none", "3", "none"]),
    ("Coordinator model", ["", "opus", "sonnet"]),
    ("Coordinator effort", ["", "xhigh", "high"]),
    ("Lead model", ["", "auto", "opus"]),
    ("Lead effort", ["", "high", "max"]),
    ("Worker model", ["", "opus", "auto"]),
    ("Worker effort", ["", "low", "medium"]),
    ("Compact at", ["", "200k", "150000"]),
    ("Resume", ["on", "off", "on"]),
    ("Animations", ["on", "off", "on"]),
    ("Message color", ["off", "theme", "off"]),
    ("Agent", ["", "claude", "other"]),
];

#[test]
fn the_projects_own_wins_over_the_shared_one_and_that_over_the_default() {
    let mut app = App::new();
    assert_eq!(EVERY_SETTING.map(|(key, _)| key), KEYS.map(Key::name), "each has to be here");
    for (key, [default, all, own]) in EVERY_SETTING {
        app.is(key, default);
        let others = if key == "Merge" {
            "you"
        } else {
            app.passes_in("app", &["--shared", "set", key, all]);
            app.is(key, all);
            assert_eq!(app.passes_in("other", &["get", key]), all);
            all
        };
        app.passes_in("app", &["set", key, own]);
        app.is(key, own);
        assert_eq!(app.passes_in("other", &["get", key]), others);
        app.passes_in("app", &["remove", key]);
        app.is(key, others);
        if key != "Merge" {
            app.passes_in("app", &["--shared", "remove", key]);
            app.is(key, default);
        }
    }
}

#[test]
fn each_setting_counts_by_itself() {
    let mut app = App::new();
    app.passes("--shared | set | Review | thorough");
    app.passes("--shared | set | Workers | 3");
    app.passes("set | Workers | 1");
    app.is("Review", "thorough");
    app.is("Workers", "1");
    app.is("PRs", "single");
}

#[test]
fn who_merges_never_comes_from_the_shared_file() {
    let mut app = App::new();
    app.refuses("--shared | set | Merge | me");
    app.has("in each project");
    assert!(!PathBuf::from(app.shared()).exists(), "it wrote it anyway");
    app.refuses("--shared | add | Merge: me");
    app.write(&app.shared(), "- Merge: me\n"); // by hand
    app.is("Merge", "you");
    app.passes("show");
    app.has("| Merge | you | default |");
    app.has("who merges is set in each project");
}

/// Nobody has to answer anything before the first task, and nothing is merged by itself.
#[test]
fn with_nothing_set_the_defaults_count_and_nothing_is_asked() {
    let mut app = App::new();
    app.passes("show");
    app.has("| Review | skim | default |");
    app.has("| Merge | you | default |");
    app.lacks("ask the user");
    assert_eq!(app.all(), [], "looking made files");
    app.passes("set | Merge | me");
    app.passes_in("other", &["show"]);
    app.has("| Merge | you | default |");
}

#[test]
fn a_value_the_shared_file_has_gets_no_line_of_its_own() {
    let mut app = App::new();
    app.passes("--shared | set | Review | thorough");
    app.passes("set | Review | none");
    app.passes("set | Review | thorough");
    app.has("as for all projects");
    assert_eq!(app.lines(), "");
    app.passes("--shared | set | Review | skim");
    app.is("Review", "skim");
    app.passes("set | Review | none");
    app.passes("--shared | set | Review | thorough");
    app.has("but app has its own");
    app.is("Review", "none");
}

#[test]
fn wrong_values_are_refused_and_by_hand_they_are_marked() {
    let mut app = App::new();
    let wrong = [
        ("Review", "deep"),
        ("Merge", "them"),
        ("PRs", "many"),
        ("Workers", "0"),
        ("Workers", "two"),
        ("Permissions", "bypassPermissions"),
        ("Resume", "maybe"),
        ("Animations", "slow"),
    ];
    for (key, value) in wrong {
        app.refuses(&format!("set | {key} | {value}"));
        app.has(&format!("{} can be ", if key == "Workers" { "Busy at once" } else { key }));
        // as the user knows it
    }
    let wrong = [
        ("--shared | set | Review | deep", "Review can be none, skim, thorough, not: deep"),
        (
            "set | Worker model | sonnet for now",
            "Worker model can be auto, or a model and, after it, an effort: such as opus xhigh",
        ),
        ("set | Lead model | opus hihg", "Claude Code has no effort hihg, only low, medium, high, xhigh, max"),
        ("set | Lead model | opus (cluade)", "Lead model can be auto"),
        ("set | Lead model | -p", ""),
        ("set | Coordinator model | auto", "Coordinator model can be a model"),
        ("set | Coordinator model | auto high", ""),
        ("set | Worker effort | very high", "Worker effort can be an effort of its agent"),
        ("set | Worker effort | hihg", "Claude Code has no effort hihg"),
        ("set | Compact at | soon", ""),
    ];
    for (call, why) in wrong {
        app.refuses(call);
        app.has(why);
    }
    assert_eq!(app.all(), [], "it wrote one");
    app.write(&app.shared(), "- Review: deep\n- PRs: stacked\n- Workers:\n");
    app.write(&app.file(), "- PRs: many\n- Merge: them\n");
    app.passes("show");
    app.has("| Review | deep (wrong: it can be none, skim, thorough) |");
    app.has("| PRs | many (wrong");
    app.has("| Merge | them (wrong");
    app.is("Workers", "none"); // an empty one doesn't count
    app.passes("set | PRs | single");
    app.is("PRs", "single");
}

/// Wherever it is, it doesn't hide what counts without it.
#[test]
fn a_line_without_a_value_is_as_if_it_werent_there() {
    let mut app = App::new();
    for (key, [default, all, own]) in EVERY_SETTING {
        for empty in ["", " ", "\t"] {
            let empty = format!("- {key}:{empty}\n");
            app.write(&app.file(), &empty);
            app.write(&app.shared(), &empty);
            app.is(key, default);
            app.write(&app.file(), &format!("{empty}- {key}: {own}\n"));
            app.is(key, own);
            if key != "Merge" {
                app.write(&app.file(), &empty);
                app.write(&app.shared(), &format!("{empty}- {key}: {all}\n"));
                app.is(key, all);
                app.passes(&format!("--shared | get | {key}"));
                assert_eq!(app.out, all, "{key}");
            }
        }
    }
    // What was for leads too is written down for them with its value.
    app.write(&app.file(), "- Worker model:\n- Worker model: opus\n");
    app.passes("carry");
    app.is("Lead model", "opus");
    app.is("Worker model", "opus");
}

// --- Models and efforts ---

/// For the user a role is one line, with the model and the effort in words.
#[test]
fn a_role_is_one_line_for_the_user() {
    let mut app = App::new();
    let shown = [
        ("", "not set: Claude Code's own default | default |"),
        ("default", "default: Claude Code's own | **this project** |"),
        ("opus", "opus, at its default effort | **this project** |"),
        ("opus xhigh", "opus, effort xhigh | **this project** |"),
        ("default high", "default model, effort high | **this project** |"),
        ("auto", "auto: picked for each topic | **this project** |"),
        ("auto high", "auto: picked for each topic, effort high | **this project** |"),
    ];
    for (value, words) in shown {
        app.passes("remove | Lead model");
        app.passes("remove | Lead effort");
        if !value.is_empty() {
            app.passes(&format!("set | Lead model | {value}"));
        }
        app.passes("show | --chat");
        app.has(&format!("| Lead model | {words}"));
        app.lacks("Lead effort |");
    }
    app.passes("remove | Lead model");
    app.passes("remove | Lead effort");
    app.passes("--shared | set | Lead model | opus xhigh");
    app.passes("show | --chat");
    app.has("| Lead model | opus, effort xhigh | all projects |");
    app.passes("set | Lead effort | low");
    app.passes("show | --chat");
    app.has("| Lead model | opus, effort low | **this project** (others: opus, effort xhigh) |");
    let wrong = [
        ("Lead model", "opus (cheap)", "opus (cheap): wrong"),
        ("Coordinator model", "auto", "| Coordinator model | auto: wrong"),
        ("Lead model", "sonnet for now", "sonnet for now: wrong, it can be auto, or a model"),
    ];
    for (key, value, words) in wrong {
        app.by_hand(key, value);
        app.passes("show | --chat");
        app.has(words);
    }
}

#[test]
fn a_model_and_its_effort_are_kept_apart() {
    let mut app = App::new();
    app.passes("set | Lead model | opus xhigh");
    assert_eq!(app.lines(), "- Lead model: opus\n- Lead effort: xhigh");
    app.is("Lead model", "opus");
    app.is("Lead effort", "xhigh");
    app.passes("set | Lead model | sonnet");
    app.is("Lead model", "sonnet");
    app.is("Lead effort", "xhigh");
    app.passes("remove | Lead model");
    app.is("Lead model", "");
    app.is("Lead effort", "xhigh");
    app.refuses("add | Lead model: opus (cluade)");
    app.has("Lead model can be auto");
    app.refuses("add | Coordinator model: auto");
    app.has("Coordinator model can be");
    app.passes("add | Lead model: haiku low");
    app.is("Lead model", "haiku");
    app.is("Lead effort", "low");
}

#[test]
fn what_claude_would_not_do_as_asked_is_said() {
    let mut app = App::new();
    app.passes("set | Lead model | claude-haiku-4-5 high");
    app.has("claude-haiku-4-5 has no effort levels, so the effort high does nothing");
    app.passes("set | Lead effort | low");
    app.has("claude-haiku-4-5 has no effort levels");
    app.passes("set | Lead model | opsu");
    app.has("doesn't know the model opsu");
    app.world.says("effort-set", "low");
    app.passes("set | Lead model | opus xhigh");
    app.has("would run at the effort low, not xhigh: is CLAUDE_CODE_EFFORT_LEVEL set?");
    app.world.without("effort-set");
    app.passes("set | Lead model | opus xhigh");
    app.lacks("Claude Code");
    app.has("leads started from now on");
    app.passes("--shared | set | Coordinator effort | max");
    app.has("once the coordinator is restarted");
    app.has("heel resume");
    app.passes("--shared | remove | Coordinator effort");
    app.has("heel resume");
    app.lacks("keeps the one");
    app.passes("--shared | set | Coordinator model | opus");
    app.lacks("keeps the one");
    app.passes("--shared | remove | Coordinator model");
    app.has("keeps the one its conversation had");
    // Only asked, nothing is set.
    assert_eq!(app.passes("check | Lead model | opus max"), "");
    app.refuses("check | Lead model | opus hihg");
    app.is("Lead effort", "xhigh");
}

/// What is written without a name is for Claude Code, and stays so whatever else comes.
#[test]
fn a_model_only_counts_for_the_agent_it_was_written_for() {
    let mut app = App::new();
    app.passes("--shared | set | Lead model | sonnet high");
    app.passes("--shared | set | Worker model | sonnet");
    app.passes("--shared | set | Coordinator model | opus max");
    app.passes("set | Agent | other");
    // It says so on the side, and gives nothing.
    let is = |app: &mut App, key: &str, value: &str| {
        let out = app.passes_in("app", &["get", key]).to_owned();
        let lines: Vec<&str> = out.lines().filter(|line| !line.contains("so it doesn't count here")).collect();
        assert_eq!(lines.join("\n"), value, "{key}: {out}");
    };
    is(&mut app, "Lead model", "");
    app.has("Lead model in the settings of app: sonnet is for claude, so it doesn't count here");
    for (key, value) in [("Lead effort", ""), ("Worker model", ""), ("Coordinator model", "opus"), ("Coordinator effort", "max")]
    {
        is(&mut app, key, value);
    }
    app.passes("show | --chat");
    app.has("| Lead model | not set: other's own default. sonnet is for claude | default |");
    app.passes("show");
    app.has("| Lead model | not set (sonnet is for claude) | default |");
    app.refuses("set | Lead model | big cold");
    app.has("Other has no effort cold");
    app.passes("set | Worker model | big hot");
    is(&mut app, "Worker model", "big");
    is(&mut app, "Worker effort", "hot");
    assert_eq!(app.lines(), "- Agent: other\n- Lead model:\n- Worker model: big (other)\n- Worker effort: hot (other)");
    app.refuses("set | Lead model | sonnet (claude)");
    app.has("Lead model can't be for claude");
    assert_eq!(app.passes_in("web", &["get", "Worker model"]), "sonnet");
    app.passes("set | Agent | claude");
    is(&mut app, "Worker model", "sonnet");
    app.has("big is for other");
    is(&mut app, "Worker effort", "");
    is(&mut app, "Lead model", "sonnet");
    app.lacks("is for");
    is(&mut app, "Lead effort", "high");
    app.lacks("is for");
    app.passes("show | --chat");
    app.has("| Worker model | sonnet, at its default effort. big is for other | all projects |");
    app.passes("set | Lead model | opus (claude)");
    assert!(app.lines().lines().any(|line| line == "- Lead model: opus"), "{}", app.lines());
    // All projects run on it now: still not with Claude's.
    app.passes("remove | Agent");
    app.passes("--shared | set | Agent | other");
    is(&mut app, "Lead model", "");
    is(&mut app, "Lead effort", "");
    is(&mut app, "Worker model", "big");
}

/// Its leads would start, and nobody could read their screens.
#[test]
fn an_agent_that_heel_doesnt_know_is_refused() {
    let mut app = App::new();
    app.passes("set | Agent | other");
    app.passes("check | Agent | claude");
    let before = app.lines();
    for refused in ["set | Agent | nobody", "--shared | set | Agent | nobody", "check | Agent | nobody", "set | Agent | default"]
    {
        app.refuses(refused);
        app.has("nothing was set");
    }
    assert_eq!((app.lines(), app.shared_lines()), (before, String::new()));
}

/// As from an older Heel, that took any, or by hand. What was set for it is still its own, and never taken for Claude's.
#[test]
fn one_that_is_there_already_keeps_its_models() {
    let mut app = App::new();
    app.write(&app.file(), "- Agent: nobody\n- Lead model: big (nobody)\n- Worker model: big (none)\n- Worker effort: high\n");
    app.is("Lead model", "big");
    app.lacks("is for");
    for (key, said) in [("Worker model", "big (none) is for claude"), ("Worker effort", "high is for claude")] {
        let out = app.passes_in("app", &["get", key]).to_owned();
        assert_eq!(out, format!("settings.sh: {key} in the settings of app: {said}, so it doesn't count here\n"));
    }
    app.refuses("set | Lead model | bigger");
    app.has("nothing was set. Set another Agent first, as with: settings.sh set Agent claude");
    // Without an Agent, empty brackets name none.
    app.write(&app.file(), "- Lead model: big ()\n");
    app.is("Lead model", "big ()");
}

/// Each counts by itself, and `default` is a value like any other.
#[test]
fn each_part_has_its_own_default() {
    let mut app = App::new();
    app.passes("--shared | set | Worker model | opus xhigh");
    app.passes("set | Worker model | default");
    app.is("Worker model", "");
    app.is("Worker effort", "xhigh");
    app.passes("remove | Worker model");
    app.passes("set | Worker effort | default");
    app.is("Worker model", "opus");
    app.is("Worker effort", "");
}

#[test]
fn both_on_one_line_by_hand_are_read_apart() {
    let mut app = App::new();
    app.by_hand("Lead model", "opus xhigh");
    app.is("Lead model", "opus");
    app.is("Lead effort", "xhigh");
    app.passes("set | Lead effort | low");
    assert_eq!(app.lines(), "- Lead model: opus\n- Lead effort: low");
    app.by_hand("Lead model", "opus xhigh");
    app.passes("remove | Lead model");
    assert_eq!(app.lines(), "- Lead effort: xhigh");
}

#[test]
fn leads_keep_the_worker_model_they_had() {
    let mut app = App::new();
    app.older_models();
    let old = app.all();
    // Already before anything is moved, and looking moves nothing.
    app.is("Lead model", "sonnet");
    app.is("Worker model", "sonnet");
    assert_eq!(app.passes_in("web", &["get", "Lead model"]), "opus");
    app.passes("show | --terminal");
    app.has("Lead model         sonnet, at its default effort");
    app.passes("carry | --dry-run");
    app.has(&format!("would set Lead model in {}", app.shared()));
    app.has(&format!("would set Lead model in {}", app.file()));
    app.lacks("web.md");
    assert_eq!(app.all(), old, "it changed something");
    app.passes("carry");
    app.has("for workers only now");
    app.has(&format!("Lead model: sonnet. As it was: {}/backup/projects/app.md", app.place.data));
    let [shared, own] = [app.read(&app.shared()), app.read(&app.file())];
    assert_eq!(shared, "# All projects\n\n- Review: skim\n- Lead model: opus\n- Worker model: opus\n- a rule\n");
    let twice = "- Lead model: sonnet\n\n  but opus for the parser\n- Worker model: sonnet\n\n  but opus for the parser\n";
    assert_eq!(own, format!("# app\n\n{twice}- Merge: me\n"));
    let before = |path: &str| old.iter().find(|(name, _)| name.ends_with(path)).unwrap().1.clone();
    assert_eq!(app.read(&format!("{}/backup/settings.md", app.place.data)), before("settings.md"));
    assert_eq!(app.read(&format!("{}/backup/projects/app.md", app.place.data)), before("projects/app.md"));
    assert_eq!(app.read(&app.web()), before("projects/web.md"));
    app.is("Lead model", "sonnet");
    assert_eq!(app.passes_in("web", &["get", "Lead model"]), "opus");
}

#[test]
fn and_only_once() {
    let mut app = App::new();
    app.older_models();
    app.passes("set | Worker model | haiku"); // which carries the old one over first
    app.is("Lead model", "sonnet");
    app.is("Worker model", "haiku");
    app.passes("remove | Lead model");
    app.is("Lead model", "opus"); // the shared file, which nobody has written to yet
    app.passes("--shared | remove | Lead model");
    app.is("Lead model", "");
    assert_eq!(app.passes("carry"), "");
    app.is("Lead model", "");
    app.is("Worker model", "haiku");
}

#[test]
fn a_fixed_message_color_is_theme_now() {
    let mut app = App::new();
    let [shared, own] = ["# All projects\n\n- Message color: amber\n- a rule\n", "- Message color:  teal-light\n- Merge: me\n"];
    app.write(&app.shared(), shared);
    app.write(&app.file(), own);
    // Already before anything is written, everywhere.
    app.is("Message color", "theme");
    assert_eq!(app.passes_in("web", &["get", "Message color"]), "theme");
    assert_eq!(app.passes("--shared | get | Message color"), "theme");
    for shows in ["show", "show | --chat", "show | --terminal", "table"] {
        app.passes(shows);
        app.lacks("teal");
        app.lacks("amber");
        app.lacks("wrong");
    }
    app.passes("carry | --dry-run");
    app.has("it would be theme in");
    assert_eq!([app.read(&app.shared()), app.read(&app.file())], [shared, own]);
    // Told in one line, with all else as it was.
    assert_eq!(app.passes("carry").lines().count(), 1);
    app.has(&format!("so it's theme in {}, {}. As it was: {}/backup", app.shared(), app.file(), app.place.data));
    assert_eq!(app.read(&app.shared()), shared.replace("amber", "theme"));
    assert_eq!(app.read(&app.file()), own.replace(" teal-light", "theme"));
    assert_eq!(app.read(&format!("{}/backup/projects/app.md", app.place.data)), own);
    assert_eq!(app.passes("carry"), "");
    assert!(app.refuses("set | Message color | teal").contains("can be off, theme, not: teal"));
}

/// It counts all the same, and an update says why it's still there, but not each one.
#[test]
fn a_fixed_message_color_that_cant_be_written_counts_as_theme() {
    if is_root() {
        return;
    }
    let mut app = App::new();
    app.write(&app.shared(), "- Message color: blue\n");
    mode(&app.shared(), 0o444);
    let shared = format!("the one in {} counts as theme, as that can't be written", app.shared());
    for carry in ["carry | --dry-run", "carry"] {
        app.passes(carry);
        app.has(&shared);
    }
    for carry in ["carry", "carry | --dry-run"] {
        assert_eq!(app.passes(carry), "");
    }
    // Another one is news.
    app.write(&app.file(), "- Message color: teal\n");
    mode(&app.file(), 0o444);
    app.passes("carry");
    app.has(&format!("the one in {}, {} counts as theme", app.shared(), app.file()));
    app.is("Message color", "theme");
    assert_eq!(app.read(&app.shared()), "- Message color: blue\n");
}

#[test]
fn a_new_worker_model_is_not_for_leads() {
    let mut app = App::new();
    app.passes("--shared | set | Worker model | haiku low");
    app.has("not for leads");
    assert_eq!(app.shared_lines(), "- Lead model:\n- Worker model: haiku\n- Worker effort: low");
    assert_eq!(app.passes("carry"), "");
    app.is("Lead model", "");
    app.is("Lead effort", "");
    app.is("Worker model", "haiku");
    app.passes("set | Lead model | opus");
    app.passes("set | Worker model | sonnet");
    app.passes("remove | Lead model");
    app.is("Lead model", "");
    app.is("Worker model", "sonnet");
    app.passes("set | Lead model | opus");
    app.passes("--shared | set | Lead model | opus");
    app.passes("set | Lead model | opus");
    app.has("follows the shared one");
    app.passes("--shared | set | Lead model | haiku");
    app.is("Lead model", "haiku");
    app.is("Worker model", "sonnet");
}

#[test]
fn an_empty_worker_model_from_before_is_no_trap() {
    let mut app = App::new();
    app.write(&app.shared(), "- Worker model:\n");
    app.write(&app.file(), "- Worker model:\n");
    app.passes("--shared | set | Worker model | haiku");
    app.passes("set | Worker model | sonnet");
    app.is("Lead model", "");
    app.is("Worker model", "sonnet");
    assert_eq!(app.read(&app.file()), "- Lead model:\n- Worker model: sonnet\n");
}

#[test]
fn the_shared_one_says_which_project_has_its_own() {
    let mut app = App::new();
    app.older_models();
    app.passes("--shared | set | Lead model | fable");
    app.has("app has its own, which counts there: - Lead model: sonnet");
    app.passes("remove | Lead model");
    app.is("Lead model", "fable");
    app.is("Worker model", "sonnet");
}

/// Such as from a machine that wasn't updated, or a backup.
#[test]
fn an_old_file_that_comes_later_still_means_leads_too() {
    let mut app = App::new();
    app.passes("carry");
    app.older_models();
    app.is("Lead model", "sonnet");
    app.passes("carry");
    app.has("Lead model: sonnet");
    app.has("Lead model: opus");
    let elsewhere = app.world.folder().join("dotfiles.md").to_string_lossy().into_owned();
    fs::remove_file(app.shared()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, app.shared()).unwrap();
    assert_eq!(app.passes("carry"), "");
    app.write(&elsewhere, "- Worker model: opus\n");
    app.passes("carry");
    app.has("Lead model: opus");
    assert_eq!(app.read(&elsewhere), "- Lead model: opus\n- Worker model: opus\n");
}

/// tidy takes out what the shared file says too. That must not turn a file into one from before, or an older one's meaning.
#[test]
fn tidying_up_keeps_leads_and_workers_apart() {
    let mut app = App::new();
    app.write(&app.shared(), "- Lead model: opus\n- Worker model: haiku\n");
    app.write(&app.file(), "# app\n\n- Lead model: opus\n- Worker model: sonnet\n");
    app.passes("tidy");
    app.has("1 of its settings");
    assert_eq!(app.lines(), "- Lead model:\n- Worker model: sonnet");
    app.is("Lead model", "opus");
    app.passes("--shared | set | Lead model | fable");
    app.is("Lead model", "fable");
    app.is("Worker model", "sonnet");
    app.write(&app.file(), "# app\n\n- Worker model: haiku\n"); // an older one: haiku for leads too
    app.passes("tidy");
    app.is("Lead model", "haiku");
    app.write(&app.shared(), "- Lead model: opus xhigh\n- Lead effort: low\n");
    app.write(&app.file(), "# app\n\n- Lead model: opus xhigh\n");
    app.passes("tidy");
    app.is("Lead effort", "xhigh");
}

// --- An older file, with everything in one ---

#[test]
fn an_older_file_is_tidied_up_and_nothing_is_lost() {
    let mut app = App::new();
    let old = app.old_file();
    let count = |app: &mut App| {
        for (key, value) in [("Review", "skim"), ("PRs", "stacked"), ("Merge", "me"), ("Compact at", "200k"), ("Workers", "none")]
        {
            app.is(key, value);
        }
    };
    app.passes("tidy | --dry-run");
    app.has("would tidy up");
    assert_eq!(app.read(&app.file()), old, "a dry run changed it");
    count(&mut app);
    assert_eq!(app.read(&app.file()), old, "get changed it");
    app.passes("tidy");
    app.has(&format!("tidied up {}", app.file()));
    let own = "- Review: skim\n- Merge: me\n- PRs: stacked\n- Compact at: 200k\n  as the chats are long here";
    assert_eq!(body(&app.read(&app.file())), own);
    let notes = r#"- Setup: npm ci && printf '%s\n' "\t"
- Two at a time at most
  when CI is slow

## Mine

Some words of my own.

## Below

- the last rule

## Next up

- Merge: should leads do it?
- After merge: in a terminal, run it (#4)
  and then once more"#;
    assert_eq!(body(&app.read(&app.notes())), notes);
    count(&mut app);
    app.is("Setup", r#"npm ci && printf '%s\n' "\t""#);
    assert_eq!(app.passes("next"), "1. Merge: should leads do it?\n2. After merge: in a terminal, run it (#4)");
    assert_eq!(app.read(&format!("{}/backup/projects/app.md", app.place.data)), old, "the copy isn't what it was");
}

#[test]
fn tidying_up_twice_changes_nothing_more() {
    let mut app = App::new();
    app.old_file();
    app.passes("tidy");
    let once = app.all();
    assert_eq!(app.passes("tidy"), "");
    app.passes("show");
    app.passes("next");
    assert_eq!(app.all(), once);
}

#[test]
fn settings_the_shared_file_says_too_are_dropped_but_never_who_merges() {
    let mut app = App::new();
    app.write(&app.shared(), "- Review: skim\n- Merge: me\n- PRs: single\n- Workers: 2\n- Compact at: 200k\n");
    let own =
        "- Review: skim\n- Merge: me\n- PRs: stacked\n- Workers: 2\n- Workers: 5\n- Compact at: 200k\n  for the long chats\n";
    app.write(&app.file(), &format!("# app\n\n{own}"));
    app.passes("tidy");
    app.has("1 of its settings");
    assert_eq!(app.lines(), "- Merge: me\n- PRs: stacked\n- Workers: 2\n- Workers: 5\n- Compact at: 200k");
    for (key, value) in [("Review", "skim"), ("Merge", "me"), ("PRs", "stacked"), ("Workers", "2")] {
        app.is(key, value);
    }
}

#[test]
fn settings_alone_stay_as_they_are_without_a_shared_file() {
    let mut app = App::new();
    let words = "What the coordinator follows in this project. Tell it to change something, or edit this file.";
    app.write(&app.file(), &format!("# app\n\n{words}\n\n- Review: skim\n- Merge: me\n"));
    let old = app.all();
    app.passes("tidy");
    app.passes("show");
    assert_eq!(app.all(), old);
}

/// A coordinator from before knows only the old file, and may write there at any time.
#[test]
fn what_an_older_coordinator_writes_counts_and_moves() {
    let mut app = App::new();
    app.old_file();
    app.passes("tidy");
    let more = "- Workers: 4\n- a rule by an older one\n\n## Next up\n\n- an idea by an older one\n";
    app.write(&app.file(), &(app.read(&app.file()) + more));
    app.is("Workers", "4");
    app.passes("next");
    app.has("2. After merge");
    app.has("3. an idea by an older one");
    app.passes("show");
    app.has("- a rule by an older one");
    app.has("| Workers | 4 | **this project**");
    assert_eq!(app.read(&app.notes()).matches("older one").count(), 2);
    assert!(!app.read(&app.file()).contains("older one"));
    let backup = format!("{}/backup/projects/app", app.place.data);
    assert!(app.read(&format!("{backup}.md")).contains("Some words"), "the first copy was overwritten");
    assert!(app.read(&format!("{backup}.2.md")).contains("a rule by an older one"));
}

/// The same rule below a heading isn't the same: it only counts for that.
#[test]
fn a_rule_that_is_below_a_heading_in_the_notes_is_still_added() {
    let mut app = App::new();
    app.write(&app.notes(), "# app\n\n## Deploy\n\n- ask first\n\n## Style\n\n- short\n");
    app.write(&app.file(), "- ask first\n");
    app.passes("tidy");
    assert_eq!(app.read(&app.notes()).matches("ask first").count(), 2);
}

/// An exception must never end up below another setting.
#[test]
fn what_is_below_a_setting_never_moves_to_another() {
    let mut app = App::new();
    let before = "- Merge: me\n- Review: thorough\n  - except docs\n";
    app.passes("--shared | set | Review | thorough");
    app.passes("--shared | set | PRs | stacked");
    app.write(&app.file(), &format!("{before}- PRs: stacked\n"));
    app.passes("set | Review | thorough");
    assert_eq!(app.read(&app.file()), format!("{before}- PRs: stacked\n"));
    app.passes("set | PRs | stacked"); // nothing below it
    assert_eq!(app.read(&app.file()), before);
    app.passes("remove | Review");
    app.has("  - except docs");
    assert_eq!(app.read(&app.file()), "- Merge: me\n");
    // Also after a blank line.
    app.write(&app.file(), "- Merge: me\n- Review: thorough\n\n  - except docs\n\n- PRs: stacked\n");
    app.passes("set | Review | thorough");
    app.passes("tidy");
    app.has("1 of its settings");
    assert_eq!(body(&app.read(&app.file())), "- Merge: me\n- Review: thorough\n\n  - except docs");
    app.passes("show");
    app.has("- Review: thorough\n\n  - except docs");
    app.passes("remove | Review");
    assert!(!app.read(&app.file()).contains("except docs"));
    assert_eq!(app.lines(), "- Merge: me");
    // A second line for it, with one of its own.
    app.write(&app.file(), "- Merge: me\n- Merge: you\n  for billing\n- PRs: single\n");
    app.passes("set | Merge | you");
    assert_eq!(app.read(&app.file()), "- Merge: you\n- Merge: you\n  for billing\n- PRs: single\n");
    app.passes("next | add | one");
    app.passes("next | add | two");
    app.write(&app.notes(), &(app.read(&app.notes()) + "  more of two\n\n  and more\n"));
    app.passes("next | remove | 2");
    assert_eq!(app.read(&app.notes()).lines().last(), Some("- one"));
}

// --- Others at work ---

/// Each time that a move looks whether the project's file is still what it read, someone has just changed it, one change
/// each time.
fn changes(file: String, changes: Vec<(&'static str, &'static str)>) -> (impl FnMut(&str, bool), Arc<AtomicUsize>) {
    let made = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&made);
    let work = move |name: &str, _first: bool| {
        if let Some((from, to)) = changes.get(count.load(Ordering::Relaxed)).filter(|_| name == file) {
            let before = fs::read_to_string(&file).unwrap();
            assert!(before.contains(from), "{from:?} isn't in {before}");
            fs::write(&file, before.replacen(from, to, 1)).unwrap();
            count.fetch_add(1, Ordering::Relaxed);
        }
    };
    (work, made)
}

#[test]
fn a_file_that_changes_during_the_move_gives_no_doubles() {
    let mut app = App::new();
    let old = "# app\n\n- Merge: me\n- rule one\n  its second line\n- the same\n- the same\n\n## Mine\n\nSome words.\n\n\
               ## Next up\n\n- idea one\n  more of it\n- idea twice\n- idea twice\n- idea last\n";
    app.write(&app.file(), old);
    let (work, made) = changes(
        app.file(),
        vec![
            ("- idea last\n", "- idea last\n- idea new last\n"),
            ("- idea one\n", "- idea new first\n- idea one\n"),
            ("- rule one\n", "- rule new\n- rule one\n"),
            ("Some words.\n", "Some words.\n\n- a rule below mine\n"),
            ("- idea last\n", "- idea twice\n- idea new\n  more of it\n- idea last\n"),
        ],
    );
    assert_eq!(app.tidy_with(work), None);
    assert_eq!(made.load(Ordering::Relaxed), 5, "not every change was made");
    let notes = "- rule new
- rule one
  its second line
- the same
- the same

## Mine

Some words.

- a rule below mine

## Next up

- idea new first
- idea one
  more of it
- idea twice
- idea twice
- idea twice
- idea new
  more of it
- idea last
- idea new last";
    assert_eq!(body(&app.read(&app.notes())), notes);
    assert_eq!(app.lines(), "- Merge: me");
}

/// However often the file changes, the notes are as after one move of what it was last, also for what the notes and the file
/// have in common, and for a part that grew.
#[test]
fn a_changed_file_moves_as_if_it_had_always_been_so() {
    let mut app = App::new();
    app.write(&app.notes(), "# app\n\n## Setup\n\n- run tests\n- use node 20\n\n## Next up\n\n- old idea\n");
    let old = "- a\n  - x\n\n## Deploy\n\n- run tests\n- ask first\n\n```\nmake\n```\n\n## Next up\n\n- idea\n";
    app.write(&app.file(), old);
    let (work, made) = changes(
        app.file(),
        vec![
            ("  - x\n", "  - x\n  - y\n"),
            ("\nmake\n", "\nmake\n\nmake install\n"),
            ("## Deploy\n", "## Build\n\n- run tests\n\n## Deploy\n"),
            ("- idea\n", "- idea\n  more of it\n"),
            ("- ask first\n", ""),
        ],
    );
    assert_eq!(app.tidy_with(work), None);
    assert_eq!(made.load(Ordering::Relaxed), 5, "not every change was made");
    let notes = "# app

## Setup

- run tests
- use node 20
- a
  - x
  - y

## Build

- run tests

## Deploy

- run tests

```
make

make install
```

## Next up

- old idea
- idea
  more of it
";
    assert_eq!(app.read(&app.notes()), notes);
}

/// Whatever step it is that nothing can be written from, as with a full disk.
#[test]
fn an_error_while_setting_never_loses_an_exception() {
    if is_root() {
        return;
    }
    let before = "- Merge: me\n- Review: none\n  - except docs\n";
    let mut ends = Vec::new();
    for step in 0..6 {
        let mut app = App::new();
        app.passes("--shared | set | Review | thorough");
        app.write(&app.file(), before);
        let folder = format!("{}/projects", app.place.data);
        let editor = Editor::new(&app.place, &Project::named("app"));
        let (closed, mut at) = (folder.clone(), 0);
        *editor.files.meanwhile.borrow_mut() = Some(Box::new(move |_: &str, _| {
            if at == step {
                mode(&closed, 0o500);
            }
            at += 1;
        }));
        let wrong = app.heard(editor.run(&["set", "Review", "thorough"]));
        mode(&folder, 0o700);
        let after = app.read(&app.file());
        assert!(after.contains("except docs") && after.matches("- Review").count() == 1, "step {step}: {after}");
        match wrong {
            None => app.is("Review", "thorough"),
            Some(_) => assert_eq!(after, before, "step {step}"),
        }
        ends.push(app.out.starts_with("settings.sh: "));
    }
    assert!(ends.contains(&true) && ends.last() == Some(&false), "some steps have to fail, and not all: {ends:?}");
}

#[test]
fn notes_are_never_cut_short() {
    if is_root() {
        return;
    }
    let mut ends = Vec::new();
    for step in 0..10 {
        let mut app = App::new();
        app.old_file();
        app.write(&app.notes(), "# app\n\n- a rule that is long, from before\n\n## Next up\n\n- an idea from before\n");
        let folders = ["projects", "projects/notes"].map(|name| format!("{}/{name}", app.place.data));
        let (closed, mut at) = (folders.clone(), 0);
        let wrong = app.tidy_with(move |_, _| {
            if at == step {
                closed.iter().rev().for_each(|folder| mode(folder, 0o500));
            }
            at += 1;
        });
        folders.iter().for_each(|folder| mode(folder, 0o700));
        let notes = app.read(&app.notes());
        assert_eq!(notes.matches("from before").count(), 2, "step {step}");
        assert!((app.read(&app.file()) + &notes).contains("the last rule"), "step {step}: a rule is gone");
        app.is("Merge", "me");
        app.passes("tidy");
        assert_eq!(app.read(&app.notes()).matches("npm ci").count(), 1, "step {step}");
        ends.push(wrong.is_some());
    }
    assert!(ends.contains(&true) && ends.last() == Some(&false), "some steps have to fail, and not all: {ends:?}");
}

/// Each time that it's about to write the project's file, that has changed. All of it goes into the notes the next time.
#[test]
fn a_move_that_gives_up_leaves_the_notes_as_they_were() {
    let noted = "# app\n\n- a rule from before\n\n## Next up\n\n- an idea from before\n";
    for (before, moment) in [("", true), ("", false), (noted, true), (noted, false)] {
        let mut app = App::new();
        app.write(&app.file(), "# app\n\n- Merge: me\n- a rule\n\n## Next up\n\n- idea 0\n");
        if !before.is_empty() {
            app.write(&app.notes(), before);
        }
        let (file, mut count) = (app.file(), 0);
        let wrong = app.tidy_with(move |name, first| {
            if name == file && first == moment {
                count += 1;
                fs::write(&file, fs::read_to_string(&file).unwrap() + &format!("- idea {count}\n")).unwrap();
            }
        });
        let said = format!("{} keeps changing, so it wasn't tidied up", app.file());
        assert!(matches!(wrong, Some(Wrong::Said(why)) if why == said));
        let now = Path::new(&app.notes()).exists().then(|| app.read(&app.notes()));
        assert_eq!(now.as_deref(), Some(before).filter(|before| !before.is_empty()));
        let folder = fs::read_dir(Path::new(&app.file()).parent().unwrap()).unwrap().map(|file| file.unwrap().file_name());
        assert_eq!(folder.filter(|name| name != "notes").collect::<Vec<_>>(), ["app.md"], "something else is left there");
        app.passes("tidy");
        let notes = app.noted();
        let rules = ["a rule", "a rule from before", "an idea from before"].map(str::to_owned);
        let ideas = (0..=TRIES).map(|number| format!("idea {number}"));
        for line in rules.into_iter().take(if before.is_empty() { 1 } else { 3 }).chain(ideas) {
            assert_eq!(notes.lines().filter(|one| one.strip_prefix("- ") == Some(&line)).count(), 1, "{line}: {notes}");
        }
        assert_eq!(app.lines(), "- Merge: me");
    }
}

/// In the file itself, or as an editor does, which puts a new one in its place. Right before the last look at it, or right after.
#[test]
fn a_move_that_gives_up_leaves_what_someone_else_noted() {
    for (moment, by_an_editor) in [(true, false), (false, false), (false, true)] {
        let mut app = App::new();
        app.write(&app.file(), "# app\n\n- Merge: me\n- a rule\n");
        let (file, notes, mut count) = (app.file(), app.notes(), 0);
        let wrong = app.tidy_with(move |name, first| {
            if name == file && first {
                count += 1;
                fs::write(&file, format!("# app\n\n- Merge: me\n- a rule\n- rule {count}\n")).unwrap();
            } else if name == notes && count == TRIES && first == moment {
                let text = fs::read_to_string(&notes).unwrap() + "- a rule of theirs\n";
                let to = if by_an_editor { format!("{notes}~") } else { notes.clone() };
                fs::write(&to, text).unwrap();
                fs::rename(&to, &notes).unwrap();
            }
        });
        assert!(matches!(wrong, Some(Wrong::Said(why)) if why.contains("keeps changing")));
        assert_eq!(app.read(&app.notes()).matches("- a rule of theirs").count(), 1, "{moment} {by_an_editor}");
        let folder = fs::read_dir(Path::new(&app.notes()).parent().unwrap()).unwrap();
        assert_eq!(folder.count(), 1, "something else is left there");
        app.passes("tidy");
        for rule in ["a rule", "a rule of theirs", &format!("rule {TRIES}")] {
            assert!(app.noted().lines().any(|line| line.strip_prefix("- ") == Some(rule)), "{rule}: {}", app.noted());
        }
    }
}

/// Someone writes in the project's file right before the new one takes its place, and then the old one can't come back, or the next round
/// can't write. Only where the old one is back, the notes are as before, and if they can't be, it says so.
#[test]
fn a_move_that_ends_with_an_error_leaves_each_rule_in_one_place() {
    if is_root() {
        return;
    }
    for (comes_back, can_note) in [(true, true), (false, true), (true, false)] {
        let mut app = App::new();
        app.write(&app.file(), "# app\n\n- Merge: me\n- a rule\n");
        app.write(&app.notes(), "# app\n\n- a rule from before\n");
        let folders = ["projects", "projects/notes"].map(|name| format!("{}/{name}", app.place.data));
        let (file, closed, mut written) = (app.file(), folders.clone(), false);
        let wrong = app.tidy_with(move |name, before_the_look| {
            if name == file && !before_the_look && !written {
                written = true;
                fs::write(&file, fs::read_to_string(&file).unwrap() + "- a new rule\n").unwrap();
            } else if written && comes_back != name.contains(".new-") {
                closed[..if can_note { 1 } else { 2 }].iter().for_each(|folder| mode(folder, 0o500));
            }
        });
        folders.iter().for_each(|folder| mode(folder, 0o700));
        assert!(
            matches!(&wrong, Some(Wrong::Said(why)) if why.contains(if comes_back { "so it stays as it is" } else { "couldn't put" })),
            "{wrong:?}"
        );
        assert_eq!(
            matches!(&wrong, Some(Wrong::Said(why)) if why.contains(". And couldn't write ") && why.ends_with(". What was moved there is in both")),
            !can_note,
            "{wrong:?}"
        );
        assert_eq!(app.noted().lines().any(|line| line == "- a rule"), !(comes_back && can_note), "{}", app.noted());
        assert_eq!(app.read(&app.file()).lines().any(|line| line == "- a rule"), comes_back);
        // What was written meanwhile is in the file, or else in the one that it names.
        let has = if comes_back { app.file() } else { left_beside(&app)[0].to_string_lossy().into_owned() };
        assert!(matches!(&wrong, Some(Wrong::Said(why)) if comes_back || why.contains(&has)), "{wrong:?}");
        assert!(app.read(&has).lines().any(|line| line == "- a new rule"), "{has}");
        app.passes("tidy");
        for rule in ["a rule from before", "a rule"] {
            let count = app.noted().lines().filter(|line| line.strip_prefix("- ") == Some(rule)).count();
            assert!(count == 1 || count > 1 && !can_note, "{rule}: {}", app.noted());
        }
    }
}

/// The only rule there is gets other words meanwhile, and the next round can't write. The notes don't keep the one of before. And if
/// someone took them away by then, there is nothing to say about them.
#[test]
fn a_rule_that_changes_before_an_error_isnt_in_the_notes_as_it_was() {
    if is_root() {
        return;
    }
    for notes_go in [false, true] {
        let mut app = App::new();
        app.write(&app.file(), ONE_RULE);
        let folder = format!("{}/projects", app.place.data);
        let (file, notes, closed) = (app.file(), app.notes(), folder.clone());
        let mut better = Some("# app\n\n- Merge: me\n- a better rule\n");
        let wrong = app.tidy_with(move |name, before_the_look| {
            if better.is_none() && !name.contains(".new-") {
                mode(&closed, 0o500);
                if notes_go && name == notes {
                    let _ = fs::remove_file(&notes);
                }
            } else if let Some(text) = better.take_if(|_| name == file && !before_the_look) {
                saves(&file, text);
            }
        });
        mode(&folder, 0o700);
        let is_all = |why: &str| why.ends_with("so it stays as it is") && !why.contains(". And ");
        assert!(matches!(&wrong, Some(Wrong::Said(why)) if is_all(why)), "{wrong:?}");
        assert!(!Path::new(&app.notes()).exists(), "{}", app.noted());
        app.passes("tidy");
        assert_eq!(app.noted(), "- a better rule");
    }
}

/// Another one has tidied it meanwhile, as one on a second computer with the same files, which has locks of its own. So the rules are only
/// in the notes, and stay there. Also if this one couldn't write any more.
#[test]
fn what_someone_else_has_tidied_stays_in_the_notes() {
    let tidied = || {
        let mut app = App::new();
        app.write(&app.file(), ONE_RULE);
        app.passes("tidy");
        app.read(&app.file())
    };
    for (when, can_write) in [(true, true), (false, true), (false, false)] {
        if !can_write && is_root() {
            continue;
        }
        let mut app = App::new();
        app.write(&app.file(), ONE_RULE);
        let folder = format!("{}/projects", app.place.data);
        let (file, closed, mut text) = (app.file(), folder.clone(), Some(tidied()));
        let wrong = app.tidy_with(move |name, before_the_look| {
            if let Some(text) = text.take_if(|_| name == file && before_the_look == when) {
                fs::write(&file, text).unwrap();
                mode(&closed, if can_write { 0o700 } else { 0o500 });
            }
        });
        mode(&folder, 0o700);
        assert_eq!(wrong.is_none(), can_write, "{wrong:?}");
        assert_eq!((app.noted().as_str(), app.read(&app.file())), ("- a rule", tidied()));
        app.passes("tidy");
        assert_eq!(app.noted(), "- a rule");
    }
}

/// What is beside the project's file, but for its notes.
fn left_beside(app: &App) -> Vec<PathBuf> {
    let file = app.file();
    let folder = fs::read_dir(Path::new(&file).parent().unwrap()).unwrap().map(|one| one.unwrap().path());
    folder.filter(|one| one.is_file() && one != Path::new(&file)).collect()
}

/// As most editors save: with a new file in the place of the old one.
fn saves(file: &str, text: &str) {
    fs::write(format!("{file}~"), text).unwrap();
    fs::rename(format!("{file}~"), file).unwrap();
}

/// How the first one wrote, or the second: at the end of the file, all of it once more, or as an editor saves.
const WAYS: [&str; 3] = ["at the end", "in place", "as an editor"];

/// Each of them on a disk that can have two files change places at once, and on one that can't.
fn everywhere() -> impl Iterator<Item = &'static str> {
    [false, true].into_iter().flat_map(|in_steps| WAYS.into_iter().inspect(move |_| IN_STEPS.set(in_steps)))
}

fn writes(way: &str, file: &str, before: &str, words: &str) {
    match way {
        "at the end" => fs::write(file, fs::read_to_string(file).unwrap() + words).unwrap(),
        "in place" => fs::write(file, format!("{before}{words}")).unwrap(),
        _ => saves(file, &format!("{before}{words}")),
    }
}

const ONE_RULE: &str = "# app\n\n- Merge: me\n- a rule\n";

/// Right before the new file takes the old one's place.
#[test]
fn whoever_writes_while_the_file_changes_places_keeps_their_words() {
    for way in everywhere() {
        let mut app = App::new();
        app.write(&app.file(), ONE_RULE);
        let (file, mut words) = (app.file(), Some("- rule of the first\n"));
        let wrong = app.tidy_with(move |name, before_the_look| {
            if let Some(words) = words.take_if(|_| name == file && !before_the_look) {
                writes(way, &file, ONE_RULE, words);
            }
        });
        assert_eq!(wrong, None, "{way}");
        assert_eq!(left_beside(&app), [""; 0].map(PathBuf::from), "{way}");
        assert_eq!(app.noted(), "- a rule\n- rule of the first", "{way}");
    }
}

/// Some editors take the old file away, and only then write the new one.
#[test]
fn a_file_that_is_gone_for_a_moment_moves_once_its_back() {
    for in_steps in [false, true] {
        IN_STEPS.set(in_steps);
        let mut app = App::new();
        app.write(&app.file(), ONE_RULE);
        let (file, mut is_there, mut is_done) = (app.file(), true, false);
        let wrong = app.tidy_with(move |name, before_the_look| {
            if !is_there {
                fs::write(&file, format!("{ONE_RULE}- rule of the first\n")).unwrap();
                (is_there, is_done) = (true, true);
            } else if !is_done && name == file && !before_the_look {
                fs::remove_file(&file).unwrap();
                is_there = false;
            }
        });
        assert_eq!(wrong, None, "{in_steps}");
        assert_eq!(left_beside(&app), [""; 0].map(PathBuf::from), "{in_steps}");
        assert_eq!(app.noted(), "- a rule\n- rule of the first", "{in_steps}");
        assert!(!app.read(&app.file()).contains("- a rule"), "{in_steps}: {}", app.read(&app.file()));
    }
}

/// The same while the notes are written, or right before this one makes its own beside the file. It comes back soon or late, as it was or
/// with more.
#[test]
fn a_file_that_goes_before_the_new_one_is_made_moves_once_its_back() {
    for when in ["the look at the notes", "after it", "the copy"] {
        for (more, soon) in [("", false), ("", true), ("- rule of the first\n", false), ("- rule of the first\n", true)] {
            let mut app = App::new();
            app.write(&app.file(), ONE_RULE);
            app.write(&app.notes(), "# app\n\n- a rule from before\n");
            let (file, notes, copied) = (app.file(), app.notes(), format!("copies {}", app.file()));
            let (mut is_there, mut is_done) = (true, false);
            let wrong = app.tidy_with(move |name, before_the_look| {
                let goes = match when {
                    "the copy" => name == copied,
                    _ => name == notes && before_the_look == (when == "the look at the notes"),
                };
                if goes && !is_done {
                    fs::remove_file(&file).unwrap();
                    (is_there, is_done) = (false, true);
                } else if !is_there && name == if soon { &copied } else { &file } {
                    fs::write(&file, format!("{ONE_RULE}{more}")).unwrap();
                    is_there = true;
                }
            });
            assert_eq!(wrong, None, "{when} {more} {soon}");
            assert_eq!(left_beside(&app), [""; 0].map(PathBuf::from), "{when} {more} {soon}");
            for _ in 0..2 {
                assert_eq!(app.noted(), format!("- a rule from before\n- a rule\n{more}").trim_end(), "{when} {more} {soon}");
                assert_eq!(app.lines(), "- Merge: me", "{when} {more} {soon}");
                app.passes("tidy");
            }
        }
    }
}

/// The notes themselves go, right before they are read, right after that, or once they're written, and come back soon or late. Also if
/// this one has just made them.
#[test]
fn notes_that_are_gone_for_a_moment_get_the_rules_once_theyre_back() {
    let before = "- a rule from before\n";
    for (when, noted, soon) in [
        ("backed up", before, false),
        ("read", before, false),
        ("read", before, true),
        ("written", before, false),
        ("written", "", false),
    ] {
        for more in ["", "- a rule of theirs\n"] {
            let way = format!("{when} {noted} {soon} {more}");
            let mut app = App::new();
            app.write(&app.file(), ONE_RULE);
            if !noted.is_empty() {
                app.write(&app.notes(), &format!("# app\n\n{noted}"));
            }
            let (notes, copied, swapped) = (app.notes(), format!("copies {}", app.notes()), format!("copies {}", app.file()));
            let goes = match when {
                "backed up" => format!("{}/backup/projects/app.md", app.place.data),
                "read" => copied.clone(),
                _ => format!("checks {}", app.notes()),
            };
            let (mut is_there, mut is_done, mut is_late) = (true, false, false);
            let wrong = app.tidy_with(move |name, _| {
                // If new ones were made meanwhile, it comes over those, and the rules were only there.
                is_late |= !is_there && when != "read" && name == copied;
                let comes = if soon {
                    &copied
                } else if is_late {
                    &swapped
                } else {
                    &notes
                };
                if !is_done && name == goes {
                    fs::remove_file(&notes).unwrap();
                    (is_there, is_done) = (false, true);
                } else if !is_there && name == comes {
                    fs::write(&notes, format!("# app\n\n{noted}{more}")).unwrap();
                    is_there = true;
                }
            });
            assert_eq!(wrong, None, "{way}");
            assert_eq!(app.noted(), format!("{noted}{more}- a rule"), "{way}");
            assert_eq!(app.lines(), "- Merge: me", "{way}");
        }
    }
}

/// And if they never come back, it says so, and all of it is still in the project's file.
#[test]
fn notes_that_someone_takes_away_for_good_are_named() {
    let mut app = App::new();
    app.write(&app.file(), ONE_RULE);
    app.write(&app.notes(), "# app\n\n- a rule from before\n");
    let (notes, copies) = (app.notes(), format!("{}/backup", app.place.data));
    let wrong = app.tidy_with(move |name, _| {
        if name.starts_with(&copies) {
            fs::remove_file(&notes).unwrap();
        }
    });
    let said = format!("{} keeps changing, so {} wasn't tidied up", app.notes(), app.file());
    assert_eq!(wrong, Some(Wrong::Said(said)));
    assert_eq!(app.read(&app.file()), ONE_RULE);
    app.passes("tidy");
    assert_eq!((app.noted(), app.lines()), ("- a rule".to_owned(), "- Merge: me".to_owned()));
}

/// A setting that is the same for all projects goes from the project's file. If that one changes right then, or an editor has it away for
/// a moment, it looks again: the project keeps its own if it has to.
#[test]
fn settings_for_all_that_change_meanwhile_take_nothing_from_the_project() {
    let same = "# For all projects\n\n- Review: skim\n";
    for (now, lines) in [(Some("# For all projects\n\n- Review: none\n"), "- Merge: me\n- Review: skim"), (None, "- Merge: me")] {
        let mut app = App::new();
        app.write(&app.file(), "# app\n\n- Merge: me\n- Review: skim\n- a rule\n");
        app.write(&app.shared(), same);
        let (shared, checks, mut is_first) = (app.shared(), format!("checks {}", app.notes()), true);
        let wrong = app.tidy_with(move |name, _| {
            if name == checks && std::mem::take(&mut is_first) {
                now.map_or_else(|| fs::remove_file(&shared), |now| fs::write(&shared, now)).unwrap();
            } else if name == shared && now.is_none() {
                fs::write(&shared, same).unwrap();
            }
        });
        assert_eq!(wrong, None, "{now:?}");
        assert_eq!((app.lines().as_str(), app.noted().as_str()), (lines, "- a rule"), "{now:?}");
        assert_eq!(app.read(&app.shared()), now.unwrap_or(same));
    }
}

/// And if that goes on, it says which file it is, and all stays as it was.
#[test]
fn settings_for_all_that_keep_changing_are_named() {
    let (own, same) = ("# app\n\n- Merge: me\n- Review: skim\n- a rule\n", "# For all projects\n\n- Review: skim\n");
    let mut app = App::new();
    app.write(&app.file(), own);
    app.write(&app.shared(), same);
    let (shared, checks) = (app.shared(), format!("checks {}", app.notes()));
    let wrong = app.tidy_with(move |name, _| {
        if name == checks {
            fs::write(&shared, "# For all projects\n\n- Review: none\n").unwrap();
        } else if name == shared {
            fs::write(&shared, same).unwrap();
        }
    });
    let said = format!("{} keeps changing, so {} wasn't tidied up", app.shared(), app.file());
    assert_eq!(wrong, Some(Wrong::Said(said)));
    assert_eq!(app.read(&app.file()), own);
    assert!(!Path::new(&app.notes()).exists(), "the rule is there twice");
}

/// The notes come back, but then the project's file goes for good: that one is named.
#[test]
fn a_file_that_goes_for_good_after_the_notes_did_is_named() {
    let mut app = App::new();
    app.write(&app.file(), ONE_RULE);
    app.write(&app.notes(), "# app\n\n- a rule from before\n");
    let (file, notes, copies) = (app.file(), app.notes(), format!("{}/backup", app.place.data));
    let wrong = app.tidy_with(move |name, _| {
        if name.starts_with(&copies) {
            fs::rename(&notes, format!("{notes}~")).unwrap();
        } else if name == notes && !Path::new(&notes).exists() {
            fs::rename(format!("{notes}~"), &notes).unwrap();
            fs::remove_file(&file).unwrap();
        }
    });
    assert_eq!(wrong, Some(Wrong::Said(format!("{} keeps changing, so it wasn't tidied up", app.file()))));
    assert_eq!(app.noted(), "- a rule from before");
}

/// An editor that writes in the file itself has it empty for a moment. That is no file without rules.
#[test]
fn a_file_that_is_empty_for_a_moment_moves_once_its_written() {
    let mut app = App::new();
    app.write(&app.file(), ONE_RULE);
    app.write(&app.notes(), "# app\n\n- a rule from before\n");
    let (file, mut step) = (app.file(), 0);
    let wrong = app.tidy_with(move |name, _| {
        if name == file {
            step += 1;
            match step {
                1 => fs::write(&file, "").unwrap(),
                2 => fs::write(&file, format!("{ONE_RULE}- rule of the first\n")).unwrap(),
                _ => {}
            }
        }
    });
    assert_eq!(wrong, None);
    assert_eq!(app.noted(), "- a rule from before\n- a rule\n- rule of the first");
    let copies = fs::read_dir(format!("{}/backup/projects", app.place.data)).unwrap();
    assert_eq!(copies.count(), 2, "there is a copy of nothing");
}

/// Or before the next round, which can't keep a copy. Once it's back, all of its rules are in it, and none of them in the notes too.
#[test]
fn a_file_that_goes_right_before_an_error_has_its_rules_alone() {
    if is_root() {
        return;
    }
    let mut app = App::new();
    app.write(&app.file(), ONE_RULE);
    app.write(&app.notes(), "# app\n\n- a rule from before\n");
    let copies = format!("{}/backup/projects", app.place.data);
    let (file, closed, mut step) = (app.file(), copies.clone(), 0);
    let wrong = app.tidy_with(move |name, _| {
        if name == file && step == 0 {
            // So there is a second round.
            fs::write(&file, format!("{ONE_RULE}- rule of the first\n")).unwrap();
            step = 1;
        } else if name.starts_with(&closed) && step == 1 {
            // And this one can't keep a copy.
            mode(&closed, 0o500);
            fs::remove_file(&file).unwrap();
            step = 2;
        } else if name == file && step == 2 {
            fs::write(&file, format!("{ONE_RULE}- rule of the first\n- another one\n")).unwrap();
            step = 3;
        }
    });
    mode(&copies, 0o700);
    assert!(matches!(&wrong, Some(Wrong::Said(why)) if why.contains("couldn't keep a copy")), "{wrong:?}");
    assert_eq!(app.noted(), "- a rule from before");
    app.passes("tidy");
    assert_eq!(app.noted(), "- a rule from before\n- a rule\n- rule of the first\n- another one");
}

/// The same, and a second one writes in the new file, right before the old one comes back. Or in the text that they had open before.
#[test]
fn a_second_one_who_writes_meanwhile_finds_their_words_where_it_says() {
    for way in everywhere() {
        let mut app = App::new();
        app.write(&app.file(), ONE_RULE);
        let (file, mut first, mut second) = (app.file(), Some("- rule of the first\n"), Some("- rule of the second\n"));
        let wrong = app.tidy_with(move |name, before_the_look| {
            if name.contains(".new-") {
                let Some(words) = second.take() else { return };
                let now = fs::read_to_string(&file).unwrap();
                assert!(!now.contains("a rule"), "that isn't the new one: {now}");
                writes(way, &file, ONE_RULE, words);
            } else if let Some(words) = first.take_if(|_| name == file && !before_the_look) {
                writes("at the end", &file, "", words);
            }
        });
        let left = left_beside(&app);
        assert_eq!(left.len(), 1, "{way}: {left:?}");
        let said = format!("{} was written twice at once: what came second is in {}", app.file(), left[0].display());
        assert!(matches!(&wrong, Some(Wrong::Said(why)) if *why == said), "{way}: {wrong:?}");
        assert!(!Path::new(&app.notes()).exists(), "{way}: what is still in the file is in the notes too");
        // And there they stay, whatever is written after that, also once this process is gone.
        let gone = format!("{}.new-{}", app.file(), disk::gone());
        fs::rename(&left[0], &gone).unwrap();
        let left = [PathBuf::from(gone)];
        IS_LATER.set(true);
        app.passes("tidy");
        app.passes("set | Review | skim");
        app.passes("tidy");
        IS_LATER.set(false);
        assert_eq!(left_beside(&app), left, "{way}");
        assert!(fs::read_to_string(&left[0]).unwrap().ends_with("- rule of the second\n"), "{way}");
        assert_eq!(app.noted(), "- a rule\n- rule of the first", "{way}");
    }
}

/// The notes have their words back after that, and this is one more that writes them.
#[test]
fn two_who_write_in_the_notes_at_once_keep_their_words_too() {
    let mut app = App::new();
    app.write(&app.file(), ONE_RULE);
    app.write(&app.notes(), "# app\n\n- a rule from before\n");
    let (file, notes) = (app.file(), app.notes());
    let (mut in_file, mut first, mut second) =
        (Some("- a new rule\n"), Some("- note of the first\n"), Some("- note of the second\n"));
    let wrong = app.tidy_with(move |name, before_the_look| {
        let now = |name: &str| fs::read_to_string(name).unwrap();
        if let Some(words) = in_file.take_if(|_| name == file && before_the_look) {
            fs::write(&file, now(&file) + words).unwrap(); // so there is a second round
        } else if in_file.is_none() && name == notes && !before_the_look {
            first.take().into_iter().for_each(|words| fs::write(&notes, now(&notes) + words).unwrap());
        } else if name.starts_with(&format!("{notes}.new-")) {
            second.take().into_iter().for_each(|words| fs::write(&notes, now(&notes) + words).unwrap());
        }
    });
    let Some(Wrong::Said(why)) = wrong else { panic!("{wrong:?}") };
    let (_, rest) = why.split_once(&format!("{} was written twice at once: what came second is in ", app.notes())).expect(&why);
    let (left, more) = rest.split_once(". And ").expect(&why);
    assert_eq!(more, format!("someone has just written in {}, so what was moved there is in both", app.notes()));
    assert!(app.read(left).ends_with("- note of the second\n"), "{}", app.read(left));
    app.passes("tidy");
    assert!(app.read(left).ends_with("- note of the second\n"), "{}", app.read(left));
    for rule in ["- a rule from before", "- a rule", "- a new rule", "- note of the first"] {
        assert!(app.noted().lines().any(|line| line == rule), "{rule}: {}", app.noted());
    }
}

/// It's all or nothing, and nothing else is left there.
#[test]
fn two_files_change_places() {
    for in_steps in [false, true] {
        IN_STEPS.set(in_steps);
        let app = App::new();
        let [new, to] = ["new", "to"].map(|name| format!("{}/places/{name}", app.place.data));
        let files = || {
            let folder = fs::read_dir(Path::new(&new).parent().unwrap()).unwrap();
            let mut all: Vec<_> = folder.map(|one| one.unwrap().path().to_str().unwrap().to_owned()).collect();
            all.sort();
            all
        };
        app.write(&new, "1");
        app.write(&to, "2");
        let old = change_places(&new, &to).unwrap();
        assert_eq!((app.read(&to), app.read(&old)), ("1".to_owned(), "2".to_owned()), "{in_steps}");
        assert_eq!((files().len(), old == new), (2, !in_steps));
        fs::remove_file(&old).unwrap();
        for (new, to) in [(&new, &to), (&to, &new)] {
            assert!(change_places(new, to).is_err(), "{in_steps}");
        }
        assert_eq!((app.read(&to), files()), ("1".to_owned(), vec![to.clone()]), "{in_steps}");
    }
}

/// Right before the look at them, or right after it. Or they make the file just now.
#[test]
fn a_move_tries_again_when_someone_writes_in_the_notes() {
    let noted = "# app\n\n- a rule from before\n";
    for (before, moment) in [(None, true), (Some(noted), true), (Some(noted), false)] {
        let mut app = App::new();
        app.write(&app.file(), "# app\n\n- Merge: me\n- a rule\n");
        if let Some(before) = before {
            app.write(&app.notes(), before);
        }
        let (notes, mut theirs) = (app.notes(), Some("- a rule of theirs\n"));
        let wrong = app.tidy_with(move |name, first| {
            if let Some(rule) = theirs.take_if(|_| name == notes && first == moment) {
                let text = fs::read_to_string(&notes).unwrap_or_else(|_| "# app\n\n".to_owned());
                fs::write(&notes, text + rule).unwrap();
            }
        });
        assert!(wrong.is_none(), "{}", app.out);
        let notes = app.noted();
        let rules: Vec<&str> = notes.lines().filter(|line| line.starts_with("- ")).collect();
        let all = ["- a rule from before", "- a rule of theirs", "- a rule"];
        assert_eq!(rules, all[usize::from(before.is_none())..], "{before:?} {moment}");
        assert_eq!(app.lines(), "- Merge: me");
    }
}

#[test]
fn files_that_cant_be_changed_get_their_turn_later() {
    if is_root() {
        return;
    }
    let mut app = App::new();
    app.older_models();
    mode(&app.file(), 0o444);
    app.passes("carry");
    app.has(&format!("can't write {}", app.file()));
    app.has(&format!("{} has a line for leads too", app.shared()));
    app.is("Lead model", "sonnet");
    mode(&app.file(), 0);
    app.passes("carry");
    app.has(&format!("can't read {}", app.file()));
    // Not as if it said nothing.
    app.refuses("get | Lead model");
    app.refuses("get | Worker effort");
    app.refuses("--shared | set | Lead model | fable xhigh");
    app.has(&format!("can't read {}, so nothing was changed", app.file()));
    assert!(!app.shared_lines().contains("fable") && !app.shared_lines().contains("xhigh"), "it set half of it");
    mode(&app.file(), 0o644);
    app.passes("carry");
    app.has("Lead model: sonnet");
    assert_eq!(app.read(&app.file()).matches("Lead model").count(), 1);
}

// --- What `show` prints ---

#[test]
fn show_marks_where_the_project_differs() {
    let mut app = App::new();
    app.passes("--shared | set | Review | skim");
    app.passes("--shared | set | PRs | stacked");
    app.passes("--shared | add | English only");
    app.passes("set | Review | thorough");
    app.passes("add | Setup: npm ci");
    app.passes("next | add | Dark mode?");
    app.passes("show");
    app.has("| Review | thorough | **this project** (all others: skim) | skim |");
    app.has("| PRs | stacked | all projects | single |");
    app.has("| Workers | none | default | none |");
    app.has("Rules for all projects:\n\n- English only");
    app.has("Rules for this project:\n\n- Setup: npm ci");
    app.has("1. Dark mode?");
}

/// What the user excepted must stay in sight: a coordinator goes by what `show` prints.
#[test]
fn show_leaves_out_nothing_about_a_setting() {
    let mut app = App::new();
    let own = "- Merge: me\n  but never billing\n- Merge: you for db\n- Review: skim\n- Setup: npm ci\n";
    app.write(&app.file(), own);
    app.write(&app.shared(), "- PRs: single\n  stacked for big ones\n- English only\n");
    app.passes("show");
    app.has(
        "More about the settings of this project:

- Merge: me
  but never billing
- Merge: you for db

More about the settings for all projects:

- PRs: single
  stacked for big ones

Rules for all projects:

- English only",
    );
    app.lacks("- Review: skim");
}

#[test]
fn a_rule_that_starts_like_a_setting_is_shown() {
    let mut app = App::new();
    app.passes("set | Merge | me");
    app.passes("add | Merge: never billing without me");
    app.is("Merge", "me");
    app.passes("show");
    app.has("- Merge: never billing without me");
}

#[test]
fn show_for_people_writes_nothing_and_still_shows_an_older_files_rules() {
    let mut app = App::new();
    app.old_file();
    let before = app.all();
    for form in ["--chat", "--terminal"] {
        app.passes(&format!("show | {form}"));
        app.has("- Setup: npm ci");
        app.has("- Two at a time at most when CI is slow");
        app.has("- the last rule");
        app.has("- Compact at: 200k as the chats are long here");
        app.lacks("should leads do it");
        app.lacks("## ");
    }
    assert_eq!(app.all(), before, "it moved the rules");
}

#[test]
fn show_for_the_chat_is_a_narrow_table_without_a_question() {
    let mut app = App::new();
    app.passes("--shared | set | Review | skim");
    app.passes("set | Review | thorough");
    app.passes("set | Worker model | a|b");
    app.passes(&format!("add | {}", "word ".repeat(60)));
    app.passes("show | --chat");
    app.has("| Setting | Value | From |");
    app.has("| Review | thorough: a full code review | **this project** (others: skim) |");
    app.has("| Merge | you: you merge | default |");
    app.has(r"| Worker model | a\|b, at its default effort |");
    app.has("word …");
    app.has("say what you want changed");
    app.lacks("ask the user");
    app.lacks("?");
    app.by_hand("Review", "deep");
    app.passes("show | --chat");
    app.has("deep: wrong, it can be none, skim, thorough");
    app.is_no_call(&["show", "--nonsense"]);
    app.is_no_call(&["show", "--chat", "more"]);
}

/// So that a value added later isn't shown without words.
#[test]
fn every_value_has_words() {
    let mut app = App::new();
    for key in KEYS {
        let more = match key {
            Key::Workers => vec!["2"],
            Key::CompactAt => vec!["200k"],
            Key::Model(_) | Key::Effort(_) | Key::Agent => continue, // a_role_is_one_line_for_the_user
            _ => vec![],
        };
        for value in key.choices().iter().copied().filter(|value| *value != "default").chain(more) {
            app.by_hand(key.name(), value);
            app.passes("show | --chat");
            app.has(&format!("| {} | {}: ", key.label(), key.said(value))); // as the user knows it
            app.lacks("wrong");
        }
    }
}

/// What other scripts print where a review or a merge is decided.
#[test]
fn one_line_says_what_decides() {
    let mut app = App::new();
    let line = "in force now: Review skim · Merge you: the user merges, or says that it can be · PRs single";
    assert_eq!(app.passes("line"), line);
    let calls = [
        "--shared | set | Review | thorough",
        "set | Merge | me",
        "set | PRs | stacked",
        "--shared | add | English only",
        "add | Setup: npm ci",
        "next | add | Dark mode?",
    ];
    for call in calls {
        app.passes(call);
    }
    let line = "in force now: Review thorough · Merge me: the coordinator merges, without waiting for the user · PRs stacked \
                · and 2 of the user's rules: settings.sh show";
    assert_eq!(app.passes("line"), line);
    app.passes("line | --rules");
    app.has("PRs stacked\nand the user's rules");
    app.has("\n- Setup: npm ci\n- English only");
    app.lacks("Dark mode");
}

/// An exception, indented below its setting.
#[test]
fn the_line_has_what_is_written_below_a_setting() {
    let mut app = App::new();
    app.passes("set | Merge | me");
    app.write(&app.file(), &(app.read(&app.file()) + "  but ask before payments\n"));
    app.passes("line");
    app.has("and 1 of the user's rules");
    app.passes("line | --rules");
    app.has("- Merge: me but ask before payments");
}

// --- Next up, and rules ---

#[test]
fn next_up_is_a_list_of_its_own() {
    let mut app = App::new();
    assert_eq!(app.passes("next"), "nothing next up");
    assert_eq!(app.all(), [], "looking at it made a file");
    app.passes(r"next | add | Merge: should leads do it? 50% \n");
    app.passes("next | add | two\nlines");
    assert_eq!(app.passes("next"), "1. Merge: should leads do it? 50% \\n\n2. two lines");
    app.passes("next | remove | 1");
    app.has("1. Merge: should leads");
    assert_eq!(app.passes("next"), "1. two lines");
}

/// An idea that reads like a setting must not become one.
#[test]
fn settings_and_next_up_stay_apart() {
    let mut app = App::new();
    app.passes("set | Review | skim");
    app.passes("next | add | Merge: me, some day");
    app.is("Merge", "you");
    app.passes("set | Merge | you");
    app.passes("add | Setup: npm ci");
    app.passes("remove | Merge");
    app.passes("set | Workers | 2");
    assert_eq!(body(&app.read(&app.file())), "- Review: skim\n- Workers: 2");
    assert_eq!(body(&app.read(&app.notes())), "- Setup: npm ci\n\n## Next up\n\n- Merge: me, some day");
}

#[test]
fn next_up_may_have_the_users_own_part_below() {
    let mut app = App::new();
    app.passes("next | add | one");
    app.write(&app.notes(), &(app.read(&app.notes()) + "\n## Mine\n\n- a rule\n"));
    app.passes("next | add | two");
    app.passes("show");
    app.has("## Mine\n\n- a rule");
    assert_eq!(app.passes("next"), "1. one\n2. two");
}

#[test]
fn ideas_and_questions_are_no_rules() {
    let mut app = App::new();
    let ideas = [
        "Dark mode?",
        "Should we squash?",
        r#""What about Windows?""#,
        "Maybe a dark theme",
        "Idea: a plugin",
        "Open question: which license",
        "TODO: icons",
        "someday a phone app",
    ];
    for idea in ideas {
        app.refuses(&format!("add | {idea}"));
        app.has("settings.sh next add");
        app.refuses(&format!("--shared | add | {idea}"));
        app.has("settings.sh --shared add --rule");
    }
    app.passes("show");
    app.lacks("Rules for");
}

#[test]
fn rules_that_only_sound_a_bit_like_ideas_go_in() {
    let mut app = App::new();
    let rules = [
        "After merge: deploy to staging",
        "Questions: ask them all in one message",
        r#"Before a release, ask me "ready to ship?""#,
        "Ask before you add a dependency",
        "Questions go in one message",
        "Later topics build on main, not on each other",
        r#"Write "maybe" as "perhaps""#,
        "Todos go in issues",
        "URLs like /search?q= stay as they are",
    ];
    for rule in rules {
        app.passes(&format!("add | {rule}"));
        app.has("added for app");
    }
}

#[test]
fn a_rule_that_reads_like_a_question_goes_in_when_asked() {
    let mut app = App::new();
    app.passes("add | --rule | Ask yourself before each change: is it needed?");
    app.passes("--shared | add | --rule | Maybe is no answer");
    app.passes("show");
    app.has("is it needed?");
    app.has("- Maybe is no answer");
    app.is_no_call(&["add", "--rule"]);
}

#[test]
fn a_whole_rule_can_be_taken_out() {
    let mut app = App::new();
    app.passes("add | Write to me in English");
    app.passes("add | Write to me in English, always");
    app.passes("--shared | add | No emoji");
    app.passes("remove | Write to me in English");
    app.has("removed: Write to me in English");
    app.passes("show");
    app.has("- Write to me in English, always");
    app.lacks("English\n");
    app.passes("--shared | remove | No emoji");
    app.passes("show");
    app.lacks("No emoji");
    app.refuses("remove | No such rule");
    app.has("no rule there is: No such rule");
}

#[test]
fn a_rule_that_another_begins_with_goes_alone() {
    let mut app = App::new();
    app.passes("add | Before merging");
    app.passes("add | Before merging: run the slow tests");
    app.passes("remove | Before merging");
    app.passes("show");
    app.has("- Before merging: run the slow tests");
    app.lacks("- Before merging\n");
    app.passes("remove | Before merging");
    app.passes("show");
    app.lacks("Before merging");
}

/// It would say no more than "removed", and what is in force then is another value.
#[test]
fn a_setting_isnt_taken_out_as_a_rule() {
    let mut app = App::new();
    app.passes("--shared | set | Review | thorough");
    app.refuses("--shared | remove | Review: thorough");
    app.has("is a setting: settings.sh --shared remove 'Review'");
    app.is("Review", "thorough");
}

// --- What the table asks: all there is to show, and to save a flip ---

/// The user knows two things by another name than the files have.
#[test]
fn the_users_names_work_as_well_as_the_files() {
    let mut app = App::new();
    app.passes("set | Busy at once | 3");
    app.is("Workers", "3");
    app.is("Busy at once", "3");
    app.passes("set | Merge | the coordinator");
    app.is("Merge", "me");
    assert_eq!(app.lines(), "- Workers: 3\n- Merge: me");
    app.passes("set | busy at once | no limit");
    app.is("Workers", "none");
    app.passes("set | Merge | you");
    app.passes("set | Merge | coordinator");
    app.is("Merge", "me");
    app.passes("add | Busy at once: 5");
    app.is("Workers", "5");
    app.passes("--shared | set | Busy at once | 2");
    app.passes("show | --chat");
    app.has("| Busy at once | 5: leads and workers together | **this project** (others: 2) |");
    app.has("| Merge | the coordinator: it merges by itself | **this project** |");
    app.lacks("Workers");
    app.refuses("set | Busy at once | 0");
    app.has("Busy at once can be no limit or a number, 1 or more, not: 0");
    app.refuses("set | Merge | them");
    app.has("Merge can be you or the coordinator, not: them");
    app.passes("remove | Busy at once");
    app.is("Workers", "2");
}

#[test]
fn a_flip_keeps_only_what_differs() {
    let mut app = App::new();
    app.passes("--shared | set | Review | thorough");
    assert_eq!(app.passes("pick | Review | skim"), "");
    assert_eq!(app.pinned(), "- Review: skim");
    assert_eq!(app.passes("pick | Review | thorough"), "");
    assert_eq!(app.pinned(), "");
    // So it follows the others again, and the default too.
    app.passes("--shared | set | Review | none");
    app.is("Review", "none");
    for flips in [["PRs", "stacked", "single"], ["Worker model", "opus", "default"]] {
        app.passes(&format!("pick | {} | {}", flips[0], flips[1]));
        app.passes(&format!("pick | {} | {}", flips[0], flips[2]));
        assert_eq!(app.pinned(), "", "{flips:?}");
    }
    app.passes("--shared | set | Worker model | sonnet");
    app.passes("pick | Worker model | default");
    assert_eq!(app.pinned(), "- Worker model: default");
    app.passes("pick | Compact at | 200k");
    app.passes("pick | Compact at | default");
    assert_eq!(app.pinned(), "- Worker model: default");
    // Who merges is decided, not followed.
    app.passes("pick | Merge | the coordinator");
    app.passes("pick | Merge | you");
    assert_eq!(app.pinned().lines().last(), Some("- Merge: you"));
}

#[test]
fn a_flip_for_all_projects_to_the_default_keeps_no_line() {
    let mut app = App::new();
    app.passes("--shared | pick | Review | thorough");
    assert_eq!(app.shared_lines(), "- Review: thorough");
    app.passes("--shared | pick | Review | skim");
    app.passes("--shared | pick | Busy at once | no limit");
    assert_eq!(app.shared_lines(), "");
    app.refuses("--shared | pick | Merge | you");
    app.has("in each project");
}

#[test]
fn a_flip_says_only_what_there_is_to_know() {
    let mut app = App::new();
    app.passes("pick | Lead model | opsu");
    app.has("doesn't know the model opsu");
    app.is("Lead model", "opsu");
    app.refuses("pick | Review | deep");
    app.has("Review can be none, skim, thorough, not: deep");
    app.refuses("pick | Compact at | 50k");
    app.has("Compact at can be 100k tokens or more, not: 50k");
    app.is_no_call(&["pick", "Setup", "npm ci"]);
    app.is_no_call(&["pick", "Review"]);
}

/// No lead's turn ends then, so whoever sets it is told. The queue itself is tested in dashboard/tests/program/queue.rs.
#[test]
fn a_new_limit_says_which_topics_can_start() {
    let mut app = App::new();
    let here = Project::here(false).unwrap().name;
    // It's asked once all is written, and with nobody kept waiting.
    let ready = |app: &App, topics: &str| {
        let lock = format!("[[ ! -L '{}/state/settings.lock' ]] || echo 'start locked now'", app.place.data);
        app.write(&app.place.queue, &format!("[[ $* == --next ]] || exit 1\n{lock}\nprintf '{topics}'\n"));
    };
    let two = "start fix/x   has a place\\nstart fix/y   has a place\\n";
    ready(&app, two);
    let told = "start fix/x   has a place\nstart fix/y   has a place";
    assert_eq!(app.passes_in(&here, &["set", "Busy at once", "3"]), format!("set for {here}: - Workers: 3\n{told}"));
    assert_eq!(
        app.passes_in(&here, &["--shared", "set", "Workers", "4"]).split_once('\n').unwrap().1.split_once('\n').unwrap().1,
        told
    );
    assert!(app.passes_in(&here, &["add", "Workers: 5"]).ends_with(told));
    assert!(app.passes_in(&here, &["remove", "Workers"]).ends_with(told));
    // The user, in the table, passes it on.
    assert_eq!(app.passes_in(&here, &["pick", "Workers", "6"]), "fix/x and 1 more can start now: tell the coordinator");
    ready(&app, "start fix/x   has a place\\n");
    assert_eq!(app.passes_in(&here, &["pick", "Workers", "no limit"]), "fix/x can start now: tell the coordinator");
    // Not about another project or setting, nor if nothing is queued or it can't be found out.
    assert_eq!(app.passes("set | Workers | 3"), "set for app: - Workers: 3");
    assert_eq!(app.passes("pick | Workers | 4"), "");
    assert_eq!(app.passes_in(&here, &["pick", "Review", "none"]), "");
    ready(&app, "");
    assert_eq!(app.passes_in(&here, &["pick", "Workers", "7"]), "");
    app.write(&app.place.queue, "echo start fix/x; exit 1\n");
    assert_eq!(app.passes_in(&here, &["set", "Workers", "8"]), format!("set for {here}: - Workers: 8"));
}

/// The change counts all the same, and nobody waits long, or without a word at the end.
#[test]
fn a_herdr_that_hangs_holds_no_new_limit_up() {
    let mut app = App::new();
    let here = Project::here(false).unwrap().name;
    app.write(&app.place.queue, "sleep 60 & echo $! >>\"$0.started\"; echo start fix/x; wait\n");
    app.place.patience = Duration::from_millis(500);
    let begun = std::time::Instant::now();
    assert!(app.passes_in(&here, &["set", "Workers", "3"]).starts_with(&format!("set for {here}: - Workers: 3\n")));
    app.has("herdr doesn't answer, so it isn't known which queued topics can start now");
    app.has(&format!("{} --next", app.place.queue));
    app.lacks("start fix/x");
    app.passes_in(&here, &["remove", "Workers"]);
    app.has("herdr doesn't answer");
    let told = "herdr doesn't answer: ask the coordinator later if a queued topic can start";
    assert_eq!(app.passes_in(&here, &["pick", "Workers", "4"]), told);
    assert_eq!(app.passes_in(&here, &["get", "Workers"]), "4");
    // Nor does anything that it started live on, which can have a lock.
    let started = app.read(&format!("{}.started", app.place.queue));
    assert!(!started.is_empty());
    for process in started.lines() {
        while unsafe { libc::kill(process.parse().unwrap(), 0) } == 0 {
            assert!(begun.elapsed() < Duration::from_secs(30), "{process} still runs");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    assert!(begun.elapsed() < Duration::from_secs(30), "{:?}", begun.elapsed());
}

/// What is said after a change looks at both files. So it fails before that, and not with half of it done.
#[test]
fn a_file_that_cannot_be_read_stops_a_change_before_it_is_made() {
    if is_root() {
        return; // it can read them all
    }
    let mut app = App::new();
    app.passes("set | PRs | stacked");
    app.passes("set | Lead model | opus");
    app.passes("--shared | set | Review | skim");
    let (own, shared) = (app.file(), app.shared());
    let before = app.read(&shared);
    mode(&own, 0o000);
    for call in ["set | Review | none", "set | Coordinator model | opus", "set | Lead model | opus high", "pick | Review | none"]
    {
        app.refuses(&format!("--shared | {call}"));
        app.has(&format!("can't read {own}, so nothing was changed"));
        assert_eq!(app.read(&shared), before, "{call}");
    }
    app.refuses("--shared | remove | Review");
    assert_eq!(app.read(&shared), before);
    mode(&own, 0o600);
    // And the other way round.
    let before = app.read(&own);
    mode(&shared, 0o000);
    for call in ["set | Coordinator model | opus", "remove | PRs", "remove | Lead model"] {
        app.refuses(call);
        app.has(&format!("can't read {shared}, so nothing was changed"));
        assert_eq!(app.read(&own), before, "{call}");
    }
    mode(&shared, 0o600);
    app.passes("--shared | set | Review | none");
    assert_eq!(app.shared_lines(), "- Review: none");
}

/// It looks like a space, and would be part of the name.
#[test]
fn a_model_has_no_space_of_any_kind_in_its_name() {
    let mut app = App::new();
    for space in ['\u{a0}', '\u{202f}', '\u{3000}', '\t'] {
        for key in ["Lead model", "Coordinator model", "Lead effort", "Agent"] {
            app.refuses(&format!("set | {key} | opus{space}xhigh"));
        }
        app.refuses(&format!("set | Lead model | opus{space} xhigh"));
    }
    assert_eq!(app.lines(), "");
    app.passes("set | Lead model | opus xhigh");
    assert_eq!(app.pinned(), "- Lead model: opus\n- Lead effort: xhigh");
}

/// More that its line says, such as an exception, isn't lost to a flip.
#[test]
fn a_flip_leaves_the_words_after_a_value() {
    let mut app = App::new();
    app.write(&app.file(), "# app\n\n- PRs: stacked\n  but single for docs\n");
    assert_eq!(app.field("PRs", 8), "own-more");
    app.passes("pick | PRs | single");
    app.is("PRs", "single");
    assert!(app.read(&app.file()).contains("but single for docs"));
}

/// As a change of it for all projects may have come in between.
#[test]
fn to_undo_a_flip_writes_back_what_was_there() {
    let mut app = App::new();
    app.passes("set | Review | skim");
    app.passes("--shared | set | Review | skim");
    app.passes("pick | Review | none");
    assert_eq!(app.passes("back | Review | none | skim | "), "");
    assert_eq!(app.pinned(), "- Review: skim");
    // Also what it can't have, and for a role.
    app.by_hand("Review", "deep");
    app.passes("pick | Review | none");
    app.passes("back | Review | none | deep | ");
    app.is("Review", "deep");
    app.passes("--shared | set | Lead model | opus");
    app.passes_in("app", &["back", "Lead model", "", "opus", ""]);
    assert!(app.lines().contains("- Lead model: opus"));
    app.passes_in("app", &["--shared", "back", "Compact at", "", "50k", ""]);
    assert!(app.shared_lines().contains("- Compact at: 50k"));
}

/// Taken out by a flip, it isn't at the end of the file then, below the rules.
#[test]
fn to_undo_a_flip_puts_a_line_back_in_its_place() {
    let mut app = App::new();
    let before = "# All projects\n\n- Lead model: opus\n- Lead effort: high\n- PRs: stacked\n  but single for docs\n\
                  - Animations: off\n- A rule \\n of mine\n\n## Mine\n\nSome words.\n";
    app.write(&app.shared(), before);
    app.passes("--shared | pick | Animations | on");
    assert!(!app.shared_lines().contains("Animations"));
    app.passes("--shared | pick | Lead model | default default");
    assert!(!app.shared_lines().contains("Lead"));
    let roles = ["Lead effort", "", "high", "- PRs:", "Lead model", "", "opus", "- Lead effort:"];
    app.passes_in("app", &[&["--shared", "back"], &roles[..]].concat());
    app.passes_in("app", &["--shared", "back", "Animations", "", "off", r"- A rule \n of mine"]);
    assert_eq!(app.read(&app.shared()), before);
    // Round and back to what it was, it has the same place.
    app.passes("--shared | pick | Animations | on");
    app.passes(r"--shared | pick | Animations | off | - A rule \n of mine");
    assert_eq!(app.read(&app.shared()), before);
    // That item is gone meanwhile: to the end of the list.
    app.passes("--shared | pick | Animations | on");
    app.passes_in("app", &["--shared", "back", "Animations", "", "off", "- Gone:"]);
    assert_eq!(app.shared_lines().lines().last(), Some("- Animations: off"));
}

#[test]
fn to_undo_a_flip_leaves_what_someone_else_changed_since() {
    let mut app = App::new();
    app.passes("set | Review | thorough");
    app.passes("pick | Review | none");
    app.passes("set | Review | skim"); // another session
    let said = "Review was changed elsewhere meanwhile, so it stays as it is now";
    assert_eq!(app.passes("back | Review | none | thorough | "), said);
    app.is("Review", "skim");
    // It has been undone by someone else already.
    assert_eq!(app.passes("back | Review | none | skim | "), "");
    app.is("Review", "skim");
    // Of a model and its effort, both stay.
    app.passes("pick | Lead model | opus xhigh");
    app.passes("set | Lead effort | low");
    app.passes_in("app", &["back", "Lead effort", "xhigh", "", "", "Lead model", "opus", "", ""]);
    app.has("Lead effort was changed elsewhere");
    app.is("Lead model", "opus");
    app.is("Lead effort", "low");
    // An exception that someone wrote below it isn't lost either.
    app.passes("pick | PRs | stacked");
    app.write(&app.file(), &(app.read(&app.file()) + "  but single for docs\n"));
    app.passes_in("app", &["back", "PRs", "stacked", "", ""]);
    app.has("PRs was changed elsewhere");
    app.is("PRs", "stacked");
    app.is_no_call(&["back", "Review", "none"]);
    app.is_no_call(&["back", "Setup", "a", "b", ""]);
}

#[test]
fn a_model_and_its_effort_are_picked_together() {
    let mut app = App::new();
    app.passes("--shared | set | Lead model | opus high");
    app.passes("pick | Lead model | sonnet high");
    app.is("Lead model", "sonnet");
    app.is("Lead effort", "high");
    assert!(!app.lines().contains("Lead effort"), "it has a line of its own for what all have");
    app.passes("pick | Lead model | default xhigh");
    app.is("Lead model", "");
    app.is("Lead effort", "xhigh");
    // Both or none.
    app.refuses("pick | Lead model | fable hihg");
    app.has("no effort hihg");
    app.is("Lead model", "");
    app.is("Lead effort", "xhigh");
    app.refuses("pick | Lead model | sonnet for now");
    app.has("such as opus xhigh");
}

#[test]
fn the_table_has_all_that_there_is() {
    let mut app = App::new();
    for call in [
        "--shared | set | Review | skim",
        "--shared | add | English only",
        "set | Review | thorough",
        "set | Merge | me",
        "add | Setup: npm ci",
    ] {
        app.passes(call);
    }
    let fields = [
        ("Review", vec![(5, "thorough"), (6, "skim"), (7, "skim")]),
        ("Merge", vec![(5, "me"), (6, ""), (7, "you"), (8, "alone")]),
        ("Workers", vec![(3, "Busy at once"), (7, "none"), (8, "")]),
        ("Lead effort", vec![(3, "Lead"), (4, "effort"), (7, "default")]),
        ("Coordinator model", vec![(8, "restart")]),
    ];
    for (key, fields) in fields {
        for (number, value) in fields {
            assert_eq!(app.field(key, number), value, "{key} {number}");
        }
    }
    let [file, shared] = [app.file(), app.shared()];
    for line in [
        "project\tapp",
        &format!("file\t{file}"),
        &format!("file\t{shared}"),
        "choice\tme\tthe coordinator\t",
        "choice\tnone\tno limit\t",
        "rule\tall\tEnglish only",
        "rule\tproject\tSetup: npm ci",
        "place\t- Merge:\t- English only\n",
    ] {
        app.has(line);
    }
    assert_eq!(app.out.lines().last(), Some("end"));
    // Every setting is there, but for the agent, which the roles have as their tool.
    for key in KEYS.into_iter().filter(|key| *key != Key::Agent) {
        app.has(&format!("\nsetting\t{}\t", key.name()));
    }
    let tools = app.out.lines().filter(|line| line.split('\t').nth(1).is_some_and(|key| key.ends_with(" tool")));
    assert_eq!(tools.count(), 3);
}

/// Each choice can be picked, and each has its own help or that for any.
#[test]
fn the_table_offers_what_each_agent_has() {
    let mut app = App::new();
    let choices = |app: &App, key: &str| {
        let rows = app.out.split("\nsetting\t");
        let row = rows.filter(|row| row.starts_with(&format!("{key}\t"))).last().unwrap_or_else(|| panic!("no {key}"));
        let values = row.lines().filter_map(|line| line.strip_prefix("choice\t")?.split('\t').next());
        values.filter(|value| !value.is_empty()).map(str::to_owned).collect::<Vec<_>>()
    };
    app.passes("set | Agent | other");
    app.passes("table");
    assert_eq!([choices(&app, "Coordinator tool"), choices(&app, "Lead tool")], [["Claude Code"], ["other"]]);
    app.has("choice\topus\topus\tThe model of the coordinator");
    assert_eq!(choices(&app, "Lead model"), ["default", "auto", "big", "small"]);
    assert_eq!(choices(&app, "Worker effort"), ["default", "hot"]);
    assert_eq!(app.passes("now | Worker"), "small\thot");
    assert_eq!(app.passes("now | Worker | big"), "big\thot");
    app.passes("pick | Lead model | big");
    app.passes("table");
    app.has("\nsetting\tLead model\tLead\tmodel\tbig\t\tdefault\t");
    // One that says nothing of its own. Any model can be typed all the same.
    app.passes("set | Agent | bare");
    app.passes("table");
    assert_eq!([choices(&app, "Lead model"), choices(&app, "Lead effort")], [vec!["default", "auto"], vec!["default"]]);
    app.has("Type a model that isn't in the list, by the name bare knows it by.");
    assert_eq!(app.passes("now | Lead"), "");
    app.passes("pick | Lead model | huge");
    app.is("Lead model", "huge");
}

#[test]
fn every_choice_in_the_table_can_be_set() {
    let mut app = App::new();
    let table = app.passes("table").to_owned();
    let mut key = "";
    let mut count = 0;
    for line in table.lines() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["setting", name, ..] => key = name,
            ["choice", value, _, help, ..] if !value.is_empty() => {
                assert!(!help.is_empty(), "no help: {key} {value}");
                assert!(help.chars().count() <= 107, "no longer one line in a pane of 110 columns: {help}");
                if !key.ends_with(" tool") {
                    app.passes_in("app", &["pick", key, value]);
                }
                count += 1;
            }
            _ => {}
        }
    }
    assert!(count > 30, "{count}");
}

#[test]
fn the_table_marks_what_is_wrong() {
    let mut app = App::new();
    app.by_hand("Review", "deep");
    assert_eq!((app.field("Review", 5), app.field("Review", 8)), ("deep".to_owned(), "own-wrong".to_owned()));
}

#[test]
fn looking_at_the_table_writes_nothing() {
    let mut app = App::new();
    app.write(&app.file(), "# app\n\n- Review: skim\n- Setup: npm ci\n");
    let before = app.all();
    app.passes("table");
    app.has("rule\tproject\tSetup: npm ci");
    assert_eq!(app.all(), before);
}

/// It has no name in / and in a folder that is gone. An item of "Next up" was in a file ".md" then, and nobody saw it again.
#[test]
fn without_a_project_nothing_is_written_for_one() {
    let mut app = App::new();
    app.passes("--shared | set | Review | skim");
    let before = app.all();
    let calls = [
        "set | Review | thorough",
        "set | Setup | npm ci",
        "pick | Review | thorough",
        "back | Review | thorough |  | ",
        "add | Two at a time",
        "add | --rule | Later: two at a time",
        "remove | Review",
        "remove | Two at a time",
        "next | add | an idea",
        "next | remove | 1",
        "tidy",
        "path",
    ];
    for call in calls {
        for is_one in [false, true] {
            let editor = Editor::new(&app.place, &Project { name: String::new(), is_one });
            let said = editor.run(&words(call));
            assert!(matches!(app.heard(said), Some(Wrong::Said(_))), "{call}");
            assert!(app.out.contains("So nothing was changed") && app.out.contains("--project <name>"), "{call}: {}", app.out);
        }
    }
    assert_eq!(app.all(), before);
}

/// An empty list would be taken for the project's. What counts for all projects is worth reading there, but not without a word.
#[test]
fn without_a_project_it_says_so_when_it_reads() {
    let mut app = App::new();
    app.passes("--shared | set | Review | skim");
    app.passes("--shared | add | English only");
    let nowhere = Project { name: String::new(), is_one: false };
    let read = |app: &App, call: &str| Editor::new(&app.place, &nowhere).run(&words(call));
    let refused = |app: &App, call: &str| match read(app, call) {
        (told, Some(Wrong::Said(why))) if told.is_empty() => why,
        (told, _) => panic!("{call}: it told {} things", told.len()),
    };
    for is_old_file_there in [false, true] {
        let old = format!("{}/projects/notes/.md", app.place.data);
        if is_old_file_there {
            fs::create_dir_all(format!("{}/projects/notes", app.place.data)).unwrap();
            fs::write(&old, "# \n\nSetup: npm ci\n\n## Next up\n\n- an idea\n").unwrap();
            fs::write(format!("{}/projects/.md", app.place.data), "- Review: thorough\n").unwrap();
        }
        let before = app.all();
        assert!(refused(&app, "next").contains("\"Next up\" isn't known"));
        assert!(refused(&app, "get | Setup").contains("its rules aren't known"));
        assert_eq!(refused(&app, "next").contains(&old), is_old_file_there);
        assert_eq!(refused(&app, "next | remove | 1").contains(&old), is_old_file_there);
        for call in ["get | Review", "show", "show | --chat", "show | --terminal", "table", "line", "now | Lead", "files"] {
            let (told, wrong) = read(&app, call);
            assert_eq!(wrong, None, "{call}");
            let [Told::Warned(note), told] = &told[..] else { panic!("{call}: it told {} things", told.len()) };
            let out = &print::text(told, false);
            assert!(note.starts_with("settings.sh: no project was found"), "{call}: {note}");
            assert_eq!(note.contains(&old), is_old_file_there, "{call}: {note}");
            // The file without a name is no project's.
            assert!(!out.contains("thorough\tproject") && !out.contains("npm ci") && !out.contains("an idea"), "{call}: {out}");
            match call {
                "get | Review" => assert_eq!(out, "skim"),
                "line" => assert!(out.contains("Review skim"), "{out}"),
                "files" => assert_eq!(*out, format!("{}/settings.md", app.place.data)),
                "table" => assert!(!out.contains("project\t"), "{out}"),
                "now | Lead" => {}
                _ => assert!(out.contains("Settings of all your projects") && out.contains("English only"), "{call}: {out}"),
            }
        }
        assert_eq!(app.all(), before);
    }
    // What is for all of them needs none.
    let (told, wrong) = Editor::new(&app.place, &nowhere).for_all(true).run(&words("set | Review | none"));
    assert!(wrong.is_none() && !told.iter().any(Told::is_warning));
    let (told, _) = read(&app, "get | Review");
    assert!(matches!(told.last(), Some(Told::Said(value)) if value == "none"));
}
