//! `heel help` through bin/heel, as someone types it: each way to ask for it shows it and starts nothing, and a mistake gets one line.
//! What it says is checked in src/help/tests/.

use crate::home::{Home, Said};
use crate::terminal::Terminal;
use std::process::Command;

const COMMANDS: [&str; 15] = [
    "init",
    "name",
    "open",
    "resume",
    "report",
    "usage",
    "settings",
    "layout",
    "key",
    "sidebar",
    "bar",
    "update",
    "uninstall",
    "--version",
    "help",
];

/// `heel` as it's installed, and nothing has opened when the test is over.
struct Heel {
    home: Home,
}

impl Heel {
    fn new() -> Self {
        let home = Home::new();
        home.is_installed();
        Heel { home }
    }

    fn typed(&self, words: &str) -> Command {
        self.home.script("bin/heel", &words.split_whitespace().collect::<Vec<_>>())
    }

    /// It goes well. What it prints.
    #[track_caller]
    fn says(&self, words: &str) -> String {
        let said = self.home.ends(&mut self.typed(words));
        assert_eq!((said.status, said.words.as_str()), (Some(0), ""), "heel {words}");
        said.out
    }

    #[track_caller]
    fn fails(&self, status: i32, command: &mut Command) -> Said {
        let said = self.home.ends(command);
        assert_eq!((said.status, said.out.as_str()), (Some(status), ""), "{command:?}: {said:?}");
        said
    }

    /// One line, which says that and ends with where there is more.
    #[track_caller]
    fn mistake(&self, status: i32, words: &str, what: &str, see: &str) {
        let said = self.fails(status, &mut self.typed(words)).words;
        let is_it = said.starts_with("heel: ") && said.contains(what) && said.ends_with(&format!("See: {see}"));
        assert!(is_it && said.lines().count() == 1, "heel {words}: {said}");
    }
}

impl Drop for Heel {
    fn drop(&mut self) {
        let calls = self.home.text_of("fake/calls");
        assert!(std::thread::panicking() || !calls.contains(" create ") && !calls.contains("agent start"), "{calls}");
    }
}

#[test]
fn it_works_for_each_command() {
    let heel = Heel::new();
    for command in COMMANDS {
        let help = heel.says(&format!("help {command}"));
        assert!(help.contains(&format!("heel {}", command.replace("name", "<name>"))), "{help}");
        if command != "help" {
            assert!(!help.contains("  heel init "), "{command} shows the whole list");
            for flag in ["--help", "-h"] {
                assert_eq!(heel.says(&format!("{} {flag}", command.replace("name", "web"))), help);
            }
        }
    }
    assert_eq!(heel.says("help <name>"), heel.says("help name"));
}

#[test]
fn asking_for_it_starts_nothing() {
    let heel = Heel::new();
    for words in ["help", "--help", "-h", "--no-repo help"] {
        assert!(heel.says(words).contains("  heel init "), "{words}");
    }
    let repo = heel.home.path("code/app").display().to_string();
    for words in ["web -h", &format!("web {repo} --review skim --help"), "--no-repo --help", "--no-repo help name"] {
        assert!(heel.says(words).contains("heel <name> [dir]"), "{words}");
    }
    assert!(heel.says(&format!("init {repo} --help")).contains("heel init [dir]"));
}

/// What people may type out of habit, and what a flag was called before. That no text names them is checked in src/help/tests/.
#[test]
fn other_names_work() {
    let heel = Heel::new();
    let help = heel.says("help settings");
    assert!(help.contains("  --once "));
    assert_eq!([heel.says("help config"), heel.says("config --help")], [help.clone(), help]);
    let settings = heel.says("settings --once");
    assert!(settings.contains("Settings of app"));
    assert_eq!([heel.says("config"), heel.says("config --once")], [settings.clone(), settings]);
    let version = heel.says("--version");
    assert!(version.contains("Heel"));
    assert_eq!(heel.says("version"), version);
    assert!(heel.says("version --help").contains("Says which version of Heel this is."));
    heel.mistake(2, "version more", "doesn't know more", "heel help --version");
    heel.mistake(1, "web --workers two", "--busy-at-once is how many", "heel help name");
    heel.mistake(1, "web --busy-at-once two", "--busy-at-once is how many", "heel help name");
    heel.mistake(1, "web --merge them", "--merge is you or coordinator", "heel help name");
}

#[test]
fn a_mistake_gets_one_line() {
    let heel = Heel::new();
    heel.mistake(2, "", "no command given", "heel help");
    let repo = heel.home.path("code/app").display().to_string();
    for (status, words, what, see) in [
        (2, "help nonsense", "no command nonsense", ""),
        (2, "help init report", "one command", ""),
        (2, "web --nonsense", "no flag --nonsense", "name"),
        (2, "init --nonsense", "no flag --nonsense", "init"),
        (2, &format!("init {repo} extra"), "not also extra", "init"),
        (2, &format!("web {repo} extra"), "not also extra", "name"),
        (2, "init --review", "--review needs a value", "init"),
        (2, "--no-repo", "name for the coordinator is missing", "name"),
        (1, "web --review deep", "--review is none, skim or thorough", "name"),
        (1, "web --general", "--general goes with init", "name"),
        (2, "report --once --nonsense", "doesn't know --nonsense", "report"),
        (2, "usage --once --chat", "don't go together: --once --chat", "usage"),
        (2, "layout nonsense", "doesn't know nonsense", "layout"),
        (2, "layout report usage", "one pane at most", "layout"),
        (2, "resume --nonsense", "doesn't know --nonsense", "resume"),
        (2, "resume web more", "not also more", "resume"),
        (1, "resume --fresh", "--fresh needs a name", "resume"),
        (2, "sidebar --nonsense", "doesn't know --nonsense", "sidebar"),
        (2, "sidebar --write more", "doesn't know more", "sidebar"),
        (2, "bar more", "doesn't know more", "bar"),
        (2, "settings Review thorough", "settings takes no Review", "settings"),
        (2, "config Review thorough", "settings takes no Review", "settings"),
        (2, "update --nonsense", "doesn't know --nonsense", "update"),
        (2, "update --main more", "not also more", "update"),
        (2, "--version more", "doesn't know more", "--version"),
    ] {
        heel.mistake(status, words, what, format!("heel help {see}").trim_end());
    }
    assert_eq!(
        heel.fails(1, &mut heel.typed("settings --start")).words,
        "heel: there is no terminal here to show the settings in"
    );
}

/// Any other word is a coordinator's name. Where it can't be one, it was likely a typo.
#[test]
fn an_unknown_word_that_cant_be_a_name_is_no_command() {
    let heel = Heel::new();
    heel.mistake(1, "Report", "there is no command Report", "heel help");
    heel.home.sets.borrow_mut().insert("HERDR_ENV".into(), "".into());
    heel.mistake(1, "reprot", "there is no command reprot", "heel help");
}

#[test]
fn what_is_for_claude_says_so() {
    let heel = Heel::new();
    for word in ["kickoff", "cleanup", "yourself"] {
        heel.fails(1, &mut heel.typed(&format!("help {word}"))).has(&format!("type /heel {word}"));
    }
}

#[test]
fn it_has_color_only_in_a_terminal_and_not_with_no_color() {
    let heel = Heel::new();
    heel.home.sets.borrow_mut().insert("TERM".into(), "xterm".into());
    assert!(!heel.says("help").contains('\x1b'));
    let shows = |words: &str| {
        let mut terminal = Terminal::runs(&heel.home, &heel.typed(words), "");
        terminal.until("ended", |it| it.status());
        terminal.all()
    };
    let list = shows("help");
    assert!(list.contains("\x1b[1mStart\x1b[0m") && list.contains("\x1b[36mheel init\x1b[0m  "), "{list}");
    assert!(shows("help init").contains("\x1b[36m--review\x1b[0m  "));
    heel.home.sets.borrow_mut().insert("NO_COLOR".into(), "1".into());
    let list = shows("help");
    assert!(!list.contains('\x1b') && list.contains("  heel init  "), "{list}");
}
