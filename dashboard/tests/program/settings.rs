//! `heel settings.sh …`, as skills/heel-settings/settings.sh calls it: what its process, its folder and its output have to do with it. All else about settings is in src/settings/tests/.

use crate::home::{runs, soon, Home, Said};
use std::fs;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub fn settings(home: &Home, words: &[&str]) -> Command {
    home.heel(&[&["settings.sh"], words].concat())
}

#[track_caller]
fn passes(home: &Home, words: &[&str]) -> Said {
    let said = home.ends(&mut settings(home, words));
    assert_eq!(said.status, Some(0), "{words:?}: {said:?}");
    said
}

#[track_caller]
fn fails(home: &Home, status: i32, words: &[&str]) -> Said {
    let said = home.ends(&mut settings(home, words));
    assert_eq!(said.status, Some(status), "{words:?}: {said:?}");
    said
}

/// A Mac has no such names.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_whose_name_is_no_utf_8_has_settings_too() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let home = Home::new();
    let config = home.path("").join(OsStr::from_bytes(b"caf\xe9"));
    fs::create_dir_all(config.join("heel/projects")).unwrap();
    fs::write(config.join("heel/projects/app.md"), "# app\n\n- Merge: me\n").unwrap();
    let said = home.ends(settings(&home, &["get", "Merge"]).env("XDG_CONFIG_HOME", &config));
    assert_eq!((said.out.as_str(), said.status), ("me", Some(0)), "{said:?}");
    let said = home.ends(settings(&home, &["set", "Merge", "you"]).env("XDG_CONFIG_HOME", &config));
    assert_eq!(said.status, Some(0), "{said:?}");
    assert!(fs::read_to_string(config.join("heel/projects/app.md")).unwrap().contains("- Merge: you\n"));
}

const OWN: &str = "home/.config/heel/projects/app.md";

/// On its way, no \n may become a line break and no \t a tab.
#[test]
fn a_value_keeps_its_backslashes() {
    let home = Home::new();
    let value = r#"grep "\bfoo\n\t\\" C:\new\table & done"#;
    for value in [value.to_owned(), format!("{value} again")] {
        passes(&home, &["set", "Setup", &value]);
        assert_eq!(passes(&home, &["get", "Setup"]).out, value);
    }
    let notes = home.text_of("home/.config/heel/projects/notes/app.md");
    assert_eq!(notes.lines().filter(|line| line.starts_with("- ")).count(), 1);
}

/// What it says of them is checked in agents/claude.rs.
#[test]
fn claude_itself_is_asked() {
    let home = Home::new();
    home.write("fake/effort-set", "low\n");
    passes(&home, &["set", "Lead model", "opus xhigh"])
        .has("would run at the effort low, not xhigh")
        .has("CLAUDE_CODE_EFFORT_LEVEL");
    fs::remove_file(home.path("fake/effort-set")).unwrap();
    fails(&home, 1, &["set", "Lead effort", "hihg"]).has("Claude Code has no effort hihg, only low, medium, high, xhigh, max");
    assert_eq!(passes(&home, &["now", "Lead", "sonnet"]).out, "sonnet\tmedium");
    fails(&home, 2, &["now", "Review"]);
    fails(&home, 2, &["now"]);
}

/// It runs apart from the settings, so that a time limit can end all of it. It doesn't outlive them all the same.
#[test]
fn what_ends_the_settings_ends_the_agent_they_ask() {
    let home = Home::new();
    let asked = home.path("asked");
    let script = format!("#!/bin/sh\nsleep 300 &\necho \"$!\" >\"{0}.new\"; mv \"{0}.new\" \"{0}\"\nwait\n", asked.display());
    home.has_command("claude", &script);
    let mut it = settings(&home, &["set", "Lead model", "opus"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let agent: i32 = soon("asked", || fs::read_to_string(&asked).ok()).trim().parse().unwrap();
    assert!(runs(agent));
    // SAFETY: it's the one that was started above, and nobody has waited for it yet.
    assert_eq!(unsafe { libc::kill(it.id().try_into().unwrap(), libc::SIGTERM) }, 0);
    assert_eq!(it.wait().unwrap().signal(), Some(libc::SIGTERM));
    let end = Instant::now() + Duration::from_secs(20);
    while runs(agent) && Instant::now() < end {
        sleep(Duration::from_millis(20));
    }
    if runs(agent) {
        // SAFETY: the made-up agent said that it started this one, and it's still there.
        unsafe { libc::kill(agent, libc::SIGKILL) };
        panic!("the agent goes on without them");
    }
}

#[test]
fn several_at_once_lose_nothing() {
    let home = Home::new();
    home.write(OWN, "# app\n\n- Review: skim\n- Setup: npm ci\n\n## Next up\n\n- one\n- two\n");
    let ideas: Vec<String> = (1..=8).map(|number| format!("idea {number}")).collect();
    let mut calls: Vec<Vec<&str>> = ideas.iter().map(|idea| vec!["next", "add", idea]).collect();
    calls.push(vec!["set", "PRs", "stacked"]);
    let all: Vec<_> = calls.iter().map(|call| settings(&home, call).stdout(Stdio::null()).spawn().unwrap()).collect();
    for mut one in all {
        assert!(one.wait().unwrap().success());
    }
    assert_eq!(passes(&home, &["next"]).out.lines().count(), 10);
    assert_eq!([passes(&home, &["get", "PRs"]).out, passes(&home, &["get", "Review"]).out], ["stacked", "skim"]);
    assert_eq!(home.text_of("home/.config/heel/projects/notes/app.md").matches("npm ci").count(), 1);
}

#[test]
fn a_worktree_shares_its_repos_settings() {
    let home = Home::new();
    passes(&home, &["set", "Merge", "me"]);
    home.goes_to("code/app/below");
    assert_eq!(passes(&home, &["get", "Merge"]).out, "me");
    home.git(&format!("worktree add -q -b feat/x {}", home.path("worktrees/feat-x").display()));
    home.goes_to("worktrees/feat-x");
    assert_eq!(passes(&home, &["get", "Merge"]).out, "me");
    // By that folder's name it would be another project, without any settings.
    home.has_command("git", "#!/bin/sh\nkill -9 $$\n");
    let said = fails(&home, 1, &["get", "Merge"]);
    assert_eq!(said.out, "");
    assert_eq!(said.words, "settings.sh: git was stopped before it said which project this is, so nothing was done");
}

#[test]
fn wrong_calls_print_the_usage() {
    let home = Home::new();
    for call in [&[][..], &["get"], &["set", "Review"], &["set", "Bad:Key", "x"], &["remove"], &["--shared", "next"]] {
        fails(&home, 2, call);
    }
    for call in [&["--shared", "show"][..], &["next", "add"], &["next", "remove", "x"], &["--nonsense"]] {
        fails(&home, 2, call).has("settings.sh remove <Key>").has("settings.sh next remove <n>");
    }
    fails(&home, 1, &["next", "remove", "1"]);
}

/// Nothing at all with exit 0 would be taken for "not set". A file that may not grow is as good as a full disk.
#[test]
fn an_answer_that_cannot_be_written_is_no_answer() {
    let home = Home::new();
    passes(&home, &["set", "Review", "thorough"]);
    let mut full = settings(&home, &["get", "Review"]);
    full.stdout(fs::File::create(home.path("said")).unwrap());
    let may_not_grow = || {
        let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        // SAFETY: both are allowed between fork and exec.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            libc::setrlimit(libc::RLIMIT_FSIZE, &none);
        }
        Ok(())
    };
    // SAFETY: as above, and it does nothing else.
    unsafe { full.pre_exec(may_not_grow) };
    let end = full.stderr(Stdio::piped()).output().unwrap();
    assert_eq!(end.status.code(), Some(1));
    let words = String::from_utf8_lossy(&end.stderr);
    assert!(words.contains("settings.sh: not all that it has to say could be written"), "{words}");
    assert_eq!(home.text_of("said"), "");
    // Who stops reading has what they wanted.
    let mut shown = settings(&home, &["show"]).stdout(Stdio::piped()).spawn().unwrap();
    drop(shown.stdout.take());
    assert_eq!(shown.wait().unwrap().code(), Some(0));
}

/// A folder without a repository is a project once it has settings, or if it's said.
#[test]
fn a_folder_without_a_repository_is_a_project_once_it_has_settings() {
    let home = Home::new();
    home.goes_to("desk");
    passes(&home, &["table"]).lacks("project\t");
    passes(&home, &["--here", "table"]).has("project\tdesk");
    assert!(!home.path("home/.config/heel").exists(), "looking made files");
    // Until then it has those of all projects.
    passes(&home, &["--shared", "set", "Review", "none"]);
    let review = |said: &Said| {
        let line = said.out.lines().find(|line| line.starts_with("setting\tReview\t")).unwrap().to_owned();
        line.split('\t').skip(4).take(2).map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(review(passes(&home, &["table"]).lacks("project\t")), ["", "none"]);
    assert!(!home.path("home/.config/heel/projects").exists(), "it made a project of it");
    passes(&home, &["--shared", "set", "Review", "thorough"]);
    passes(&home, &["--shared", "add", "English only"]);
    passes(&home, &["show", "--terminal"])
        .has("Settings of all your projects")
        .has("set in each project")
        .has("thorough: a full code review")
        .has("- English only");
    let wide = passes(&home, &["show", "--terminal"]).out.lines().map(|line| line.chars().count()).max();
    assert!(wide <= Some(80), "it's over 80 columns");
    passes(&home, &["--here", "pick", "Merge", "the coordinator"]);
    passes(&home, &["table"]).has("project\tdesk");
    assert_eq!(passes(&home, &["get", "Merge"]).out, "me");
    passes(&home, &["show", "--terminal"]).has("Settings of desk").has("the coordinator: it merges by itself");
}

/// There the item was in projects/notes/.md, and nobody saw it again.
#[test]
fn in_no_project_next_up_is_refused() {
    let home = Home::new();
    home.goes_to("gone");
    let gone = |words: &[&str]| {
        let mut call = settings(&home, words);
        let folder = home.path("gone");
        fs::create_dir_all(&folder).unwrap();
        let path = std::ffi::CString::new(folder.to_str().unwrap()).unwrap();
        // SAFETY: it only removes that empty folder, which it's in by then, between fork and exec.
        unsafe {
            call.pre_exec(move || if libc::rmdir(path.as_ptr()) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) })
        };
        home.ends(&mut call)
    };
    let said = gone(&["next", "add", "an idea"]);
    assert_eq!(said.status, Some(1));
    said.has("no project was found, as this folder is gone").has("So nothing was changed");
    assert_eq!(gone(&["--project", "app", "next", "add", "an idea"]).status, Some(0));
    home.goes_to("/");
    fails(&home, 1, &["next", "add", "another"]).has("settings.sh --project <name>");
    fails(&home, 1, &["next"]).has("So its \"Next up\" isn't known").lacks("nothing next up");
    let said = passes(&home, &["get", "Review"]);
    assert_eq!(said.out, "skim");
    said.has("settings.sh: no project was found");
    for name in ["notes/.md", ".md"] {
        assert!(!home.path(&format!("home/.config/heel/projects/{name}")).exists(), "it's in a file without a name");
    }
}
