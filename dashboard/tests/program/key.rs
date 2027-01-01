//! `heel key` through bin/heel: the key in herdr's config that opens the coordinator. It only gets there after a yes, which takes a real
//! terminal. What it does with which config is checked in src/herdr_config/tests/key.rs.

use crate::home::{Home, Said};
use crate::terminal::Terminal;
use std::fs;

const CONFIG: &str = "home/.config/herdr/config.toml";
const QUESTION: &str = "[Y/n]";

fn with(config: &str) -> Home {
    let home = Home::new();
    home.is_installed();
    home.write(CONFIG, config);
    home
}

#[track_caller]
fn runs(home: &Home, script: &str, status: i32, words: &[&str]) -> Said {
    let said = home.ends(&mut home.script(script, words));
    assert_eq!(said.status, Some(status), "{words:?}: {said:#?}");
    said
}

#[track_caller]
fn key(home: &Home, status: i32, words: &[&str]) -> Said {
    runs(home, "bin/heel", status, &[&["key"], words].concat())
}

/// It's as it was, and nothing is beside it.
#[track_caller]
fn untouched(home: &Home, config: &str) {
    assert_eq!(home.text_of(CONFIG), config);
    let folder = fs::read_dir(home.path(CONFIG).parent().unwrap()).unwrap();
    assert_eq!(folder.map(|one| one.unwrap().file_name()).collect::<Vec<_>>(), ["config.toml"]);
}

fn keys(home: &Home) -> usize {
    home.text_of(CONFIG).matches("heel.open").count()
}

#[test]
fn the_command_adds_it_names_it_and_takes_it_out() {
    let own = "onboarding = false\n\n[keys]\nprefix = \"ctrl+a\"\n";
    let home = with(own);
    let link = format!("herdr plugin link {}", home.path("heel").display());
    key(&home, 0, &[]).has("command = \"heel.open\"").has(&link);
    untouched(&home, own);
    key(&home, 0, &["--write"]).has("press ctrl+a, then shift+c");
    assert_eq!(home.text_of(CONFIG), home.text_of("fake/checked"), "herdr checked something else");
    home.called("herdr server reload-config");
    home.called("herdr --session default server reload-config");
    home.not_called("--session old");
    assert_eq!(key(&home, 0, &["--words"]).out, "ctrl+a, then shift+c");
    key(&home, 0, &["--remove"]);
    assert_eq!(home.text_of(CONFIG), own);
    let none = key(&home, 1, &["--words"]);
    assert_eq!((none.out.as_str(), none.words.as_str()), ("", ""));
    key(&home, 2, &["--nonsense"]);
    key(&home, 2, &["--write", "--remove"]);
}

#[test]
fn the_installer_asks_once() {
    let home = with("onboarding = false\n");
    let asks = |answer: Option<&str>| {
        let mut it = Terminal::runs(&home, &home.script("bin/heel", &["key", "--ask"]), "");
        if let Some(answer) = answer {
            it.draws(QUESTION);
            it.types(answer);
        }
        let (status, all) = it.ends_by_itself();
        assert_eq!(status, 0, "{all}");
        all
    };
    let said = asks(Some("n\r"));
    assert!(said.contains("No key. For one later: heel key --write"), "{said}");
    untouched(&home, "onboarding = false\n");
    assert_eq!(asks(None).trim_end(), "ended 0.");
    // What they ask for later counts again.
    key(&home, 0, &["--write"]);
    key(&home, 0, &["--remove"]);
    asks(Some("\r"));
    assert_eq!(keys(&home), 1);
}

/// get.sh of 0.4.0 looks for this one before it offers the key.
#[test]
fn the_file_that_an_older_installer_looks_for_does_the_same() {
    let home = with("onboarding = false\n");
    runs(&home, "bin/key.sh", 0, &["--write"]);
    assert_eq!(keys(&home), 1);
    runs(&home, "bin/key.sh", 0, &["--remove"]);
    assert_eq!(home.text_of(CONFIG), "onboarding = false\n");
}
