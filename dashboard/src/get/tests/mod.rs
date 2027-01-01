//! What `get` decides and says. All of it from nothing to `heel`, with a made-up web, is in tests/checks/get.rs.

mod plan;
mod update;

use super::data::{self, Places};
use super::logic::{self, Call, How, Machine, ShellFile, Tool};
use super::view;
use crate::world::World;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

#[test]
fn it_knows_its_words() {
    assert_eq!(logic::call(&[]), Some(Call::default()));
    let all = Call { yes: true, dry: true, main: true, here: true, plugin: true };
    assert_eq!(logic::call(&["-y", "--dry-run", "--main", "--here", "--plugin"]), Some(all));
    for odd in ["--force", "yes", "", "--YES"] {
        assert_eq!(logic::call(&["--yes", odd]), None, "{odd}");
    }
}

#[test]
fn a_tag_is_only_what_looks_like_one() {
    let at = |tag: &str| format!("https://github.com/a/b/releases/tag/{tag}");
    for tag in ["v2.108.0", "jq-1.8.2", "v0.4", "1.2.3"] {
        assert_eq!(logic::tag_of(&at(tag)), Some(tag));
    }
    for odd in ["", "v1", "v1.2.3.4", "v1.2.3-rc1", "v1..2", "main", "panes-0123", "v1.2.3/../x"] {
        assert_eq!(logic::tag_of(&at(odd)), None, "{odd}");
    }
    assert_eq!(logic::tag_of("https://github.com/a/b/releases"), None);
}

#[test]
fn a_checksum_is_that_of_the_very_file() {
    let (one, other) = ("a".repeat(64), "b".repeat(64));
    let list = format!("{one}  jq-macos-arm64\n{other} *jq-linux-arm64\nshort  jq-short\n\nodd\n");
    assert_eq!(logic::sum_of("jq-macos-arm64", &list), Some(one.as_str()));
    assert_eq!(logic::sum_of("jq-linux-arm64", &list), Some(other.as_str()));
    for name in ["jq-macos", "jq-short", "macos-arm64", "odd"] {
        assert_eq!(logic::sum_of(name, &list), None, "{name}");
    }
}

#[test]
fn versions_are_compared_by_their_numbers() {
    for (version, than) in [("0.10.0", "0.9.0"), ("1.0.0", "0.99.99"), ("0.4.1", "0.4"), ("0.5", "0.4.9")] {
        assert!(logic::is_newer(version, than), "{version} {than}");
        assert!(!logic::is_newer(than, version), "{than} {version}");
    }
    assert!(!logic::is_newer("0.4.0", "0.4.0"));
    assert_eq!(logic::release("Heel 0.4.0\n"), Some("0.4.0"));
    for other in ["Heel 0.4.0 and 312 commits since (649b0b4 on main)", "Heel ", "co-herdr 0.3.0", ""] {
        assert_eq!(logic::release(other), None, "{other}");
    }
    let said = [
        ("herdr 0.9.5", "0.9.5"),
        ("2.1.0 (Claude Code)", "2.1.0"),
        ("jq-1.8.2\nmore 9", "1.8.2"),
        ("git version 2.50.1 (Apple)", "2.50.1"),
    ];
    for (said, number) in said {
        assert_eq!(logic::number_in(said), Some(number));
    }
    assert_eq!(logic::number_in("no number\n1.2"), None);
}

#[test]
fn each_shell_has_its_own_file() {
    let none = |_: &str| false;
    assert_eq!(logic::shell_file("/bin/zsh", true, none), Some(ShellFile::Zsh));
    assert_eq!(logic::shell_file("/opt/homebrew/bin/fish", true, none), Some(ShellFile::Fish));
    assert_eq!(logic::shell_file("/bin/bash", false, |_| true), Some(ShellFile::Bash(".bashrc")));
    assert_eq!(logic::shell_file("/bin/bash", true, none), Some(ShellFile::Bash(".bash_profile")));
    assert_eq!(logic::shell_file("/bin/bash", true, |name| name == ".profile"), Some(ShellFile::Bash(".profile")));
    assert_eq!(logic::shell_file("/bin/bash", true, |name| name != ".bash_profile"), Some(ShellFile::Bash(".bash_login")));
    for odd in ["", "/bin/tcsh", "/bin/zsh/"] {
        assert_eq!(logic::shell_file(odd, true, none), None, "{odd}");
    }
}

#[test]
fn a_line_that_puts_it_on_the_path_is_known() {
    for does in [
        "export PATH=\"$HOME/.local/bin:$PATH\"",
        "x\nfish_add_path ~/.local/bin # mine",
        "path+=(~/.local/bin) PATH=1",
        "export PATH=~/a#b:~/.local/bin:$PATH # x",
    ] {
        assert!(logic::puts_on_path(does), "{does}");
    }
    for not in [
        "",
        "# export PATH=\"$HOME/.local/bin:$PATH\"",
        "export PATH=/usr/bin",
        "ls ~/.local/bin",
        "PATH=x # .local/bin",
        "  # PATH=~/.local/bin",
    ] {
        assert!(!logic::puts_on_path(not), "{not}");
    }
    for file in ["/h/.config/fish/conf.d/heel.fish", "/h/.zshrc", "/h/.profile"] {
        assert!(logic::puts_on_path(logic::path_line(Path::new(file))), "{file}");
    }
}

#[test]
fn only_enter_and_yes_are_a_yes() {
    for yes in ["", "\r", "y", " Yes ", "YES"] {
        assert_eq!(logic::is_yes(yes), Some(true), "{yes:?}");
    }
    assert_eq!((logic::is_yes("n"), logic::is_yes("NO")), (Some(false), Some(false)));
    for odd in ["yeah", "ny", "q", "\u{1b}"] {
        assert_eq!(logic::is_yes(odd), None, "{odd:?}");
    }
}

#[test]
fn only_what_matters_of_an_install_is_shown() {
    let log = "getting  x\nlinked   a -> b\nmoved    old to new\nmissing  gh isn't logged in: gh auth login\nkept     mine\n         as it is\n\
               note     ~/.local/bin isn't on your PATH\noptional gh stack\n";
    assert_eq!(logic::worth_saying(log).collect::<Vec<_>>(), ["moved    old to new", "kept     mine", "         as it is"]);
}

#[test]
fn a_step_that_failed_shows_the_end_of_what_it_said() {
    let said: String = (1..=20).map(|at| format!("line {at}\n")).collect();
    let shown = view::failed("herdr", &said);
    assert!(shown.starts_with("\n✗ herdr didn't work. The last it said:\n\n    line 9\n"), "{shown}");
    assert!(shown.contains("    line 20\n\nWhat was done before this stays.") && !shown.contains("line 8\n"), "{shown}");
}

#[test]
fn the_plugins_id_is_that_of_the_manifest() {
    assert_eq!(logic::plugins_id("name = \"Heel\"\nid = \"heel\"\n"), Some("heel"));
    assert_eq!(logic::plugins_id("# id = \"heel\"\n[[x]]\nother_id = \"y\"\n"), None);
}

/// It's a word that anyone can type.
#[test]
fn only_a_folder_that_get_sh_made_is_taken_away() {
    let w = World::new();
    let all = ["heel-get.a1", ".heel-get.a1", "mine", "my-heel-get.a1"].map(|name| w.folder().join(name));
    all.iter().for_each(|folder| fs::create_dir_all(folder.join("log")).unwrap());
    let link = w.folder().join("heel-get.link");
    std::os::unix::fs::symlink(&all[2], &link).unwrap();
    all.iter().chain([&link, &w.folder().join("heel-get.none")]).for_each(|folder| drop(data::Made(folder)));
    drop(data::Made(Path::new("")));
    assert_eq!(all.map(|folder| folder.join("log").exists()), [false, false, true, true]);
    assert!(link.exists());
}

/// As in a container, where the process of each run has the same number.
#[test]
fn a_clone_gets_a_folder_that_nobody_has() {
    let w = World::new();
    let home = w.folder().clone();
    let to = Places { bin: home.join(".local/bin"), heel: home.join(".local/share/heel"), home };
    let (one, other) = (data::makes_half(&to).unwrap(), data::makes_half(&to).unwrap());
    assert!(one != other && one.is_dir() && other.is_dir());
}

/// Of runs that were killed. One that is a day old is of no run any more, and what only looks a bit like one of ours is the user's.
#[test]
fn what_killed_runs_left_is_taken_away() {
    let w = World::new();
    let home = w.folder().join("home");
    let to = Places { bin: home.join(".local/bin"), heel: home.join(".local/share/heel"), home: home.clone() };
    let temp = w.folder().join("tmp/heel-get.zzzzzz");
    fs::create_dir_all(&temp).unwrap();
    let ours = ["home/.local/share/heel.new.12-0", "home/.heel-get.a1B2c3", "tmp/heel-get.a1B2c3"];
    let users = [
        "home/.local/share/heel.new.mine",
        "home/.local/share/heel.new.12-",
        "home/heel-get.a1B2c3",
        "home/.heel-get.mine",
        "tmp/heel-get.a1B2c3.d",
        "tmp/.heel-get.a1B2c3",
    ];
    let makes = |name: &str, hours: u64| {
        let folder = w.folder().join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("file"), "").unwrap();
        fs::File::open(&folder).unwrap().set_modified(SystemTime::now() - Duration::from_secs(hours * 3600)).unwrap();
    };
    let there = |names: &[&str]| names.iter().filter(|name| w.folder().join(name).join("file").exists()).count();
    ours.iter().chain(&users).for_each(|name| makes(name, 23));
    data::clears_halves(&to, &temp);
    assert_eq!((there(&ours), there(&users)), (3, 6));
    ours.iter().chain(&users).for_each(|name| makes(name, 25));
    let link = w.folder().join("tmp/heel-get.linked");
    std::os::unix::fs::symlink(w.folder().join("home/.heel-get.mine"), link).unwrap();
    // A folder that get.sh hasn't made is a word that someone typed, and next to it nothing is ours.
    data::clears_halves(&to, &w.folder().join("tmp/other"));
    assert!(there(&ours[2..]) == 1 && there(&ours) == 1);
    data::clears_halves(&to, &temp);
    assert_eq!((there(&ours), there(&users)), (0, 6));
    assert!(temp.exists());
}

/// Two runs side by side have both looked before either has written.
#[test]
fn the_line_for_the_path_is_added_only_once() {
    let w = World::new();
    let file = w.folder().join("home/.zshrc");
    data::adds_to_path(&file).unwrap();
    let once = fs::read_to_string(&file).unwrap();
    data::adds_to_path(&file).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), once);
    fs::write(&file, b"# \xff").unwrap();
    data::adds_to_path(&file).unwrap();
    assert_eq!(fs::read(&file).unwrap(), [b"# \xff\n", once.as_bytes()].concat());
}

#[test]
fn a_shell_without_a_name_is_not_named() {
    assert_eq!(view::unknown_shell("~/.local/bin", ""), "For heel alone to work, put ~/.local/bin on the PATH of your shell.");
    assert!(view::unknown_shell("~/.local/bin", "tcsh").ends_with("of your shell, tcsh."));
}
