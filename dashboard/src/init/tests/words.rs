//! What it's called with, what that means, and what it refuses.

use super::super::logic::{call, host, is_github, name_of, names, Call, Start, Wrong};
use super::*;
use crate::settings::logic::catalog::{Key, Role};

#[test]
fn its_words_are_a_name_a_folder_and_flags() {
    let start = |by, words: &[&'static str]| match call(by, words) {
        Ok(Call::Start(start)) => start,
        other => panic!("{other:?}"),
    };
    let plain = |by, name, folder| Start { by, name, folder, no_repo: false, general: by == By::Init, sets: vec![] };
    assert_eq!(start(By::Init, &[]), plain(By::Init, "", None));
    assert_eq!(start(By::Init, &["a"]), plain(By::Init, "", Some("a")));
    assert_eq!(start(By::Name, &["web"]), plain(By::Name, "web", None));
    assert_eq!(start(By::Name, &["web", ""]), plain(By::Name, "web", Some("")));
    let all = start(By::Name, &["--no-repo", "web", "--lead-model", "opus", "a", "--review", "none", "--general"]);
    assert_eq!((all.name, all.folder, all.no_repo, all.general), ("web", Some("a"), true, true));
    // In the order in which they are written down, and the last one counts. One without a value sets nothing.
    let sets = |words| start(By::Init, words).sets.iter().map(|set| (set.key, set.value)).collect::<Vec<_>>();
    assert_eq!(all.sets.iter().map(|set| set.key).collect::<Vec<_>>(), [Key::Review, Key::Model(Role::Lead)]);
    assert_eq!(sets(&["--busy-at-once", "2", "--workers", "4", "--prs", ""]), [(Key::Workers, "4")]);
    assert!(!start(By::Init, &["--general", "--no-general"]).general);
    for (by, words, help) in [
        (By::Init, vec!["a", "-h"], "init"),
        (By::Name, vec!["web", "--help"], "name"),
        (By::Name, vec!["--no-repo", "help"], ""),
        (By::Name, vec!["--no-repo", "help", "init"], "init"),
    ] {
        assert_eq!(call(by, &words), Ok(Call::Help(help)), "{words:?}");
    }
    for (by, words, wrong) in [
        (By::Name, vec![], Wrong::NoName),
        (By::Name, vec!["web", "a", "b"], Wrong::TooMany("b")),
        (By::Init, vec!["a", "b"], Wrong::SecondFolder("b")),
        (By::Name, vec!["web", "--nonsense"], Wrong::NoFlag("--nonsense")),
        (By::Name, vec!["web", "--workers"], Wrong::NoValue("--workers")),
    ] {
        assert_eq!(call(by, &words), Err(wrong), "{words:?}");
    }
}

/// What it says, and with which status.
#[test]
fn a_wrong_call_says_where_the_help_is() {
    let w = herdr();
    let app = app(&w);
    let see = |what: &str, about: &str| format!("{what}. See: heel help{about}");
    for (by, words, status, said) in [
        (By::Name, vec![], 2, see("a name for the coordinator is missing", " name")),
        (By::Name, vec!["web", &app, "extra"], 2, see("a name and one folder is all it takes, not also extra", " name")),
        (By::Name, vec!["web", "--nonsense"], 2, see("there is no flag --nonsense", " name")),
        (By::Init, vec![&app, "extra"], 2, see("init takes one folder, not also extra", " init")),
        (By::Init, vec!["--prs"], 2, see("--prs needs a value", " init")),
        (By::Name, vec!["web", &app, "--general"], 1, see("--general goes with init", " name")),
        (By::Name, vec!["Web", &app], 1, see("name must match [a-z][a-z0-9_-]{0,31}", " name")),
        (
            By::Name,
            vec!["Web"],
            1,
            see("there is no command Web, and as a coordinator's name it must match [a-z][a-z0-9_-]{0,31}", ""),
        ),
        (
            By::Name,
            vec!["abcdefghijklmnopqrstuvwxyz0", &app],
            1,
            "abcdefghijklmnopqrstuvwxyz0-coord is too long for a herdr name (32 characters at most)".to_owned(),
        ),
        (By::Name, vec!["web", "/no/where"], 1, "/no/where is not a directory".to_owned()),
        (By::Init, vec!["/no/where"], 1, "can't open the folder /no/where".to_owned()),
    ] {
        assert_eq!(heel(by, &words), (Err(status), said), "{words:?}");
    }
    for flag in [
        "review",
        "merge",
        "prs",
        "permissions",
        "busy-at-once",
        "workers",
        "coordinator-model",
        "lead-model",
        "worker-model",
        "compact-at",
        "animations",
        "message-color",
    ] {
        let flag = format!("--{flag}");
        assert_eq!(heel(By::Name, &["web", &app, &flag]), (Err(2), see(&format!("{flag} needs a value"), " name")));
    }
    nothing_started(&w);
    assert_eq!(heel(By::Init, &["-h"]), (Ok(Last::Help("init".to_owned())), String::new()));
}

#[test]
fn a_command_of_claudes_is_told_from_a_name() {
    let w = herdr();
    for word in ["kickoff", "cleanup"] {
        let (ended, said) = heel(By::Name, &[word]);
        assert_eq!(ended, Err(1));
        has(&said, &["/heel"]);
    }
    nothing_started(&w);
}

#[test]
fn a_wrong_value_names_its_flag() {
    let w = herdr();
    let app = app(&w);
    for (flag, wrong, says) in [
        ("--review", vec!["deep"], "none, skim or thorough"),
        ("--merge", vec!["them"], "you or coordinator: who merges"),
        ("--prs", vec!["many"], "single (one per task) or stacked (small ones, each on the last)"),
        (
            "--permissions",
            vec!["bypassPermissions", "Auto"],
            "auto, manual or acceptEdits; skipping the checks is left out on purpose",
        ),
        (
            "--busy-at-once",
            vec!["0", "-1", "two", "03"],
            "how many leads and their workers may be busy at once: a number, 1 or more, or none for no limit",
        ),
        (
            "--compact-at",
            vec!["99999", "99k", "auto", "0100000", "200 k"],
            "a number of tokens, 100000 or more, such as 200k or 300k",
        ),
        ("--animations", vec!["slow"], "on or off: whether the report and usage panes move"),
        ("--message-color", vec!["pink", "blue"], "off or theme"),
    ] {
        for value in wrong {
            let said = refuses(&w, By::Name, &["web", &app, flag, value]);
            assert_eq!(said, format!("{flag} is {says}. See: heel help name"), "{value}");
        }
    }
    for flag in ["--coordinator-model", "--lead-model", "--worker-model"] {
        has(
            &refuses(&w, By::Name, &["web", &app, flag, "opus hihg"]),
            &[&format!("{flag}: Claude Code has no effort hihg, only low")],
        );
        has(&refuses(&w, By::Init, &[&app, flag, "sonnet for now"]), &[&format!("{flag}: "), "a model and, after it, an effort"]);
    }
    has(&refuses(&w, By::Name, &["web", &app, "--coordinator-model", "auto"]), &["Coordinator model can be"]);
    assert_eq!(set(&w), ["- Review: skim"]);
}

#[test]
fn every_flag_is_written_to_the_settings_of_the_project() {
    let w = herdr();
    let app = app(&w);
    let flags = "--review none --merge coordinator --prs stacked --permissions manual --busy-at-once 3 --worker-model auto --compact-at 150k \
                 --animations off --message-color theme";
    let mut words = vec!["web", app.as_str(), "--coordinator-model", "opus xhigh", "--lead-model", "sonnet high"];
    words.extend(flags.split(' ').filter(|word| !word.is_empty()));
    has(&starts(By::Name, &words), &["permissions manual, model opus, effort xhigh, compacts at 150000 tokens"]);
    let mut lines = set(&w);
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "- Animations: off",
            "- Compact at: 150k",
            "- Coordinator effort: xhigh",
            "- Coordinator model: opus",
            "- Lead effort: high",
            "- Lead model: sonnet",
            "- Merge: me",
            "- Message color: theme",
            "- PRs: stacked",
            "- Permissions: manual",
            "- Review: none",
            "- Worker model: auto",
            "- Workers: 3",
        ]
    );
    assert!(!w.folder().join("heel/settings.md").exists(), "a flag counts for its project alone");
    // Their names from before.
    starts(By::Name, &["two", &app, "--merge", "me", "--workers", "4"]);
    let now = set(&w);
    assert!(now.contains(&"- Merge: me".to_owned()) && now.contains(&"- Workers: 4".to_owned()), "{now:?}");
}

#[test]
fn a_word_alone_can_be_a_command_that_was_typed_wrong() {
    let w = herdr();
    w.state().sets.remove("HERDR_ENV");
    let here = "run this in a terminal inside herdr";
    for (words, said) in [
        (vec!["statsu"], format!("there is no command statsu, and to start a coordinator of that name, {here}. See: heel help")),
        (vec!["web", "/x"], here.to_owned()),
        (vec!["Web", "/x"], here.to_owned()),
    ] {
        assert_eq!(refuses(&w, By::Name, &words), said);
    }
}

#[test]
fn a_folders_name_becomes_one_for_herdr() {
    for (folder, name) in [
        ("/a/plain", "plain"),
        ("/a/My.Big_Project", "my-big_project"),
        ("/a/two words", "two-words"),
        ("/a/2nd-site", "nd-site"),
        ("/a/_.notes", "notes"),
        ("/a/caf\u{e9}s", "caf-s"),
        ("/a/abcdefghijklmnopqrstuvwxyz-and-more", "abcdefghijklmnopqrstuvwx"),
        ("/a/2026", ""),
    ] {
        assert_eq!(name_of(folder), name, "{folder}");
    }
    let w = herdr();
    let year = plain(&w, "2026");
    has(&refuses(&w, By::Init, &[&year]), &["name must match"]);
    // With the general session too: herdr refuses a name over 32 characters.
    let long = plain(&w, "abcdefghijklmnopqrstuvwxyz-and-more");
    has(&starts(By::Init, &[&long]), &["general abcdefghijklmnopqrstuvwx-general: ", "coordinator abcdefghijklmnopqrstuvwx ("]);
}

#[test]
fn a_coordinator_stands_out_in_herdr() {
    let all = |by, name, in_repo| {
        let (its, general) = names(by, name, in_repo).unwrap();
        [its.name, its.who, its.label, general.name, general.who, general.label]
    };
    assert_eq!(all(By::Init, "app", true), ["app", "app-coord", "coordinator", "app-general", "app-general", "general"]);
    assert_eq!(all(By::Init, "app", false), ["app", "app-coord", "app-coord", "app-general", "app-general", "app-general"]);
    // One that is called like that itself keeps its name. A project may be called so, and then it's no coordinator's.
    assert_eq!(all(By::Name, "web-coord", true)[..3], ["web-coord", "web-coord", "web-coord"]);
    assert_eq!(all(By::Init, "my-coord", true)[..2], ["my-coord", "my-coord-coord"]);
    assert_eq!(names(By::Name, &"a".repeat(27), true), Err("a".repeat(27) + "-coord"));
}

#[test]
fn the_host_of_a_project_is_where_git_gets_it() {
    for (url, its) in [
        ("https://github.com/a/b.git", Some("github.com")),
        ("https://me:secret@github.com:443/a/b", Some("github.com")),
        ("ssh://git@ssh.github.com:443/a/b.git", Some("github.com")),
        ("git@github.com:a/b.git", Some("github.com")),
        ("git@github.com-work:a/b.git", Some("github.com")),
        ("github-work:a/b.git", Some("github.com")),
        ("git@example.ghe.com:a/b.git", Some("example.ghe.com")),
        ("git@gitlab.com:a/b.git", Some("gitlab.com")),
        ("/srv/git/b.git", None),
        ("../b.git", None),
        ("file:///srv/b.git", None),
        ("", None),
    ] {
        assert_eq!(host(url), its, "{url}");
    }
    let all = ["github.com", "example.ghe.com", "gitlab.com", "github.example.com", "ghe.com"];
    assert_eq!(all.map(is_github), [true, true, false, false, false]);
}

#[test]
fn a_folder_without_a_repository_is_only_taken_if_that_is_meant() {
    let w = herdr();
    let desk = plain(&w, "desk");
    let said = refuses(&w, By::Name, &["web", &desk]);
    assert_eq!(said, format!("{desk} is not a git repository (use --no-repo for a plain folder)"));
}

/// Where there is none, init starts them in the folder itself.
#[test]
fn a_git_that_cant_tell_isnt_taken_for_no_repository() {
    // In a worktree without its repository.
    const GONE: &str = "fatal: not a git repository: /code/app/.git/worktrees/web";
    let w = herdr();
    for (how, words, why) in [
        ("git-refuses", "fatal: not yours", "fatal: not yours"),
        ("git-refuses", GONE, GONE),
        ("git-hangs", "", "no answer within 30 seconds"),
    ] {
        w.says(how, words);
        for (by, words) in [(By::Init, vec![]), (By::Name, vec!["web"])] {
            let said = refuses(&w, by, &words);
            assert_eq!(said, format!("git can't tell whether {} is in a repository, so nothing was started: {why}", app(&w)));
        }
        // Who wants none doesn't need to know.
        starts(By::Init, &["--no-repo", &app(&w)]);
        anew(&w);
        w.without(how);
    }
}

#[test]
fn without_its_role_nothing_starts() {
    let w = herdr();
    let role = w.folder().join("heel/coordinator.md");
    fs::remove_file(&role).unwrap();
    for (by, words) in [(By::Name, vec!["web"]), (By::Init, vec![])] {
        assert_eq!(refuses(&w, by, &words), format!("missing {}", role.display()));
    }
}
