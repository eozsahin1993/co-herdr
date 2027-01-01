//! What the help says, and that it leaves nothing out. That bin/heel shows it is in dashboard/tests/program/help.rs.

use super::logic::Page;
use super::view::page;
use std::fs;

const COMMANDS: [&str; 16] = [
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
    "",
];

fn help(command: &str) -> String {
    page(Page::of(command).unwrap(), false)
}

/// A file of this repo.
fn file(path: &str) -> String {
    fs::read_to_string(crate::clone().join(path)).unwrap()
}

#[test]
fn the_list_has_every_command_and_fits_a_screen() {
    let list = help("");
    assert!(list.lines().count() <= 24, "more than 24 lines");
    // The first words that bin/heel itself knows, each in a case of its own, so a new command can't be left out.
    let heel = file("bin/heel");
    let (_, cases) = heel.split_once("\ncase $1 in\n").expect("bin/heel goes by its first word");
    let known = cases
        .lines()
        .filter_map(|line| line.strip_prefix("  ").filter(|line| !line.starts_with([' ', '#', '*']))?.split_once(')'));
    let compared: Vec<&str> = known.flat_map(|(words, _)| words.split('|')).chain(["help"]).collect();
    // With terminal, and without name and none. No pane is opened for that any more, and it only says so.
    assert_eq!(compared.len(), COMMANDS.len() - 1, "found {compared:?} in bin/heel");
    for command in compared.into_iter().filter(|command| *command != "terminal") {
        assert!(list.contains(&format!("  heel {command} ")), "{command} isn't in the list");
        assert!(COMMANDS.contains(&command), "{command} isn't in this test");
    }
    assert!(list.contains("  heel <name> ") && list.contains("type /heel"));
    assert!(!list.contains('['), "what is optional is for the help of that command");
}

#[test]
fn each_command_has_its_own_that_fits_a_terminal() {
    for command in COMMANDS {
        let shown = help(command);
        assert!(shown.lines().all(|line| line.len() <= 80), "over 80 columns: {command}");
        assert!(shown.bytes().all(|c| c == b'\n' || (b' '..=b'~').contains(&c)), "not plain ASCII: {command}");
        assert!(shown.contains(&format!("heel {}", if command == "name" { "<name>" } else { command })), "{command}");
        assert_eq!(shown.contains("  heel init "), command.is_empty(), "{command}");
        assert!(!shown.contains("# ") && !shown.ends_with('\n'), "{command}");
    }
    for (other, same) in [("config", "settings"), ("version", "--version"), ("<name>", "name")] {
        assert_eq!(help(other), help(same));
    }
    assert_eq!(Page::of("nonsense"), None);
}

#[test]
fn optional_parts_are_said_in_words() {
    for command in ["init", "name", "resume", "layout", "help"] {
        assert!(help(command).contains(" is optional: "), "{command}");
    }
}

/// Not --general, which init does anyway, and not what only Claude's own scripts pass.
#[test]
fn every_flag_is_in_the_help() {
    let (words, init, name) = (file("dashboard/src/init/logic.rs"), help("init"), help("name"));
    let (commands, settings) = (file("docs/commands.md"), file("docs/settings.md"));
    // What it was called before isn't in the help.
    let flags = words.split('"').filter_map(|word| word.strip_prefix("--")).filter(|flag| !["help", "workers"].contains(flag));
    let flags: Vec<&str> = flags.collect();
    assert!(flags.contains(&"message-color") && flags.contains(&"no-repo"), "found no flags in it: {flags:?}");
    for flag in flags.into_iter().filter(|flag| *flag != "general") {
        assert!(init.contains(&format!("  --{flag} ")), "heel help init lacks --{flag}");
        assert!(flag == "no-general" || name.contains(&format!("  --{flag} ")), "heel help name lacks --{flag}");
        let is_in_docs = match flag {
            "no-general" | "no-repo" => commands.contains(&format!("--{flag}")),
            flag => settings.contains(&format!("| `--{flag}` |")),
        };
        assert!(is_in_docs, "the docs lack --{flag}");
    }
    for (command, all) in [
        ("report", &["  --once ", "  --no-repo ", "heel layout", "Ctrl-C"][..]),
        ("usage", &["  --once ", "  --no-repo ", "heel layout", "Ctrl-C"]),
        ("resume", &["  --fresh "]),
        ("sidebar", &["  --write "]),
        ("update", &["  --release ", "  --main "]),
        ("settings", &["  --once "]),
    ] {
        all.iter().for_each(|flag| assert!(help(command).contains(flag), "{command}: {flag}"));
    }
}

/// They work, as people type one out of habit and the others are of before.
#[test]
fn no_text_names_what_has_another_name() {
    let docs = fs::read_dir(crate::clone().join("docs")).unwrap().map(|one| one.unwrap().path());
    let docs = docs.filter(|path| path.extension().is_some_and(|end| end == "md")).map(|path| fs::read_to_string(path).unwrap());
    let all: Vec<String> = COMMANDS.iter().map(|command| help(command)).chain([file("README.md")]).chain(docs).collect();
    assert!(all.len() > COMMANDS.len() + 3, "found no docs");
    for text in all {
        ["heel config", "heel version", "--workers", "--merge me"]
            .iter()
            .for_each(|old| assert!(!text.contains(old), "{old} in {text}"));
    }
}

#[test]
fn the_docs_show_the_same_list() {
    assert!(file("docs/commands.md").contains(&format!("```\n{}\n```", help(""))));
}

/// Of the headings, and of what is typed.
#[test]
fn in_a_terminal_it_has_colors() {
    let list = page(Page::List, true);
    assert!(list.starts_with("\x1b[1;36mheel\x1b[0m: start and watch"), "{list}");
    for line in [
        "\x1b[1mStart\x1b[0m",
        "  \x1b[36mheel init\x1b[0m            set up",
        "  \x1b[36mheel help <command>\x1b[0m  one command",
    ] {
        assert!(list.contains(&format!("\n{line}")), "{line}");
    }
    let init = page(Page::Init, true);
    assert!(init.starts_with("\x1b[1;36mheel init [dir] [flags]\x1b[0m\n"), "{init}");
    assert!(init.contains("\n  \x1b[36m--coordinator-model\x1b[0m the coordinator's model"), "{init}");
    for command in COMMANDS {
        let colored = page(Page::of(command).unwrap(), true);
        assert_eq!(
            ["\x1b[1;36m", "\x1b[1m", "\x1b[36m", "\x1b[0m"].iter().fold(colored, |text, color| text.replace(color, "")),
            help(command)
        );
    }
}
