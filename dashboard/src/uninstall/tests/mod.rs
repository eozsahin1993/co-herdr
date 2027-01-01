//! What is taken away, and what stays. With the real git and install.sh it is in tests/checks/uninstall.rs.

use super::logic::{self, are_at_github, call, file_of_theirs, is_alone, is_yes, still_run, Agent, Theirs};
use super::view::Itself;
use super::{uninstall, view};
use crate::installed::Places;
use crate::resume::Said;
use crate::start::Stop;
use crate::world::World;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

#[test]
fn it_takes_one_flag() {
    assert_eq!(call(&[]), Ok(false));
    assert_eq!(call(&["--yes"]), Ok(true));
    assert_eq!(call(&["--all"]), Err("--all"));
    assert_eq!(call(&["--yes", "now"]), Err("now"));
    assert_eq!(view::wrong("now"), "heel: uninstall doesn't know now. See: heel help uninstall");
    for (answer, yes) in [("y\n", true), ("YES\n", true), ("\n", false), ("n\n", false), ("yeah\n", false)] {
        assert_eq!(is_yes(answer), yes, "{answer}");
    }
}

#[test]
fn only_coordinators_that_run_hold_it_up() {
    let agent = |name: &str, runs| Agent { name: Some(name.to_owned()), runs };
    let mut all = vec![agent("b-coord", true), agent("a-general", true), agent("b-coord", true), agent("c-coord", false)];
    all.extend([agent("feat-x", true), agent("coordinator", true), Agent { name: None, runs: true }]);
    assert_eq!(still_run(&all), ["a-general", "b-coord"]);
}

#[test]
fn only_what_heel_makes_is_heels() {
    let ours = "\
!! dashboard/bin/heel-0123456789ab
!! dashboard/bin/heel-panes-0123456789ab
!! dashboard/bin/settings-0123456789ab
!! dashboard/bin/tried
!! dashboard/bin/failed
!! dashboard/bin/unused
!! dashboard/bin.new/unused
!! dashboard/bin/bin.new/unused
!! dashboard/bin/new.Ab12Cd/heel-linux-arm64
!! dashboard/bin/new.Ab12Cd/SHA256SUMS
!! dashboard/bin/new.Ab12Cd/problem
!! dashboard/bin/new.Ab12Cd
!! dashboard/bin/next.12-0/version.tar
!! dashboard/bin/next.12-0/dashboard/src/main.rs
!! dashboard/bin/next.Ab12Cd/agents/mod.rs
";
    assert_eq!(file_of_theirs(ours, "H README.md\nH get.sh\n"), None);
    for theirs in [
        "?? dashboard/bin/tried", // git doesn't ignore it, so that's another one
        " M README.md",
        "!! dashboard/bin/my-notes.md",
        "!! dashboard/bin/heel-0123456789ab.txt",
        "!! dashboard/bin/heel-0123456789AB",
        "!! dashboard/bin/new.Ab12Cd/notes",
        "!! dashboard/bin/next.12-0/notes",
        "!! dashboard/bin/next.week/agents/list.md",
        "!! dashboard/bin/next.12-/version.tar",
        "!! dashboard/bin/next./version.tar",
        "!! dashboard/bin/new.ideas-1/problem",
        "!! dashboard/bin/new.Ab12Cde/problem",
        "!! dashboard/bin/other/version.tar",
        "!! dashboard/bin.new/notes",
        "!! dashboard/bin/bin.new/notes",
        "!! dashboard/target/release/mine",
        "!! CLAUDE.local.md",
    ] {
        assert_eq!(file_of_theirs(&format!("{ours}{theirs}\n"), "").as_deref(), Some(&theirs[3..]));
    }
    // Git was told not to show what is changed in those.
    assert_eq!(file_of_theirs(ours, "H get.sh\nh README.md\n").as_deref(), Some("README.md"));
    assert_eq!(file_of_theirs(ours, "S get.sh\n").as_deref(), Some("get.sh"));
    let long = "é".repeat(200);
    assert_eq!(file_of_theirs(&format!("?? {long}\n"), "").map(|name| name.chars().count()), Some(80));
}

#[test]
fn what_github_has_not_is_the_users() {
    let github = "aaa\tHEAD\naaa\trefs/heads/main\nbbb\trefs/tags/v0.1.0\nccc\trefs/tags/v0.1.0^{}\n";
    assert!(are_at_github("aaa refs/heads/main\nold refs/remotes/origin/gone\nbbb refs/tags/v0.1.0\n", github));
    // A branch here can be behind the one there. Whether its commits are there is another question.
    assert!(are_at_github("old refs/heads/main\n", github));
    for theirs in
        ["aaa refs/heads/idea", "aaa refs/tags/v0.1.0", "aaa refs/tags/mine", "aaa refs/stash", "aaa refs/remotes/mine/main"]
    {
        assert!(!are_at_github(&format!("aaa refs/heads/main\n{theirs}\n"), github), "{theirs}");
    }
    assert_eq!(logic::at_github(github), "aaa\naaa\nbbb\nccc\n");
    let types = "commit aaa\ntag bbb\nblob eee\ntree fff\n";
    // One that only GitHub has doesn't matter. One of this clone that git can't read may be anything.
    assert_eq!(logic::commits(&format!("{types}ddd missing\n")), ["aaa", "bbb"]);
    assert_eq!(logic::all_commits(types), Some(vec!["aaa", "bbb"]));
    assert_eq!(logic::all_commits(&format!("{types}ddd missing\n")), None);
    assert!(is_alone("worktree /a\nHEAD aaa\nbranch refs/heads/main\n\n"));
    assert!(!is_alone("worktree /a\nHEAD aaa\n\nworktree /b\nHEAD aaa\n\n") && !is_alone(""));
}

/// A clone of the user's own in a home where it's linked in, beside things of theirs.
fn installed() -> (World, PathBuf, Places) {
    let w = World::new();
    let home = w.folder().to_path_buf();
    let to = Places {
        data: home.join(".config/heel"),
        at_home: home.join(".config/heel"),
        state: home.join("state"),
        home: home.clone(),
    };
    let clone = home.join("code/heel");
    for file in ["bin/heel", "skills/heel/SKILL.md", "skills/heel-watch/SKILL.md", "roles/coordinator.md", "dashboard/show.sh"] {
        w.write(&format!("code/heel/{file}"), "");
    }
    w.write(".claude/skills/mine/SKILL.md", "");
    w.write(".claude/skills/heel.before-heel/SKILL.md", "");
    w.write(".claude/themes/heel-theme.json", "{}");
    w.write(".claude/themes/mine.json", "{}");
    w.write(".config/heel/projects/app.md", "- Review: thorough\n");
    w.write(".local/bin/other", "");
    for (leads, link) in [
        ("code/heel/bin/heel", ".local/bin/heel"),
        ("code/heel/skills/heel", ".claude/skills/heel"),
        ("code/heel/skills/heel-watch", ".claude/skills/heel-watch"),
        ("code/heel/roles/coordinator.md", ".config/heel/coordinator.md"),
        ("code/heel/dashboard", ".config/heel/dashboard"),
        (".local/bin/other", ".claude/skills/other"),
    ] {
        symlink(home.join(leads), home.join(link)).unwrap();
    }
    for (leads, link) in
        [("heel-theme.json", "heel-teal-light.json"), ("heel-theme.json", "heel-mine.json"), ("mine.json", "heel-blue.json")]
    {
        symlink(leads, home.join(".claude/themes").join(link)).unwrap();
    }
    w.says("plugins", "heel\n");
    (w, clone, to)
}

fn takes_away(clone: &std::path::Path, to: &Places, words: &[&str]) -> (Result<(), Stop>, String) {
    let mut said = Said::new(false);
    let ended = uninstall(clone, to, words, &mut said);
    (ended, said.all())
}

#[test]
fn links_of_heels_go_and_nothing_else() {
    let (w, clone, to) = installed();
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok(), "{said}");
    let there = |name: &str| w.folder().join(name).symlink_metadata().is_ok();
    for gone in [
        ".local/bin/heel",
        ".claude/skills/heel",
        ".claude/skills/heel-watch",
        ".config/heel/coordinator.md",
        ".config/heel/dashboard",
        ".claude/themes/heel-theme.json",
        ".claude/themes/heel-teal-light.json",
    ] {
        assert!(!there(gone), "{gone}");
    }
    for stays in [
        ".local/bin/other",
        ".claude/skills/mine",
        ".claude/skills/other",
        ".claude/skills/heel.before-heel",
        ".claude/themes/mine.json",
        ".claude/themes/heel-mine.json",
        ".claude/themes/heel-blue.json",
        ".config/heel/projects/app.md",
        "code/heel/bin/heel",
    ] {
        assert!(there(stays), "{stays}");
    }
    assert!(said.contains("Heel itself stays in ~/code/heel, as you made it yourself."), "{said}");
    assert!(said.contains("them their names back:\n      ~/.claude/skills/heel.before-heel\n"), "{said}");
    assert!(said.contains("  - the plugin in herdr\n") && !said.contains("the key in"), "{said}");
    assert!(!crate::ask::herdr::has_plugin("heel"));
}

#[test]
fn what_cant_be_taken_away_is_said_so() {
    use std::os::unix::fs::PermissionsExt;
    let (w, clone, to) = installed();
    let folder = w.folder().join(".local/bin");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let is_root = fs::write(folder.join("root"), "").is_ok(); // who may do anything
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    if !is_root {
        assert_eq!(ended.map_err(|stop| stop.1), Err(1));
        assert!(said.contains("couldn't take away ~/.local/bin/heel: "), "{said}");
        let finishes = format!("this finishes it:\n  {}/bin/heel uninstall\nStill there:", clone.display());
        assert!(said.contains("Heel isn't uninstalled yet") && said.contains(&finishes), "{said}");
        assert!(!w.folder().join(".claude/skills/heel").is_symlink(), "it stopped there");
    }
}

#[test]
fn it_asks_first() {
    let (w, clone, to) = installed();
    let (ended, said) = takes_away(&clone, &to, &[]);
    let Err(Stop(why, 1)) = ended else { panic!("it went on: {said}") };
    assert_eq!(why, view::NOBODY);
    w.says("terminal", "");
    w.says("types", "\n");
    let (ended, said) = takes_away(&clone, &to, &[]);
    assert!(ended.is_err() && said.ends_with(view::NOTHING), "{said}");
    assert!(w.folder().join(".local/bin/heel").is_symlink());
    w.says("types", "y\n");
    let (ended, said) = takes_away(&clone, &to, &[]);
    assert!(ended.is_ok(), "{said}");
    assert!(!w.folder().join(".local/bin/heel").is_symlink());
}

#[test]
fn a_herdr_that_doesnt_answer_holds_it_up() {
    for slow in ["agent list", "session list"] {
        let (w, clone, to) = installed();
        w.says("herdr-slow", slow);
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        let Err(Stop(why, 1)) = ended else { panic!("{slow}: it went on: {said}") };
        assert!(why.contains("couldn't ask herdr whether a coordinator runs, so nothing was changed"), "{why}");
        assert!(why.contains("no answer within 30 seconds"), "{why}");
        assert!(w.folder().join(".local/bin/heel").is_symlink() && said.is_empty());
    }
}

/// As one that was updated while the old one still runs. What nobody can say may be a coordinator.
#[test]
fn a_herdr_that_doesnt_say_who_runs_holds_it_up() {
    let mismatch = r#"{"error":{"code":"protocol_mismatch","message":"the server is older"}}"#;
    for (says, why) in [
        (format!("agent list\n1\n{mismatch}\n"), "the server is older"),
        ("agent list\n0\noh\n".to_owned(), "its answer can't be read"),
        ("agent list\n0\n{\"result\":{}}\n".to_owned(), "its answer can't be read"),
        // Only the other session of herdr that runs.
        (format!("--session default agent list\n1\n{mismatch}\n"), "the server is older"),
        // Or nobody knows which sessions there are.
        ("session list --json\n1\nherdr: Permission denied\n".to_owned(), "Permission denied"),
        ("session list --json\n0\noh\n".to_owned(), "its answer can't be read"),
        (format!("session list --json\n0\n{mismatch}\n"), "its answer can't be read"),
        // Or it says something else of them than what we read.
        (
            "session list --json\n0\n{\"sessions\":[{\"name\":\"default\",\"status\":\"running\"}]}\n".to_owned(),
            "its answer can't be read",
        ),
        ("agent list\n0\n{\"result\":{\"agents\":[{\"id\":\"app-coord\"}]}}\n".to_owned(), "its answer can't be read"),
    ] {
        let (w, clone, to) = installed();
        w.says("herdr-says", &says);
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        let Err(Stop(stop, 1)) = ended else { panic!("{says}: it went on: {said}") };
        assert!(stop.contains("so nothing was changed: ") && stop.contains(why), "{says}: {stop}");
        assert!(w.folder().join(".local/bin/heel").is_symlink() && said.is_empty());
    }
}

/// On a socket of its own, it isn't one of those sessions.
#[test]
fn a_herdr_that_answers_with_an_error_runs_though_it_knows_of_none() {
    let (w, clone, to) = installed();
    w.says("sessions", r#"{"sessions": [{"name": "default", "running": false}]}"#);
    w.says("herdr-says", "agent list\n1\nError: Custom { kind: Other, error: \"protocol_mismatch\" }\n");
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_err() && w.folder().join(".local/bin/heel").is_symlink(), "{said}");
}

#[test]
fn a_herdr_from_before_it_had_sessions_has_only_one() {
    let (w, clone, to) = installed();
    w.says("no-sessions", "");
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok() && !w.folder().join(".local/bin/heel").is_symlink(), "{said}");
}

#[test]
fn without_a_herdr_that_runs_nobody_works_with_it() {
    let (w, clone, to) = installed();
    w.with("herdr-down");
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok() && !w.folder().join(".local/bin/heel").is_symlink(), "{said}");
}

#[test]
fn a_herdr_that_doesnt_say_whether_it_has_the_plugin_is_named() {
    let (w, clone, to) = installed();
    w.says("herdr-says", "plugin list --json\n1\nherdr: no\n");
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok(), "{said}");
    assert!(!said.contains("  - the plugin in herdr\n"), "{said}");
    assert!(said.contains("couldn't ask herdr whether it has the plugin: herdr plugin list: herdr: no\n"), "{said}");
    assert!(said.contains("\n  - maybe the plugin in herdr. To take it away: herdr plugin uninstall heel\n"), "{said}");
    let (w, clone, to) = installed();
    w.says("herdr-says", "plugin list --json\n0\n{\"error\": {\"code\": \"odd\"}}\n");
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok() && said.contains("\n  - maybe the plugin in herdr."), "{said}");
    // And one that keeps it.
    let (w, clone, to) = installed();
    w.says("herdr-says", "plugin uninstall heel\n1\nherdr: no\n");
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok(), "{said}");
    assert!(said.contains("\n  - the plugin in herdr. To take it away: herdr plugin uninstall heel\n"), "{said}");
}

/// What herdr has belongs to the one that is in use.
#[test]
fn from_another_clone_nothing_is_taken_away() {
    let (w, clone, to) = installed();
    w.write("code/heel/get.sh", "");
    w.write("code/dev/bin/heel", "");
    let (ended, said) = takes_away(&w.folder().join("code/dev"), &to, &["--yes"]);
    let Err(Stop(why, 1)) = ended else { panic!("it went on: {said}") };
    assert!(why.contains("the one in ~/code/heel, not this one in ~/code/dev, so nothing was changed"), "{why}");
    assert!(why.ends_with(&format!("To uninstall that one: {}/bin/heel uninstall", clone.display())), "{why}");
    assert!(said.is_empty() && crate::ask::herdr::has_plugin("heel"));
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok(), "{said}");
}

#[test]
fn a_folder_it_cant_look_into_isnt_done_yet() {
    use std::os::unix::fs::PermissionsExt;
    let folders = [".claude/skills", ".claude/themes", ".local/bin", ".config/heel"];
    // With 444, as after a chmod -R 644, it only says which names there are.
    for (folder, mode) in folders.iter().flat_map(|folder| [(folder, 0o000), (folder, 0o444)]) {
        let (w, clone, to) = installed();
        let path = w.folder().join(folder);
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        let is_root = fs::read_dir(path.join(".")).is_ok(); // who may do anything
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        if is_root {
            return;
        }
        assert_eq!(ended.map_err(|stop| stop.1), Err(1), "{said}");
        assert!(said.contains(&format!("couldn't look into ~/{folder} for links to Heel: ")), "{said}");
        assert!(said.contains("Heel isn't uninstalled yet"), "{said}");
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_ok() && said.contains("Heel is uninstalled. Still there:"), "{said}");
    }
}

/// As on a disk that isn't there now. Its links would lead nowhere once it's back.
#[test]
fn a_folder_that_is_elsewhere_now_isnt_done_yet() {
    for folder in [".claude/skills", ".claude", ".local/bin", ".config/heel", ".config"] {
        let (w, clone, to) = installed();
        let (path, away) = (w.folder().join(folder), w.folder().join("away"));
        fs::rename(&path, &away).unwrap();
        symlink(w.folder().join("disk"), &path).unwrap();
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_err(), "{said}");
        let why = format!("couldn't look into ~/{folder} for links to Heel: it leads to a folder that isn't there now\n");
        assert!(said.contains(&why) && said.contains("Heel isn't uninstalled yet"), "{said}");
        fs::rename(&away, w.folder().join("disk")).unwrap();
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_ok() && !path.join("heel").is_symlink(), "{said}");
    }
}

/// By its name in XDG_CONFIG_HOME, and not by way of a link. The one in ~/.config is what says then that something is there.
#[test]
fn settings_on_a_disk_that_is_away_arent_done_yet() {
    let (w, clone, mut to) = installed();
    let disk = w.folder().join("disk");
    to.data = disk.join("heel");
    fs::create_dir(&disk).unwrap();
    fs::rename(&to.at_home, &to.data).unwrap();
    symlink(&to.data, &to.at_home).unwrap();
    fs::rename(&disk, w.folder().join("away")).unwrap();
    for _ in 0..2 {
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_err() && said.contains("Heel isn't uninstalled yet"), "{said}");
        let why = "couldn't look into ~/.config/heel for links to Heel: it leads to a folder that isn't there now\n";
        assert!(said.contains(why) && to.at_home.is_symlink(), "{said}");
    }
    fs::rename(w.folder().join("away"), &disk).unwrap();
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok() && !to.at_home.is_symlink() && !to.data.join("dashboard").is_symlink(), "{said}");
    assert!(to.data.join("projects/app.md").exists());
}

/// herdr goes on calling what is in there.
#[test]
fn a_config_it_cant_look_into_isnt_done_yet() {
    use std::os::unix::fs::PermissionsExt;
    let (w, clone, to) = installed();
    let config = crate::ask::herdr::config_path();
    assert!(config.starts_with(w.folder()), "{}", config.display());
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "onboarding = false\n").unwrap();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&config).is_ok() {
        return; // as root, who may do anything
    }
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_err() && said.contains("Heel isn't uninstalled yet"), "{said}");
    assert!(said.contains("/config.toml for Heel's key and look: Permission denied"), "{said}");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok(), "{said}");
}

/// The file itself, or the folder that it's in.
#[test]
fn a_config_that_is_elsewhere_now_isnt_done_yet() {
    for of_folder in [false, true] {
        let (w, clone, to) = installed();
        let config = crate::ask::herdr::config_path();
        assert!(config.starts_with(w.folder()), "{}", config.display());
        let folder = config.parent().unwrap();
        let link = if of_folder { folder } else { &config };
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(w.folder().join("disk"), link).unwrap();
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_err() && said.contains("Heel isn't uninstalled yet"), "{said}");
        let it = if of_folder { folder.display().to_string() } else { "it".to_owned() };
        assert!(said.contains(&format!("/config.toml for Heel's key and look: {it} leads to what isn't there now\n")), "{said}");
        if of_folder {
            fs::create_dir(w.folder().join("disk")).unwrap();
        } else {
            w.write("disk", "onboarding = false\n");
        }
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_ok(), "{said}");
    }
}

#[test]
fn only_our_own_command_goes() {
    let (w, clone, to) = installed();
    let heel = w.folder().join(".local/bin/heel");
    fs::remove_file(&heel).unwrap();
    symlink("../../code/heel/bin/heel", &heel).unwrap();
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok() && said.contains("  - the command heel, its skills for Claude Code,"), "{said}");
    assert!(!heel.is_symlink(), "it leads nowhere now");
    let (w, clone, to) = installed();
    let heel = w.folder().join(".local/bin/heel");
    fs::remove_file(&heel).unwrap();
    fs::write(&heel, "theirs").unwrap();
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    assert!(ended.is_ok() && said.contains("  - Heel's skills for Claude Code,") && !said.contains("the command heel"), "{said}");
    assert!(heel.exists());
}

#[test]
fn links_to_a_heel_that_was_moved_are_named() {
    let (w, clone, to) = installed();
    symlink("/nowhere/skills/mine", w.folder().join(".claude/skills/heel-mine")).unwrap();
    let moved = w.folder().join("code/moved");
    fs::rename(&clone, &moved).unwrap();
    let (ended, said) = takes_away(&moved, &to, &["--yes"]);
    assert!(ended.is_ok(), "{said}");
    let all = "  - links to a Heel that isn't there any more, as one that was moved. You can delete them:\n      \
               ~/.claude/skills/heel\n      ~/.claude/skills/heel-watch\n      ~/.local/bin/heel\n      \
               ~/.config/heel/coordinator.md\n      ~/.config/heel/dashboard\n  - herdr";
    assert!(said.contains(all), "{said}");
}

#[test]
fn only_what_git_makes_is_gits() {
    for its in ["HEAD", "index", "packed-refs", "fsmonitor--daemon.ipc", "sharedindex.0123", "reftable"] {
        assert!(logic::is_gits(its), "{its}");
    }
    for theirs in ["modules", "lfs", "MERGE_HEAD", "rebase-merge", "index.lock", "notes", "config.worktree", "lost-found"] {
        assert!(!logic::is_gits(theirs), "{theirs}");
    }
    assert!(logic::is_untouched("# git ls-files --others\n\n") && !logic::is_untouched("# one\nnotes/\n"));
    let of_a_clone = "core.bare\nremote.origin.url\nremote.origin.fetch\nbranch.main.remote\nbranch.main.merge\n";
    assert!(logic::is_of_a_clone(of_a_clone));
    for theirs in ["remote.mine.url", "alias.st", "branch.idea.remote", "include.path"] {
        assert!(!logic::is_of_a_clone(&format!("{of_a_clone}{theirs}\n")), "{theirs}");
    }
}

#[test]
fn what_failed_with_herdrs_config_is_a_sentence_of_its_own() {
    let why = "couldn't write /c: No space left. It's as it was before, and there is a copy of that in /c.before-heel";
    assert_eq!(view::key_stays(why), format!("heel: {why}.\nSo the key isn't taken out of herdr's config: do that by hand"));
}

fn left<'a>(itself: &'a Itself<'a>, in_herdr: &'a [String]) -> view::Left<'a> {
    let (settings, clone) = ("~/.config/heel", "~/heel");
    view::Left {
        settings,
        state: None,
        clone,
        itself,
        in_herdr,
        without_welcome: None,
        copies: &[],
        is_out: true,
        kept: &[],
        lost: &[],
    }
}

#[test]
fn what_is_left_is_named() {
    let done = |itself: Itself, finishes| view::done(&left(&itself, &[]), finishes);
    assert!(done(Itself::Gone, None).starts_with("Heel is uninstalled. Still there:\n  - your settings"));
    let said = done(Itself::Waits, Some("/h/heel/bin/heel uninstall"));
    assert!(said.starts_with("Heel isn't uninstalled yet: "), "{said}");
    assert!(said.contains(":\n  /h/heel/bin/heel uninstall\nStill there:\n  - your settings"), "{said}");
    assert!(said.contains("\n  - Heel itself, in ~/heel, to finish this with\n  - herdr"), "{said}");
    let said = done(Itself::Rest("~/heel.old.1-0".to_owned()), Some("/h/heel/bin/heel uninstall"));
    assert!(said.starts_with("Heel is uninstalled, but a rest of it couldn't be taken away. Still there:\n"), "{said}");
    assert!(said.contains("\n  - a rest of Heel itself, which you can delete: ~/heel.old.1-0\n"), "{said}");
    let (state, config) = ("~/.local/state/heel".to_owned(), "~/config.toml".to_owned());
    let copies = ["~/config.toml.before-heel".to_owned(), "~/config.toml.before-heel.2".to_owned()];
    let (itself, in_herdr) = (Itself::Gone, [view::KEY.to_owned()]);
    let all = view::Left { state: Some(&state), without_welcome: Some(&config), copies: &copies, ..left(&itself, &in_herdr) };
    let lines = [
        "  - your settings, rules and lists: ~/.config/heel",
        "  - what Heel remembers of your projects: ~/.local/state/heel",
        "  - the key in herdr's config: see above",
        "  - \"onboarding = false\" in ~/config.toml: herdr's welcome screen stays off",
        "  - herdr's config as it was before each change of Heel's. You can delete them:",
        "      ~/config.toml.before-heel",
        "      ~/config.toml.before-heel.2",
        "  - herdr, Claude Code and the other tools, ",
    ];
    let said = view::done(&all, None);
    assert!(said.contains(&format!("Still there:\n{}", lines.join("\n"))), "{said}");
    // Who has something to take out of it by hand may need one.
    let said = view::done(&view::Left { is_out: false, ..all }, None);
    assert!(
        said.contains(&format!("  - herdr's config as it was before each change of Heel's:\n      {}\n", copies[0])),
        "{said}"
    );
}

/// An XDG_STATE_HOME that isn't the one of the install may be set by now.
#[test]
fn what_heel_remembers_is_where_its_link_leads() {
    let (w, _, to) = installed();
    let at = |name: &str| w.folder().join(name);
    let (link, state) = (at(".config/heel/state"), || super::data::state(&to));
    assert_eq!(state(), None);
    for folder in ["state", "other/heel", ".config/heel/its"] {
        fs::create_dir_all(at(folder)).unwrap();
    }
    assert_eq!(state(), Some(at("state")), "an install that was stopped");
    for (leads, folder) in [
        (at("other/heel"), Some(at("other/heel"))),
        (PathBuf::from("../../other/heel"), Some(at("other/heel").canonicalize().unwrap())),
        (at(".config/heel/its"), None), // with the settings
        (at("nowhere"), Some(at("state"))),
    ] {
        symlink(&leads, &link).unwrap();
        assert_eq!(state(), folder, "{}", leads.display());
        fs::remove_file(&link).unwrap();
    }
    fs::create_dir(&link).unwrap();
    assert_eq!(state(), None, "with the settings");
}

/// herdr's own default config names the line too, and anyone may have it somewhere.
#[test]
fn only_the_line_that_get_sh_writes_is_named() {
    let (_w, clone, to) = installed();
    let config = crate::ask::herdr::config_path();
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let line = "herdr's welcome screen stays off";
    for (text, is_named) in [
        ("onboarding = false\n\n[ui]\n", true),
        ("# mine\nonboarding = false\n", false),
        ("onboarding = true\n", false),
        ("[mine]\nonboarding = false\n", false),
        ("", false),
    ] {
        fs::write(&config, text).unwrap();
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_ok() && said.contains(line) == is_named, "{text}: {said}");
    }
}

/// The user may have taken a part of it out. The copies are needless only once none of it is left.
#[test]
fn each_part_of_the_look_that_stays_is_named() {
    let (_w, clone, to) = installed();
    let config = crate::ask::herdr::config_path();
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let copy = config.with_file_name("config.toml.before-heel");
    let uninstalls = |text: &str| {
        fs::write(&config, text).unwrap();
        let (ended, said) = takes_away(&clone, &to, &["--yes"]);
        assert!(ended.is_ok() && fs::read_to_string(&config).unwrap() == text, "{said}");
        said
    };
    let look = "# Heel: names only, and under a lead what it waits on you for, while the report runs.\n[ui.sidebar.agents]\nrow_gap = 1\nrows = [\n  [\"$working\"],\n]\n\n[ui]\nsidebar_width = 32\n\
                tab_bar_right = [{ type = \"command\", command = \"~/.local/bin/heel bar\", interval_seconds = 5, timeout_seconds = 4 }]\n\n[theme.custom]\npanel_bg = \"reset\"\n";
    let without = |parts: &[&str]| -> String {
        look.lines().filter(|line| !parts.iter().any(|part| line.contains(part))).map(|line| format!("{line}\n")).collect()
    };
    let (range, bar) = ("the lines from \"# Heel: names only\" to \"panel_bg\"", "herdr goes on running \"heel bar\" for it");
    fs::write(&copy, "").unwrap();
    for (text, names, runs) in [
        (look.to_owned(), vec![range], true),
        (without(&["heel bar"]), vec![range], false),
        (look.replace("[ui]\n", "[ui]\nconfirm_close = false\n"), vec!["your own, ", "report runs.\n  row_gap = 1\n"], true),
        // One more item in Heel's bar, which has to be in the same line.
        (look.replace("4 }]", "4 }, { command = \"date\" }]"), vec!["your own, ", "{ command = \"date\" }]\n"], true),
        (
            without(&["names only", "heel bar"]),
            vec!["  row_gap = 1\n  [\"$working\"],\n  sidebar_width = 32\n  panel_bg = \"reset\"\n"],
            false,
        ),
        (without(&["names only", "working", "gap", "width", "panel"]), vec!["  tab_bar_right = [{ type"], true),
        ("tab_bar_right = [{ command = 'heel bar' }]\n".to_owned(), vec!["  tab_bar_right = [{ command"], true),
        (without(&["names only", "working", "gap", "heel bar", "panel"]), vec!["empty:\n  sidebar_width = 32\n"], false),
    ] {
        let said = uninstalls(&text);
        assert!(names.iter().all(|name| said.contains(name)) && said.contains(bar) == runs, "{text}: {said}");
        assert!(said.contains("  - Heel's look in herdr's config, or a part of it: see above\n"), "{text}: {said}");
        assert!(!said.contains("confirm_close"), "{said}");
        assert!(said.contains(".before-heel\n") && !said.contains("You can delete them"), "{text}: {said}");
    }
    // Empty tables do nothing, and a width of another number is the user's.
    for text in ["", "[ui]\nsidebar_width = 40\n\n[ui.sidebar.agents]\nrows = [\n]\n", "# \"$working\"\n"] {
        let said = uninstalls(text);
        assert!(said.contains("You can delete them") && !said.contains("look"), "{text}: {said}");
    }
    // So is one that was there when Heel came, as with someone who only has its key.
    let own = "[ui]\nsidebar_width = 32\n";
    fs::write(&copy, own).unwrap();
    for text in [own.to_owned(), format!("{own}\n{}\n", look.lines().next_back().unwrap())] {
        let said = uninstalls(&text);
        assert!(!said.contains("  sidebar_width"), "{text}: {said}");
        assert_eq!(said.contains("You can delete them"), text == own, "{text}: {said}");
        assert_eq!(said.contains("empty:\n  panel_bg = \"reset\"\n"), text != own, "{text}: {said}");
    }
    // And where Heel has changed nothing.
    fs::remove_file(&copy).unwrap();
    assert!(!uninstalls("[ui]\nsidebar_width = 32\n").contains("look"));
}

/// They are beside the config, whatever that is called, and that may be a folder that nobody can look into.
#[test]
fn copies_of_herdrs_config_are_named_or_why_not() {
    use std::os::unix::fs::PermissionsExt;
    let (w, clone, to) = installed();
    let config = crate::ask::herdr::config_path();
    let folder = config.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    let ours = [".before-co-herdr", ".before-co-herdr.20261201-090500", ".before-heel", ".before-heel.20270101-090500-2"];
    let theirs = ["-mine", ".mine", ".2", ".20270101", ".20270101-090500-", ".20270101-090500-old"]
        .map(|more| format!(".before-heel{more}"));
    for name in ours.iter().copied().chain(theirs.iter().map(String::as_str)).chain(["", ".mine"]) {
        fs::write(folder.join(format!("config.toml{name}")), "").unwrap();
    }
    fs::write(folder.join("other.before-heel"), "").unwrap();
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    let at = to.short(&config);
    let all = format!("You can delete them:\n      {at}{}\n  - ", ours.join(&format!("\n      {at}")));
    assert!(ended.is_ok() && said.contains(&all), "{said}");
    let hidden = w.folder().join(".herdr.toml");
    fs::write(w.folder().join(".herdr.toml.before-heel"), "").unwrap();
    assert_eq!(crate::system::all_kept(&hidden).unwrap(), [w.folder().join(".herdr.toml.before-heel")]);
    fs::set_permissions(folder, fs::Permissions::from_mode(0o300)).unwrap();
    let is_root = fs::read_dir(folder).is_ok(); // who may do anything
    let (ended, said) = takes_away(&clone, &to, &["--yes"]);
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    let why = format!("heel: couldn't look for copies of {at}, named {at}.before-heel: Permission denied");
    assert!(is_root || ended.is_ok() && said.contains(&why), "{said}");
}

#[test]
fn it_says_why_the_clone_stays() {
    let there = view::There { plugin: true, key: true, look: false, command: true };
    let said = view::takes_away(&there, "~/heel", None);
    let all =
        "This takes away:\n  - the plugin in herdr\n  - the key in herdr's config\n  - the command heel, its skills for Claude \
               Code, and its other links\n  - Heel itself, in ~/heel\nYour settings stay";
    assert!(said.starts_with(all), "{said}");
    let file = Theirs::Files(Some("notes".to_owned()));
    let stays =
        "\n  - Heel itself, in ~/heel, as it may have files of yours in it, such as notes. Once that has changed, this takes it \
                 away: /h/heel/bin/heel uninstall\n  - herdr";
    let said = view::done(&left(&Itself::Stays(&file, "/h/heel/bin/heel uninstall".to_owned()), &[]), None);
    assert!(said.contains(stays), "{said}");
}
