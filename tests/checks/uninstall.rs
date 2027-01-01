//! `heel uninstall`: takes away what the installer put there, and nothing of the user's.

use crate::check::{root, Check, Words};
use crate::heel::{link, links, names, program};
use std::fs;
use std::ops::Deref;
use std::os::unix::fs::PermissionsExt as _;

/// This checkout as a clone in a home, linked in, with the plugin. Its origin is `source`, which has it as v0.1.0.
struct Heel {
    check: Check,
    clone: String,
    /// The command in that home.
    heel: String,
}

impl Deref for Heel {
    type Target = Check;
    fn deref(&self) -> &Check {
        &self.check
    }
}

/// Where the installer puts it.
fn installed() -> Heel {
    installed_in(Check::new())
}

fn installed_in(check: Check) -> Heel {
    let clone = check.in_home(".local/share/heel");
    installed_at(check, clone)
}

fn installed_at(check: Check, clone: String) -> Heel {
    check.has_only(&["git", "jq", "curl"]);
    check.set("HERDR_CONFIG_PATH", check.in_home(".config/herdr/config.toml"));
    check.write(check.in_home(".config/herdr/config.toml"), "onboarding = false\n");
    check.has_herdrs_skill();
    let source = check.copies("source");
    for words in ["init -q", "symbolic-ref HEAD refs/heads/main", "add -A", "commit -q -m Heel", "tag v0.1.0"] {
        check.git("source", words);
    }
    check.git("", ["clone", "-q", &source, &clone]);
    let heel = check.in_home(".local/bin/heel");
    let heel = Heel { check, clone, heel };
    heel.puts_program_in(&heel.clone);
    heel.installs();
    assert!(!link(&heel.heel).is_empty() && !link(heel.skill()).is_empty(), "it isn't installed: {}", heel.out());
    heel.fake("plugins", "heel");
    heel.write(heel.in_home(".config/heel/projects/app.md"), "- Review: thorough\n");
    heel
}

const ITS_PLACE: &str = "Heel itself, in ~/.local/share/heel";
const FILES: &str = "it may have files of yours in it, such as";
const COMMITS: &str = "it may have a commit, a branch or a tag that GitHub doesn't have";

impl Heel {
    fn puts_program_in(&self, clone: &str) {
        let name = program().rsplit('/').next().unwrap();
        fs::create_dir_all(format!("{clone}/dashboard/bin")).unwrap();
        fs::copy(program(), format!("{clone}/dashboard/bin/{name}")).unwrap();
    }

    fn installs(&self) {
        self.passes([&format!("{}/install.sh", self.clone), "--main"]);
    }

    /// By the command in the home.
    #[track_caller]
    fn uninstalls(&self, status: i32) {
        self.exits(status, [&self.heel, "uninstall", "--yes"]);
    }

    /// By the clone's own one, as it says to, once the other is gone.
    #[track_caller]
    fn finishes(&self) {
        self.passes([&format!("{}/bin/heel", self.clone), "uninstall", "--yes"]);
        self.is_gone(&self.clone);
    }

    /// In a terminal, where it asks. What is typed there, once a text is there or a command has passed.
    #[track_caller]
    fn asks_first(&self, status: i32, steps: &[&str]) {
        self.exits(status, &[&[self.stand_in(), "terminal"], steps, &["--", &self.heel, "uninstall"]].concat()[..]);
    }

    fn in_git(&self, words: impl Words) -> String {
        self.git(&self.clone, words)
    }

    /// The path of something in the clone.
    fn its(&self, name: &str) -> String {
        format!("{}/{name}", self.clone)
    }

    fn herdrs_config(&self) -> String {
        self.text(self.var("HERDR_CONFIG_PATH"))
    }

    /// One of the links that an install makes.
    fn skill(&self) -> String {
        self.in_home(".claude/skills/heel")
    }

    fn has_an_agent(&self, name: &str, status: &str) {
        let (pane, folder) = (format!("w-{name}"), self.repo.display());
        let words =
            format!(r#""workspace_id":"{pane}","pane_id":"{pane}","name":"{name}","agent_status":"{status}","cwd":"{folder}""#);
        self.fake("agents", &format!("{{{words}}}"));
    }

    /// From now on that command does this first, where its words are like that: a case of bash.
    fn first(&self, command: &str, case: &str) {
        let its = self.tells(["bash", "-c", "type -P \"$1\"", "_", command]);
        self.tool(command, &format!("#!/bin/bash\ncase \"$*\" in\n{case}\nesac\nexec '{its}' \"$@\"\n"));
        let path = self.var("PATH");
        if !path.starts_with(&self.at("bin:")) {
            self.set("PATH", format!("{}:{path}", self.at("bin")));
        }
    }

    /// That one is as before again.
    fn no_more(&self, command: &str) {
        fs::remove_file(self.at(&format!("bin/{command}"))).unwrap();
    }

    fn links_into_it(&self) -> String {
        self.tells(["find", &self.in_home(""), "-type", "l", "-lname", &self.its("*")])
    }

    #[track_caller]
    fn is_all_there(&self) {
        assert!(!link(&self.heel).is_empty() && self.has_file(self.its("get.sh")), "it took something away");
        assert_eq!(self.text("fake/plugins"), "heel\n");
    }

    /// It has done the rest, and nothing is lost of what the user has in the clone.
    #[track_caller]
    fn keeps_the_note(&self) {
        assert_eq!(self.text(self.its("notes")), "mine\n");
        self.is_gone(&self.heel);
    }

    /// The clone is whole, and it says with which command that goes on. Once nothing is in its way, that does the rest.
    #[track_caller]
    fn is_unfinished(&self, in_the_way: &str) {
        self.has_all(&["Heel isn't uninstalled yet", &format!("  {} uninstall", self.its("bin/heel"))]);
        self.has(&format!("  - {ITS_PLACE}, to finish this with"));
        self.lacks("Heel is uninstalled");
        assert!(self.has_file(self.its("get.sh")) && self.has_file(self.its(".git/HEAD")), "the clone isn't whole");
        assert_eq!(names(self.in_home(".local/share")), ["heel"]);
        may(0o700, in_the_way);
        self.finishes();
        self.has("Heel is uninstalled. Still there:");
        assert_eq!(self.links_into_it(), "");
    }

    /// The clone stays for that reason, and it says so. All else goes.
    #[track_caller]
    fn stays(&self, why: &str) {
        self.uninstalls(0);
        self.has(&format!("Heel itself stays in ~/.local/share/heel, as {why}"));
        self.has(&format!("  - {ITS_PLACE}, as {why}"));
        assert!(self.has_file(self.its("get.sh")), "the clone is gone");
    }

    /// Something of the user's in the clone.
    #[track_caller]
    fn stays_for(&self, file: &str) {
        self.stays(&format!("{FILES} {file}"));
    }

    /// One commit more, which is nowhere else.
    fn commits(&self) {
        self.in_git("commit -q --allow-empty -m mine");
    }

    /// A commit in a pack of its own, and HEAD at the release, so that git needs neither. The pack's path, without an ending.
    fn has_a_pack(&self) -> String {
        self.commits();
        self.in_git("tag mine");
        let packs = r#"git rev-list --objects origin/main..mine | git pack-objects -q "$1""#;
        self.cd(&self.clone);
        let pack = self.its(".git/objects/pack/pack");
        let name = self.tells(["bash", "-c", packs, "_", &pack]);
        for words in ["prune-packed", "checkout -q --detach v0.1.0", "tag -d mine", "branch -q -f main origin/main"] {
            self.in_git(words);
        }
        format!("{pack}-{name}")
    }
}

#[track_caller]
fn may(mode: u32, file: &str) {
    fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
}

// --- What goes, and what stays ---

#[test]
fn all_of_it_goes_and_the_settings_stay() {
    let h = installed();
    // The program's name until December 2026, notes of dashboard/fetch.sh and install.sh, and a download and an update that were stopped.
    let bin = ["heel-panes-0123456789ab", "failed", "unused", "new.Ab12Cd/heel-macos-arm64"];
    let next = ["next.123-0/version.tar", "next.123-0/agents/mod.rs"];
    bin.iter().chain(&next).for_each(|name| h.write(h.its(&format!("dashboard/bin/{name}")), ""));
    h.passes([&h.heel, "key", "--write"]);
    h.passes([&h.heel, "sidebar", "--write"]);
    let mine = h.in_home(".claude/skills/mine/SKILL.md");
    h.write(&mine, "mine\n");
    links(h.at("source/skills/heel"), h.in_home(".claude/skills/other"));
    h.uninstalls(0);
    h.has_all(&["the plugin in herdr", "the key in herdr's config", "Heel's look"]);
    // What stays is named. Here get.sh made herdr's config.
    h.has_all(&["your settings, rules and lists: ~/.config/heel", "of your projects: ~/.local/state/heel"]);
    h.has(r#""onboarding = false" in ~/.config/herdr/config.toml"#);
    let copies = names(h.in_home(".config/herdr")).into_iter().filter(|name| name != "config.toml");
    let copies: String = copies.map(|name| format!("\n      ~/.config/herdr/{name}")).collect();
    assert!(copies.matches(".before-heel").count() > 1, "there are no copies:{copies}");
    h.has(&format!("You can delete them:{copies}\n"));
    assert_eq!(h.links_into_it(), "");
    h.is_gone(&h.clone);
    assert_eq!(h.herdrs_config(), "onboarding = false\n");
    assert_eq!(h.text("fake/plugins"), "");
    assert_eq!(h.text(h.in_home(".config/heel/projects/app.md")), "- Review: thorough\n");
    assert!(h.has_file(mine) && h.has_file(h.in_home(".claude/skills/other")), "it took something of the user's");
}

/// By a name alone it's the one in the folder that heel runs in.
#[test]
fn copies_of_a_config_by_a_name_of_its_own_are_named() {
    let h = installed();
    h.cd(h.home());
    h.set("HERDR_CONFIG_PATH", ".herdr.toml");
    h.write(h.in_home(".herdr.toml"), "[ui]\n");
    h.passes([&h.heel, "key", "--write"]);
    h.uninstalls(0);
    let copies: Vec<_> = names(h.home()).into_iter().filter(|name| name.contains(".before-heel")).collect();
    assert_eq!(copies.len(), 2, "one for the key, and one for taking it out");
    h.has(&format!("You can delete them:\n      {}\n", copies.join("\n      ")));
}

/// As one that the user has changed: it's never guessed where that ends. herdr would go on calling a command that is gone. What it says to
/// take out by hand is all of it, and nothing of the user's.
#[test]
fn a_look_that_cant_be_taken_out_is_said_so() {
    let h = installed();
    h.passes([&h.heel, "key", "--write"]);
    h.passes([&h.heel, "sidebar", "--write"]);
    let with_mine = |line: &str| format!("{line}\n{}", if line == "[ui]" { "confirm_close = false\n" } else { "" });
    h.write(h.var("HERDR_CONFIG_PATH"), h.herdrs_config().lines().map(with_mine).collect::<String>());
    h.uninstalls(0);
    h.has_all(&["Heel's look, or a part of it, is still in ~/.config/herdr/config.toml", "Heel is uninstalled"]);
    h.has("herdr's config as it was before each change of Heel's:\n");
    let said = h.out();
    let named: Vec<&str> = said.lines().skip_while(|line| !line.contains("Take these lines out by hand")).skip(1).collect();
    let named: Vec<&str> = named.into_iter().map_while(|line| line.strip_prefix("  ")).collect();
    let config = h.herdrs_config();
    assert!(config.contains("confirm_close") && config.contains("heel bar"), "it's gone");
    assert!(!config.contains("coordinator") && !config.contains("heel.open"), "the key is still there");
    let rest: Vec<&str> = config.lines().filter(|line| !line.is_empty() && !named.contains(&line.trim())).collect();
    let empty =
        ["[ui.sidebar.spaces]", "[ui.sidebar.agents]", "rows = [", "]", "[ui]", "confirm_close = false", "[theme.custom]"];
    assert_eq!(rest, [&["onboarding = false"], &empty[..]].concat());
}

/// Heel finds its look by the comment at its beginning, and the copies are still good for something while the rest is there.
#[test]
fn a_look_without_its_first_line_is_named_too() {
    let h = installed();
    h.passes([&h.heel, "sidebar", "--write"]);
    let config = h.herdrs_config().lines().filter(|line| !line.starts_with("# Heel: names only")).collect::<Vec<_>>().join("\n");
    h.write(h.var("HERDR_CONFIG_PATH"), config + "\n");
    h.uninstalls(0);
    h.has_all(&["Heel's look, or a part of it, is still in ~/.config/herdr/config.toml", "Heel is uninstalled"]);
    h.has("herdr's config as it was before each change of Heel's:\n");
    assert!(h.herdrs_config().contains("heel bar"), "it's gone");
}

/// Nothing calls Heel any more then, but the rest of it is still Heel's.
#[test]
fn a_look_without_its_bar_is_named_too() {
    let h = installed();
    h.passes([&h.heel, "sidebar", "--write"]);
    h.passes([&h.heel, "key", "--write"]);
    let config = h.herdrs_config().lines().filter(|line| !line.starts_with("tab_bar_right")).collect::<Vec<_>>().join("\n");
    h.write(h.var("HERDR_CONFIG_PATH"), config + "\n");
    h.uninstalls(0);
    h.has_all(&["is still in ~/.config/herdr/config.toml. Take it out by hand", "Heel is uninstalled"]);
    h.has(r##"the lines from "# Heel: names only" to "panel_bg""##);
    h.has("herdr's config as it was before each change of Heel's:\n");
    assert!(h.herdrs_config().contains("# Heel: names only") && !h.herdrs_config().contains("heel.open"));
}

/// This version's own can't be had then, and it isn't needed: any that knows how will do.
#[test]
fn without_its_program_it_takes_mains_newest() {
    let h = installed();
    let key = program().rsplit('-').next().unwrap();
    h.passes([&h.heel, "sidebar", "--write"]);
    h.adds(&h.its("dashboard/src/main.rs"), "// changed");
    h.in_git("commit -q -a -m change");
    h.in_git("push -q origin HEAD:refs/heads/changed");
    fs::rename(h.its(&format!("dashboard/bin/heel-{key}")), h.at("its-program")).unwrap();
    h.set("HEEL_PANES_URL", format!("file://{}", h.at("nowhere")));
    h.uninstalls(1);
    h.has("missing  Heel's program, which heel uninstall --yes needs");
    h.is_all_there();
    assert!(h.herdrs_config().contains("heel bar"), "it took the look out");
    h.publishes(&root().to_string_lossy());
    h.write("panes/panes-newest/key", format!("{key}\n"));
    h.uninstalls(0);
    h.has("Heel is uninstalled");
    h.is_gone(&h.heel);
    assert_eq!(h.herdrs_config(), "onboarding = false\n");
}

/// As where /home is a link to /var/home: what is linked has the one name, and what it's compared with the other.
#[test]
fn through_a_home_that_is_a_link_it_finds_them() {
    let c = Check::new();
    fs::rename(c.home(), c.at("real-home")).unwrap();
    links(c.at("real-home"), c.home());
    let h = installed_in(c);
    h.uninstalls(0);
    [&h.heel, &h.skill(), &h.clone].into_iter().for_each(|file| h.is_gone(file));
}

#[test]
fn in_a_home_with_a_space_it_goes_from_inside_too() {
    let c = Check::new();
    c.has_a_new_home("my home");
    let h = installed_in(c);
    h.cd(h.its("docs"));
    h.uninstalls(0);
    h.has("Heel is uninstalled. Still there:");
    [&h.heel, &h.clone].into_iter().for_each(|file| h.is_gone(file));
    assert!(h.has_file(h.in_home(".config/heel/projects")), "the settings are gone");
}

#[test]
fn a_clone_of_the_users_own_stays() {
    let c = Check::new();
    let clone = c.at("mine/heel");
    let h = installed_at(c, clone);
    h.uninstalls(0);
    h.has(&format!("Heel itself, in {}, as you made it yourself", h.clone));
    assert_eq!(h.links_into_it(), "");
    assert!(h.has_file(h.its("get.sh")), "the clone is gone");
}

#[test]
fn from_another_clone_it_names_the_one_in_use() {
    let h = installed();
    let dev = h.at("dev");
    h.git("", ["clone", "-q", &h.at("source"), &dev]);
    h.puts_program_in(&dev);
    h.exits(1, [&format!("{dev}/bin/heel"), "uninstall", "--yes"]);
    let named = format!("the one in ~/.local/share/heel, not this one in {dev}, so nothing was changed.");
    h.has(&format!("{named} To uninstall that one: {} uninstall", h.its("bin/heel")));
    h.is_all_there();
}

// --- When it may ---

#[test]
fn without_a_yes_nothing_changes() {
    let h = installed();
    h.exits(1, [&h.heel, "uninstall"]);
    h.has_all(&["nothing was changed", "heel uninstall --yes"]);
    h.asks_first(1, &["Go ahead? [y/N]", r"\r"]);
    h.has("Nothing was changed.");
    h.is_all_there();
    h.exits(2, [&h.heel, "uninstall", "--nonsense"]);
}

#[test]
fn while_a_coordinator_runs_nothing_changes() {
    let h = installed();
    h.has_an_agent("app-coord", "idle");
    h.has_an_agent("feat-x", "idle");
    h.uninstalls(1);
    h.has("nothing was changed: app-coord.");
    // In another session of herdr too.
    fs::rename(h.at("fake/agents"), h.at("fake/agents-elsewhere")).unwrap();
    h.uninstalls(1);
    h.has("nothing was changed: app-coord.");
    h.is_all_there();
}

#[test]
fn a_name_where_nothing_runs_is_no_coordinator() {
    let h = installed();
    h.has_an_agent("app-general", "unknown");
    h.uninstalls(0);
    h.is_gone(&h.heel);
}

// --- What is in its way ---

#[test]
fn a_link_that_cant_go_keeps_the_clone_to_finish_with() {
    let h = installed();
    if h.is_root() {
        return;
    }
    let skills = h.in_home(".claude/skills");
    may(0o500, &skills);
    h.uninstalls(1);
    h.has("couldn't take away ~/.claude/skills/heel: ");
    h.is_gone(&h.heel);
    assert!(h.has_file(h.skill()), "nothing was in its way");
    h.is_unfinished(&skills);
}

#[test]
fn a_clone_that_cant_go_stays_whole() {
    let h = installed();
    if h.is_root() {
        return;
    }
    let share = h.in_home(".local/share");
    may(0o500, &share);
    h.uninstalls(1);
    h.has("couldn't take away ~/.local/share/heel: ");
    h.is_unfinished(&share);
}

/// A new one can go to its place then.
#[test]
fn a_rest_of_it_is_named_and_not_in_the_way() {
    let h = installed();
    if h.is_root() {
        return;
    }
    may(0o500, &h.its("docs"));
    h.uninstalls(1);
    let rest = names(h.in_home(".local/share"));
    assert!(rest.len() == 1 && rest[0].starts_with("heel.old."), "{rest:?}");
    may(0o700, &h.in_home(&format!(".local/share/{}/docs", rest[0])));
    h.has("Heel is uninstalled, but a rest of it couldn't be taken away");
    h.has(&format!("which you can delete: ~/.local/share/{}", rest[0]));
    [&h.clone, &h.heel, &h.skill()].into_iter().for_each(|file| h.is_gone(file));
}

/// Links that nobody can see, so nobody knows whether all are gone.
#[test]
fn a_folder_of_skills_that_cant_be_read_isnt_done_yet() {
    let h = installed();
    if h.is_root() {
        return;
    }
    let skills = h.in_home(".claude/skills");
    may(0o300, &skills);
    h.uninstalls(1);
    h.has("couldn't look into ~/.claude/skills for links to Heel: ");
    h.is_unfinished(&skills);
}

#[test]
fn stopped_halfway_it_says_how_to_finish() {
    let h = installed();
    h.first("herdr", r#"'plugin uninstall '*) kill -INT "$PPID"; sleep 5 ;;"#);
    // Whoever runs the checks may have told them to ignore Ctrl-C.
    h.exits(130, ["perl", "-e", r#"$SIG{INT} = "DEFAULT"; exec @ARGV"#, &h.heel, "uninstall", "--yes"]);
    let finish = format!("This finishes it: {} uninstall", h.its("bin/heel"));
    h.has(&format!("stopped halfway, so a part of Heel may be gone. {finish}"));
    assert!(h.has_file(&h.heel) && h.has_file(h.its("get.sh")), "it went on");
    h.no_more("herdr");
    h.finishes();
}

// --- What comes while it's at work ---

/// As it can be open for hours.
#[test]
fn what_comes_while_it_asks_counts_too() {
    let h = installed();
    let note = format!("$ echo mine >'{}'", h.its("notes"));
    h.asks_first(0, &["Go ahead? [y/N]", "", &note, r"y\r"]);
    h.has(&format!("  - {ITS_PLACE}, as {FILES} notes"));
    h.keeps_the_note();
    fs::remove_file(h.its("notes")).unwrap();
    h.installs();
    h.has_an_agent("app-coord", "idle");
    let (agents, later) = (h.at("fake/agents"), h.at("agents"));
    fs::rename(&agents, &later).unwrap();
    h.asks_first(1, &["Go ahead? [y/N]", "", &format!("$ cp '{later}' '{agents}'"), r"y\r"]);
    h.has("nothing was changed: app-coord.");
    assert!(h.has_file(&h.heel) && h.has_file(h.its("get.sh")), "it took something away");
}

#[test]
fn what_comes_while_herdr_works_counts_too() {
    let h = installed();
    h.first("herdr", &format!("'plugin uninstall '*) echo mine >'{}' ;;", h.its("notes")));
    h.uninstalls(0);
    let then = format!("Once that has changed, this takes it away: {} uninstall", h.its("bin/heel"));
    h.has(&format!("  - {ITS_PLACE}, as {FILES} notes. {then}"));
    h.keeps_the_note();
    fs::remove_file(h.its("notes")).unwrap();
    h.finishes();
}

/// That can take long, with a bad network.
#[test]
fn what_comes_while_github_is_asked_counts_too() {
    let h = installed();
    h.first("git", &format!("*ls-remote*) echo mine >'{}' ;;", h.its("notes")));
    h.uninstalls(0);
    h.has(&format!("as {FILES} notes"));
    h.keeps_the_note();
}

/// As after an update of macOS, until its tools are there again.
#[test]
fn without_a_git_that_works_it_stays() {
    let h = installed();
    h.first("git", "*rev-parse*) echo 'xcrun: error: invalid active developer path' >&2; exit 1 ;;");
    h.uninstalls(0);
    let why = "as git doesn't say what is in it: xcrun: error: invalid active developer path.";
    let then = format!("Once that has changed, this takes it away: {} uninstall", h.its("bin/heel"));
    h.has(&format!("  - {ITS_PLACE}, {why} {then}"));
    assert!(h.has_file(h.its("get.sh")), "the clone is gone");
    h.no_more("git");
    h.finishes();
}

// --- A clone with work in it, each of which is nowhere else ---

#[test]
fn a_file_that_isnt_committed_keeps_it() {
    let h = installed();
    h.write(h.its("notes"), "x\n");
    h.in_git("config status.showUntrackedFiles no");
    h.stays(FILES);
}

#[test]
fn a_commit_that_isnt_pushed_keeps_it() {
    let h = installed();
    h.commits();
    h.stays(COMMITS);
}

#[test]
fn a_branch_that_isnt_pushed_keeps_it() {
    let h = installed();
    h.in_git("switch -q -c topic");
    h.commits();
    h.in_git("switch -q -");
    h.stays(COMMITS);
}

#[test]
fn a_tag_that_isnt_pushed_keeps_it() {
    let h = installed();
    h.commits();
    h.in_git("tag mine");
    h.in_git("reset -q --hard HEAD~1");
    h.stays(COMMITS);
}

#[test]
fn a_stash_keeps_it() {
    let h = installed();
    h.adds(&h.its("README.md"), "x");
    h.in_git("stash -q");
    h.stays(COMMITS);
}

#[test]
fn a_worktree_keeps_it() {
    let h = installed();
    h.in_git(["worktree", "add", "-q", &h.at("tree"), "-b", "tree"]);
    h.stays("there may be another worktree of it");
}

#[test]
fn a_file_that_git_is_told_to_ignore_keeps_it() {
    let h = installed();
    h.write(h.its("notes/plan.md"), "x\n");
    h.adds(&h.its(".git/info/exclude"), "notes/");
    h.stays(FILES);
}

#[test]
fn one_that_the_user_ignores_everywhere_does_too() {
    let h = installed();
    h.write("ignore", "CLAUDE.local.md\n");
    h.tells(["git", "config", "--global", "core.excludesFile", &h.at("ignore")]);
    h.write(h.its("CLAUDE.local.md"), "x\n");
    h.stays(FILES);
}

#[test]
fn a_change_that_git_is_told_not_to_show_keeps_it() {
    let h = installed();
    h.adds(&h.its("README.md"), "x");
    h.in_git("update-index --assume-unchanged README.md");
    h.stays(FILES);
}

#[test]
fn a_tag_that_only_looks_like_a_release_keeps_it() {
    let h = installed();
    h.commits();
    h.in_git("tag v0.4.0-mine");
    h.in_git("checkout -q v0.1.0");
    h.stays(COMMITS);
}

#[test]
fn a_release_of_the_users_own_keeps_it() {
    let h = installed();
    h.in_git("switch -q -c topic");
    h.commits();
    h.in_git("tag v9.0.0");
    h.in_git("checkout -q v0.1.0");
    h.in_git("branch -q -D topic");
    h.stays(COMMITS);
}

/// HEAD is at an exact version there, which GitHub doesn't have.
#[test]
fn two_commits_under_a_version_of_the_users_own_keep_it() {
    let h = installed();
    h.in_git("switch -q -c topic");
    h.commits();
    h.commits();
    h.in_git("tag v1.0.0");
    h.stays(COMMITS);
}

#[test]
fn a_version_that_was_moved_keeps_it() {
    let h = installed();
    h.commits();
    h.in_git("tag -f v0.1.0");
    h.stays(COMMITS);
}

/// On a commit that GitHub has.
#[test]
fn a_tag_with_words_of_the_users_keeps_it() {
    let h = installed();
    h.in_git("tag -a mine -m 'long notes'");
    h.stays(COMMITS);
}

/// On one that GitHub has too.
#[test]
fn a_branch_without_commits_of_its_own_keeps_it() {
    let h = installed();
    h.in_git("branch idea");
    h.stays(COMMITS);
}

#[test]
fn a_commit_that_nothing_leads_to_keeps_it() {
    let h = installed();
    h.in_git("checkout -q --detach");
    h.commits();
    h.in_git("checkout -q main");
    h.stays(COMMITS);
}

/// GitHub had it, on a branch that is gone now there and here.
#[test]
fn a_commit_whose_branch_is_gone_everywhere_keeps_it() {
    let h = installed();
    h.in_git("switch -q -c topic");
    h.commits();
    h.in_git("push -q origin topic");
    h.in_git("switch -q main");
    h.in_git("branch -q -D topic");
    h.git("source", "branch -q -D topic");
    h.stays(COMMITS);
}

/// The same in a worktree that is gone too: git has no log any more that leads there.
#[test]
fn a_commit_whose_worktree_is_gone_too_keeps_it() {
    let h = installed();
    let tree = h.at("tree");
    h.in_git(["worktree", "add", "-q", &tree, "-b", "topic"]);
    h.git(&tree, "commit -q --allow-empty -m mine");
    h.git(&tree, "push -q origin topic");
    h.in_git(["worktree", "remove", &tree]);
    h.in_git("branch -q -D topic");
    h.git("source", "branch -q -D topic");
    h.in_git("fetch -q --prune");
    h.stays(COMMITS);
}

/// It would count as one that GitHub has.
#[test]
fn a_commit_grafted_under_main_keeps_it() {
    let h = installed();
    h.commits();
    h.write(h.its(".git/info/grafts"), format!("{} {}\n", h.in_git("rev-parse HEAD~1"), h.in_git("rev-parse HEAD")));
    h.in_git("reset -q --hard HEAD~1");
    h.stays_for(".git/info/grafts");
}

#[test]
fn a_file_beside_what_we_build_keeps_it() {
    let h = installed();
    h.write(h.its("dashboard/bin/my-notes.md"), "x\n");
    h.stays_for("dashboard/bin/my-notes.md");
}

#[test]
fn a_file_where_cargo_builds_keeps_it() {
    let h = installed();
    h.write(h.its("dashboard/target/release/mine"), "x\n");
    h.stays(FILES);
}

#[test]
fn a_hook_keeps_it() {
    let h = installed();
    h.write(h.its(".git/hooks/pre-commit"), "exit 0\n");
    h.stays_for(".git/hooks/pre-commit");
}

/// With a commit that is only there.
#[test]
fn a_submodule_that_was_taken_out_keeps_it() {
    let h = installed();
    let part = h.at("part");
    h.git("", ["init", "-q", &part]);
    h.git(&part, "commit -q --allow-empty -m one");
    h.in_git(["-c", "protocol.file.allow=always", "submodule", "--quiet", "add", &part, "part"]);
    h.git(h.its("part"), "commit -q --allow-empty -m mine");
    h.in_git("rm -q -f part .gitmodules");
    h.in_git("config --remove-section submodule.part");
    if h.has_file(h.its("part")) {
        fs::remove_dir_all(h.its("part")).unwrap();
    }
    h.stays_for(".git/modules");
}

#[test]
fn a_list_of_what_to_ignore_keeps_it() {
    let h = installed();
    h.adds(&h.its(".git/info/exclude"), "notes/");
    h.stays_for(".git/info/exclude");
}

#[test]
fn another_remote_keeps_it() {
    let h = installed();
    h.in_git(["remote", "add", "mine", &h.at("nowhere")]);
    h.stays_for(".git/config");
}

#[test]
fn a_repository_in_it_keeps_it() {
    let h = installed();
    h.git("", ["init", "-q", &h.its("mine")]);
    h.git(h.its("mine"), "commit -q --allow-empty -m mine");
    h.stays_for("mine/");
}

/// Git in the clone says nothing at all of that one.
#[test]
fn a_repository_in_a_folder_of_ours_does_too() {
    let h = installed();
    h.git("", ["init", "-q", &h.its("docs")]);
    h.git(h.its("docs"), "commit -q --allow-empty -m mine");
    assert_eq!(h.in_git("status --porcelain --ignored"), "!! dashboard/bin/");
    h.stays_for("docs/.git");
}

// --- What git can't read, or can't say ---

#[test]
fn where_git_cant_say_it_stays() {
    let h = installed();
    h.write(h.its(".git/index"), "x\n");
    h.stays("it may have files of yours in it");
}

#[test]
fn a_folder_that_cant_be_read_keeps_it() {
    let h = installed();
    if h.is_root() {
        return;
    }
    let (folder, plan) = (h.its("docs/mine"), h.its("docs/mine/plan.md"));
    h.write(&plan, "x\n");
    may(0o000, &folder);
    h.stays_for("docs/mine");
    may(0o700, &folder);
    assert_eq!(h.text(plan), "x\n");
}

/// Git says nothing of those: the user's worktree would be a broken one, and their tag gone.
#[test]
fn names_that_cant_be_read_keep_it() {
    let h = installed();
    if h.is_root() {
        return;
    }
    let (tree, trees, tags) = (h.at("tree"), h.its(".git/worktrees"), h.its(".git/refs/tags"));
    h.in_git(["worktree", "add", "-q", &tree, "-b", "tree"]);
    may(0o000, &trees);
    h.uninstalls(0);
    may(0o700, &trees);
    h.has(&format!("{FILES} .git/worktrees"));
    h.passes(["git", "-C", &tree, "status"]);
    h.in_git(["worktree", "remove", &tree]);
    h.in_git("branch -q -D tree");
    h.in_git("tag -a mine -m 'long notes'");
    may(0o000, &tags);
    h.passes([&h.its("bin/heel"), "uninstall", "--yes"]);
    may(0o700, &tags);
    h.has(&format!("{FILES} .git/refs"));
    assert_eq!(h.in_git("tag -l --format=%(contents:subject) mine"), "long notes");
}

/// Nobody knows what that was.
#[test]
fn what_git_cant_read_keeps_it() {
    let h = installed();
    let id = h.in_git("commit-tree -m mine HEAD^{tree}");
    let object = h.its(&format!(".git/objects/{}/{}", &id[..2], &id[2..]));
    may(0o600, &object);
    h.write(object, "");
    h.stays(COMMITS);
}

/// Git can't look into that pack, and passes it over without a word, or with one and a good end.
#[test]
fn a_pack_without_its_list_keeps_it() {
    let h = installed();
    fs::rename(format!("{}.idx", h.has_a_pack()), h.at("list")).unwrap();
    h.stays(COMMITS);
}

#[test]
fn a_pack_with_an_unreadable_list_keeps_it() {
    let h = installed();
    if h.is_root() {
        return;
    }
    may(0o000, &format!("{}.idx", h.has_a_pack()));
    h.stays(COMMITS);
}

#[test]
fn a_pack_with_a_broken_list_keeps_it() {
    let h = installed();
    let list = format!("{}.idx", h.has_a_pack());
    may(0o600, &list);
    h.write(list, "x\n");
    h.stays(COMMITS);
}

// --- Clones that go ---

/// As heel update leaves it: that release isn't on the branch main that this clone knows.
#[test]
fn a_clone_at_a_later_release_goes() {
    let h = installed();
    h.git("source", "commit -q --allow-empty -m later");
    h.git("source", "tag v0.2.0");
    h.in_git("fetch -q --no-tags origin refs/tags/v0.2.0:refs/tags/v0.2.0");
    h.in_git("update-ref refs/remotes/origin/main v0.1.0");
    h.in_git("checkout -q --detach v0.2.0");
    fs::rename(h.at("source"), h.at("away")).unwrap();
    h.uninstalls(0);
    h.has("stays in ~/.local/share/heel, as GitHub couldn't be asked now");
    h.has(&format!("Once that has changed, this takes it away: {} uninstall", h.its("bin/heel")));
    assert!(h.has_file(h.its("get.sh")), "it went, though GitHub couldn't be asked");
    // Then it can be.
    fs::rename(h.at("away"), h.at("source")).unwrap();
    h.finishes();
}

/// In the other format for names, which will be git's usual one, and after git has tidied up, with its memory for conflicts on.
#[test]
fn a_clone_in_gits_newer_format_goes_too() {
    let c = Check::new();
    c.tells("git config --global init.defaultRefFormat reftable");
    c.tells("git config --global rerere.enabled true");
    let h = installed_in(c);
    if !h.has_file(h.its(".git/reftable")) {
        eprintln!("this git doesn't have that format");
    }
    h.in_git("gc -q");
    let solved = h.its(".git/rr-cache");
    fs::create_dir_all(&solved).unwrap();
    h.tells(["cp", "-R", &h.clone, &h.at("copy")]);
    h.uninstalls(0);
    h.has("Heel is uninstalled. Still there:");
    h.is_gone(&h.clone);
    // But not with how the user solved one.
    fs::rename(h.at("copy"), &h.clone).unwrap();
    h.write(format!("{solved}/0123/postimage"), "x\n");
    h.passes([&h.its("bin/heel"), "uninstall", "--yes"]);
    h.has(&format!("{FILES} .git/rr-cache/0123"));
    assert!(h.has_file(h.its("get.sh")), "it's gone");
}
