//! What gets a tool there that is missing.

use super::*;

fn mac() -> Machine {
    Machine { is_mac: true, has_brew: false, has_terminal: true, is_remote: false }
}

#[test]
fn nothing_is_got_that_is_there() {
    assert_eq!(logic::how(&[], &mac()), Some(vec![]));
}

#[test]
fn homebrew_gets_all_but_claude_code() {
    let on = Machine { has_brew: true, ..mac() };
    let all = vec![How::Claude, How::Brew(vec![Tool::Herdr, Tool::Gh, Tool::Git, Tool::Jq])];
    assert_eq!(logic::how(&Tool::ALL, &on), Some(all));
    assert_eq!(logic::how(&[Tool::Claude], &on), Some(vec![How::Claude]));
}

#[test]
fn without_homebrew_each_comes_from_who_makes_it() {
    let rest = [How::Herdr, How::Released(vec![Tool::Gh, Tool::Jq])];
    assert_eq!(logic::how(&Tool::ALL, &mac()), Some([&[How::Claude, How::Git], &rest[..]].concat()));
    let but_git = [Tool::Herdr, Tool::Gh, Tool::Jq];
    assert_eq!(logic::how(&but_git, &Machine { is_mac: false, has_terminal: false, ..mac() }), Some(rest.to_vec()));
}

#[test]
fn git_needs_someone_at_the_macs_screen() {
    let missing = [Tool::Claude, Tool::Git];
    for on in [Machine { is_mac: false, ..mac() }, Machine { has_terminal: false, ..mac() }, Machine { is_remote: true, ..mac() }]
    {
        assert_eq!(logic::how(&missing, &on), None);
        assert_eq!(logic::how(&[Tool::Claude], &on), Some(vec![How::Claude]));
    }
}

#[test]
fn it_names_what_installs_git() {
    let by = |manager: &'static str| move |name: &str| name == manager;
    assert_eq!(logic::installs_git(by("apt-get"), false).unwrap(), "sudo apt-get update && sudo apt-get install -y git");
    assert_eq!(logic::installs_git(by("apk"), true).unwrap(), "apk add git");
    assert_eq!(logic::installs_git(by("emerge"), false), None);
    assert!(view::no_git(false, None).contains("\n\n    with your system's package manager\n\n"));
    assert!(view::no_git(true, None).contains("xcode-select --install"));
}

#[test]
fn the_plan_is_a_list_with_numbers() {
    let text = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
    let shown = view::plan(&text(&["git", "jq", "gh"]), &text(&["get herdr", "link it in"]), false, &text(&["By the way."]));
    let whole = "You have:  git, jq and gh\nThis will:\n  1. get herdr\n  2. link it in\nNo sudo, and nothing you have is upgraded.\n\nBy the way.\n";
    assert_eq!(shown, whole);
    let shown = view::plan(&[], &text(&["get herdr"]), true, &[]);
    assert_eq!(shown, "This will:\n  1. get herdr\nNo sudo, and nothing you have is upgraded, except by Homebrew: itself, and what these need.\n");
}
