//! `heel --version`, `heel update`, and which version install.sh starts with. In a clone of a copy of this checkout, with a made-up
//! latest release.

use crate::check::{root, until, Check, Started};
use crate::heel::{here, link, names};
use std::fs;
use std::ops::Deref;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

/// This checkout as main of an origin of its own, and a clone of that.
struct Heel {
    check: Check,
    source: String,
    clone: String,
}

impl Deref for Heel {
    type Target = Check;
    fn deref(&self) -> &Check {
        &self.check
    }
}

/// The clone is in the home that the check has, and nothing is installed yet.
fn heel() -> Heel {
    heel_in("heel")
}

fn heel_in(folder: &str) -> Heel {
    let check = Check::new();
    check.has_herdrs_skill();
    let (source, clone) = (check.copies("source"), check.at(folder));
    for words in ["init -q", "symbolic-ref HEAD refs/heads/main", "add -A", "commit -q -m heel"] {
        check.git("source", words);
    }
    fs::create_dir_all(Path::new(&clone).parent().unwrap()).unwrap();
    check.git("", ["clone", "-q", &source, &clone]);
    check.publishes(&clone);
    Heel { check, source, clone }
}

impl Heel {
    // --- At GitHub ---

    /// One commit more on its main.
    fn changes(&self) {
        self.adds("source/roles/coordinator.md", "# changed");
        self.git("source", "commit -q -am change");
    }

    /// Its main, released.
    fn releases(&self, tag: &str) {
        self.git("source", ["tag", tag]);
        self.write("fake/latest", format!("{tag}\n"));
    }

    fn changes_and_releases(&self, tag: &str) {
        self.changes();
        self.releases(tag);
    }

    /// One whose program is another one.
    fn changes_the_program(&self, by: &str) {
        self.adds("source/dashboard/src/report/mod.rs", &format!("// {by}"));
        self.changes();
    }

    /// The one build of the program there, or none. With a commit, how it stands, and how it ended.
    fn builds(&self, all: &[[&str; 3]]) {
        let one =
            |[commit, status, end]: &[&str; 3]| format!(r#"{{"head_sha":"{commit}","status":"{status}","conclusion":"{end}"}}"#);
        let all: Vec<String> = all.iter().map(one).collect();
        self.write("fake/builds", format!("{{\"workflow_runs\":[{}]}}\n", all.join(",")));
    }

    /// A merge that changes the program, which GitHub begins to build. Its commit, in short.
    fn merges(&self, what: &str) -> String {
        self.changes_the_program(what);
        self.builds(&[[&self.newest(), "in_progress", ""]]);
        self.newest_in_short()
    }

    /// The commit of its main.
    fn newest(&self) -> String {
        self.git("source", "rev-parse main")
    }

    fn newest_in_short(&self) -> String {
        self.git("source", "rev-parse --short main")
    }

    fn publishes_the_newest(&self) {
        self.publishes(&self.source);
    }

    /// The build of what was merged last ends as GitHub is asked for it. The folder that its program is in until then.
    fn publishes_meanwhile(&self) -> String {
        self.publishes_the_newest();
        let folder = self.at(&format!("panes/panes-{}", self.key_of(&self.source)));
        let later = format!("{folder}.later");
        fs::rename(&folder, &later).unwrap();
        self.write("fake/built", format!("{folder}\n"));
        self.builds(&[]);
        later
    }

    /// A branch there that is gone again, with what `does` does on it.
    fn on_a_branch_that_goes(&self, does: impl FnOnce()) {
        self.git("source", "checkout -q -b older");
        does();
        self.git("source", "checkout -q main");
        self.git("source", "branch -q -D older");
    }

    // --- The clone ---

    /// Its command, which ends like that.
    #[track_caller]
    fn heel(&self, status: i32, words: &str) {
        let command = format!("{}/bin/heel", self.clone);
        let words: Vec<&str> = [command.as_str()].into_iter().chain(words.split_whitespace()).collect();
        self.exits(status, &words[..]);
    }

    #[track_caller]
    fn installs(&self, status: i32, words: &str) {
        let command = format!("{}/install.sh", self.clone);
        let words: Vec<&str> = [command.as_str()].into_iter().chain(words.split_whitespace()).collect();
        self.exits(status, &words[..]);
    }

    #[track_caller]
    fn is_at(&self, version: &str) {
        assert_eq!(self.tells([&format!("{}/bin/heel", self.clone), "--version"]), version);
    }

    fn in_git(&self, words: &str) -> String {
        self.git(&self.clone, words)
    }

    /// Nothing on a release.
    fn branch(&self) -> String {
        self.in_git("branch --show-current")
    }

    fn head(&self) -> String {
        self.in_git("rev-parse --short HEAD")
    }

    /// The commit and the branch.
    fn stands(&self) -> String {
        format!("{} {}", self.head(), self.branch())
    }

    fn commits_of_mine(&self) -> String {
        self.in_git("commit -q --allow-empty -m mine");
        self.head()
    }

    fn adds_to(&self, file: &str, line: &str) {
        self.adds(&format!("{}/{file}", self.clone), line);
    }

    fn bin(&self) -> String {
        format!("{}/dashboard/bin", self.clone)
    }

    /// Its program, by the name that it has to have.
    fn own_program(&self) -> String {
        format!("{}/heel-{}", self.bin(), self.key_of(&self.clone))
    }

    // --- The home ---

    /// The command that is installed in it.
    fn command(&self) -> String {
        self.in_home(".local/bin/heel")
    }

    #[track_caller]
    fn is_installed(&self) {
        assert_eq!(link(self.command()), format!("{}/bin/heel", self.clone));
        assert!(Path::new(&self.command()).exists());
    }

    /// Another one from now on, or one from before again.
    fn lives_in(&self, name: &str) {
        let home = self.at(name);
        fs::create_dir_all(&home).unwrap();
        self.set("XDG_CONFIG_HOME", format!("{home}/.config"));
        self.set("HOME", home);
        self.has_herdrs_skill();
    }
}

#[track_caller]
fn may(mode: u32, folder: &str) {
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}

/// Nobody can write there while `does` runs. False, and it hasn't run, for root, who always can.
fn with_no_writing_to(folders: &[&str], does: impl FnOnce()) -> bool {
    folders.iter().for_each(|folder| may(0o555, folder));
    let is_root = folders.iter().any(|folder| {
        let trial = Path::new(folder).join("trial");
        fs::write(&trial, "").is_ok_and(|()| fs::remove_file(trial).is_ok())
    });
    if !is_root {
        does();
    }
    folders.iter().for_each(|folder| may(0o755, folder));
    !is_root
}

// --- The version ---

#[test]
fn the_version_says_what_is_checked_out() {
    let h = heel();
    let head = h.head();
    h.is_at(&format!("Heel, no release yet ({head} on main)"));
    h.in_git("tag panes-0123456789ab");
    h.in_git("tag v9.0.0-rc.1");
    h.is_at(&format!("Heel, no release yet ({head} on main)"));
    h.in_git("tag v0.1.0");
    h.is_at("Heel 0.1.0");
    h.in_git("commit -q --allow-empty -m one");
    h.in_git("tag panes-1123456789ab");
    h.is_at(&format!("Heel 0.1.0 and 1 commit since ({} on main)", h.head()));
    h.in_git("commit -q --allow-empty -m two");
    h.in_git("checkout -q --detach");
    h.is_at(&format!("Heel 0.1.0 and 2 commits since ({})", h.head()));
    h.in_git("checkout -q v0.1.0");
    h.adds_to("roles/coordinator.md", "# mine");
    h.is_at("Heel 0.1.0, with changes of your own");
    h.heel(2, "--version more");
    fs::remove_dir_all(h.at("heel/.git")).unwrap();
    h.heel(0, "--version");
    h.has("version unknown");
}

// --- The first install ---

#[test]
fn a_first_install_takes_the_latest_release() {
    let h = heel();
    h.releases("v0.1.0");
    h.changes();
    h.in_git("pull -q");
    h.installs(0, "--dry-run");
    h.has("would check out v0.1.0");
    assert_eq!(h.branch(), "main");
    h.installs(0, "");
    h.has_all(&["version  v0.1.0", &format!("linked   {}", h.command())]);
    h.is_at("Heel 0.1.0");
}

/// CI publishes main's program some minutes after a change of it. The release that a fresh clone goes to has had its own for long.
#[test]
fn a_first_install_doesnt_wait_for_mains_program() {
    let h = heel();
    h.releases("v0.1.0");
    h.merges("one");
    h.set("HEEL_FETCH_PAUSE", "0");
    h.in_git("pull -q");
    h.installs(1, "--main");
    h.has("isn't published yet");
    assert_eq!(h.branch(), "main");
    // Only where nothing of the user's is in the clone, and only if waiting is all that would help.
    let stays = |branch: &str| {
        h.installs(1, "");
        h.lacks("version  ");
        assert_eq!(h.branch(), branch);
        assert!(!h.has_file(h.command()), "it installed something");
    };
    h.commits_of_mine();
    stays("main");
    h.in_git("reset -q --hard origin/main");
    h.adds_to("get.sh", "# mine");
    stays("main");
    assert!(h.text("heel/get.sh").ends_with("\n# mine\n"));
    h.in_git("checkout -q get.sh");
    h.in_git("checkout -q -b mine");
    stays("mine");
    h.in_git("checkout -q main");
    fs::rename(h.at("fake/latest"), h.at("latest")).unwrap();
    stays("main");
    fs::rename(h.at("latest"), h.at("fake/latest")).unwrap();
    h.write("fake/offline", "");
    stays("main");
    fs::remove_file(h.at("fake/offline")).unwrap();
    let panes = h.var("HEEL_PANES_URL");
    h.set("HEEL_PANES_URL", "http://127.0.0.1:1");
    stays("main");
    h.set("HEEL_PANES_URL", panes);
    h.installs(0, "");
    h.has("version  v0.1.0, the latest release (to go to main instead: heel update --main)");
    h.is_at("Heel 0.1.0");
    h.is_installed();
    // One that is in use from another home stays.
    h.in_git("checkout -q main");
    h.lives_in("another home");
    h.installs(1, "");
    assert_eq!(h.branch(), "main");
    // A machine that never gets a ready-made one has nothing to wait for on main.
    h.git("", ["clone", "-q", &h.source, "second"]);
    h.lives_in("home2");
    h.tool("uname", "#!/bin/sh\necho Plan9\n");
    h.exits(1, [&h.with_bin(), &h.at("second/install.sh")]);
    h.has_all(&["version  v0.1.0, the latest release", "https://rustup.rs"]);
    assert_eq!(h.git("second", "describe --tags --exact-match"), "v0.1.0");
}

/// At the first thing that it does: the next one is still the first.
#[test]
fn a_first_install_that_was_stopped_is_none() {
    let h = heel();
    h.releases("v0.1.0");
    h.changes();
    h.in_git("pull -q");
    h.tool("mkdir", &format!("#!/bin/sh\n'{}' \"$@\"\nkill -9 $PPID\n", h.real("mkdir")));
    let install = h.at("heel/install.sh");
    h.exits(137, [&h.with_bin(), &install]);
    h.passes([&install]);
    h.has("version  v0.1.0, the latest release");
    h.is_at("Heel 0.1.0");
    h.is_gone(h.at("heel/dashboard/bin.new"));
}

/// A clone can be in use from a home that this one knows nothing of, as when someone tries Heel in a throwaway home: a move would change
/// the version under everything that runs from there.
#[test]
fn a_clone_in_use_from_another_home_is_not_moved() {
    let h = heel();
    h.releases("v0.1.0");
    h.changes();
    h.in_git("pull -q");
    h.installs(0, "--main");
    let was = h.stands();
    h.lives_in("another home");
    h.installs(0, "--dry-run");
    h.lacks("would check out");
    h.installs(0, "");
    let stays = "was installed from before, so it stays on main";
    h.has(stays);
    h.lacks("version  ");
    assert_eq!(h.stands(), was);
    h.is_installed();
    // Also once somebody has cleared what git ignores there, and something else than an install got the program again.
    fs::remove_dir_all(h.bin()).unwrap();
    h.passes([&h.at("heel/dashboard/fetch.sh")]);
    h.lives_in("home1");
    h.installs(0, "");
    h.has(stays);
    assert_eq!(h.branch(), "main");
    // And if one from the home that uses it couldn't get the program then.
    h.lives_in("another home");
    fs::remove_dir_all(h.bin()).unwrap();
    let panes = h.var("HEEL_PANES_URL");
    h.set("HEEL_PANES_URL", format!("file://{}", h.at("none")));
    h.set("HEEL_FETCH_PAUSE", "0");
    h.installs(1, "");
    h.set("HEEL_PANES_URL", &*panes);
    h.lives_in("home4");
    h.installs(0, "");
    h.has(stays);
    assert_eq!(h.branch(), "main");
    // Not from an install that couldn't get the program, as without a network: that has installed nothing.
    h.git("", ["clone", "-q", &h.source, "second"]);
    h.lives_in("home2");
    h.set("HEEL_PANES_URL", format!("file://{}", h.at("none")));
    h.exits(1, [&h.at("second/install.sh"), "--main"]);
    h.has("nothing was installed");
    h.is_gone(h.command());
    h.is_gone(h.in_home(".config"));
    h.set("HEEL_PANES_URL", panes);
    h.lives_in("home3");
    h.passes([&h.at("second/install.sh")]);
    h.has("version  v0.1.0");
    assert_eq!(h.git("second", "describe --tags --exact-match"), "v0.1.0");
}

#[test]
fn a_clone_that_cant_be_written_to_is_linked_all_the_same() {
    let h = heel();
    h.passes([&h.at("heel/dashboard/fetch.sh")]);
    let dashboard = h.at("heel/dashboard");
    let not_as_root = with_no_writing_to(&[&dashboard, &h.bin()], || h.installs(0, "--main"));
    if !not_as_root {
        return;
    }
    h.is_installed();
    // But the program has to be there.
    fs::remove_dir_all(h.bin()).unwrap();
    h.lives_in("home2");
    with_no_writing_to(&[&dashboard], || h.installs(1, "--main"));
    h.has_all(&[&format!("nothing can be written to {}", h.bin()), "nothing was installed"]);
}

#[test]
fn a_first_install_can_stay_on_main() {
    let h = heel();
    h.releases("v0.1.0");
    h.changes();
    h.in_git("pull -q");
    h.installs(0, "--main");
    assert_eq!(h.branch(), "main");
    h.is_installed();
    h.installs(2, "--nonsense");
}

#[test]
fn without_a_release_the_install_stays_on_main() {
    let h = heel();
    h.installs(0, "");
    h.has("there is no release yet");
    assert_eq!(h.branch(), "main");
    h.is_installed();
    // As before the first install, from this clone or at all.
    let nothing_installed = |n: u32| {
        h.lives_in(&format!("home.{n}"));
        fs::rename(h.bin(), h.at(&format!("used.{n}"))).unwrap();
    };
    nothing_installed(1);
    h.releases("v0.1.0");
    h.write("fake/offline", "");
    h.installs(0, "");
    h.has("couldn't ask GitHub");
    assert_eq!(h.branch(), "main");
    nothing_installed(2);
    fs::remove_file(h.at("fake/offline")).unwrap();
    h.commits_of_mine();
    h.installs(0, "");
    h.has("work of your own");
    assert_eq!(h.branch(), "main");
}

#[test]
fn an_install_on_main_stays_there() {
    let h = heel();
    h.installs(0, "");
    h.releases("v0.1.0");
    h.changes();
    h.installs(0, "");
    assert_eq!(h.branch(), "main");
    h.passes([&h.command(), "update"]);
    assert_eq!(h.branch(), "main");
    h.has("updated to Heel 0.1.0 and 1 commit since");
    h.passes([&h.command(), "update"]);
    h.has("up to date");
}

// --- Updates ---

#[test]
fn updating_main_with_nothing_installed_stays_there() {
    let h = heel();
    h.releases("v0.1.0");
    h.changes();
    h.heel(0, "update --main");
    assert_eq!(h.branch(), "main");
    h.has("1 commit since");
    h.is_installed();
}

#[test]
fn updates_follow_the_releases() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    h.is_at("Heel 0.1.0");
    h.heel(0, "update");
    h.has("up to date: Heel 0.1.0");
    // A tag whose checks failed has no release, and main isn't one either.
    h.changes();
    h.git("source", "tag v0.2.0");
    h.changes();
    h.heel(0, "update");
    h.is_at("Heel 0.1.0");
    // A new version, which brings a skill.
    h.write("source/skills/heel-new/SKILL.md", "new\n");
    h.git("source", "add -A");
    h.changes_and_releases("v0.3.0");
    h.changes();
    h.heel(0, "update");
    h.has_all(&["updated to Heel 0.3.0, from: Heel 0.1.0", "releases/tag/v0.3.0"]);
    assert_eq!(h.text(h.in_home(".claude/skills/heel-new/SKILL.md")), "new\n", "its new skill isn't linked");
    h.write("fake/offline", "");
    h.heel(1, "update");
    h.has("are you online");
}

#[test]
fn an_update_puts_our_lines_in_herdrs_config_right_once() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    let (folder, config) = (h.in_home(".config/herdr"), h.in_home(".config/herdr/config.toml"));
    let old = r##"onboarding = false
[ui.sidebar.agents]
rows = [
  [{ token = "$need", fg = "#f38ba8", rules = [{ contains = "review", fg = "#f9e2af" }] }],
  ["$working"],
]
"##;
    h.write(&config, old);
    h.changes_and_releases("v0.2.0");
    h.heel(0, "update");
    h.has_all(&[&format!("updated the lines in {config}"), "updated to Heel 0.2.0"]);
    assert_eq!(h.text(format!("{config}.before-heel")), old, "no backup");
    let new = h.text(&config);
    let only = |one: &str, other: &str| one.lines().filter(|line| !other.lines().any(|it| it == *line)).count();
    assert_eq!(only(old, &new) + only(&new, old), 3, "{new}");
    // And the others are each there once, in the same order.
    let common = |one: &str, other: &str| -> Vec<String> {
        one.lines().filter(|line| other.lines().any(|it| it == *line)).map(str::to_owned).collect()
    };
    assert_eq!(common(&new, old), common(old, &new), "{new}");
    h.changes_and_releases("v0.3.0");
    h.heel(0, "update");
    h.lacks(&config);
    assert_eq!(names(&folder), ["config.toml", "config.toml.before-heel"]);
}

#[test]
fn switching_between_main_and_the_releases() {
    let h = heel();
    h.releases("v0.1.0");
    h.changes();
    h.installs(0, "--main");
    h.heel(0, "update");
    assert_eq!(h.branch(), "main");
    h.heel(0, "update --release");
    h.is_at("Heel 0.1.0");
    h.heel(0, "update --main");
    assert_eq!(h.branch(), "main");
    h.has("1 commit since");
    h.heel(2, "update --nonsense");
    fs::remove_file(h.at("fake/latest")).unwrap();
    h.heel(1, "update --release");
    h.has("there is no release yet");
    assert_eq!(h.branch(), "main");
}

#[test]
fn work_of_your_own_is_left_alone() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    h.changes_and_releases("v0.2.0");
    h.adds_to("roles/coordinator.md", "# mine");
    h.heel(1, "update");
    h.has("changes of your own");
    h.in_git("commit -q -am mine");
    let mine = h.head();
    h.heel(1, "update");
    h.has("is on a commit that is no release");
    h.heel(1, "update --release");
    h.has("on no branch");
    h.in_git("switch -q -c feat/mine");
    h.heel(1, "update");
    h.has("is on feat/mine");
    assert_eq!(h.head(), mine);
    h.heel(0, "update --release");
    h.is_at("Heel 0.2.0");
    assert_eq!(h.in_git("rev-parse --short feat/mine"), mine);
}

/// Until CI has built it, the settings of the new version couldn't be read.
#[test]
fn an_update_waits_for_the_new_versions_program() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    let settings = h.in_home(".claude/skills/heel-settings/settings.sh");
    let merge = || h.tells([&settings, "--project", "app", "get", "Merge"]);
    h.passes([&settings, "--project", "app", "set", "Merge", "me"]);
    let was = h.head();
    h.adds("source/dashboard/src/settings/logic/catalog.rs", "// changed");
    h.changes_and_releases("v0.2.0");
    h.heel(1, "update");
    h.has_all(&["isn't published yet", "nothing was changed"]);
    assert_eq!(h.head(), was);
    // Following main, it stays where it is, and that is no failure.
    h.heel(0, "update --main");
    let newer = "There is a newer one, but its program isn't there yet: run heel update again in a few minutes";
    h.has(&format!("still at Heel 0.1.0. {newer}"));
    h.lacks("missing");
    assert_eq!(h.stands(), format!("{was} main"));
    h.in_git("checkout -q v0.1.0");
    assert_eq!(merge(), "me");
    h.publishes_the_newest();
    h.heel(0, "update");
    h.is_at("Heel 0.2.0");
    assert_eq!(merge(), "me");
    // The new one, and nothing else left there.
    assert_eq!(names(h.bin()), [format!("heel-{}", h.key_of(&h.clone))]);
    // One of the panes alone waits too, as scripts need the program.
    h.changes_the_program("changed");
    h.releases("v0.3.0");
    h.heel(1, "update");
    h.has("nothing was changed");
    h.is_at("Heel 0.2.0");
    h.publishes_the_newest();
    h.heel(0, "update");
    h.is_at("Heel 0.3.0");
}

/// Two merges, and only the program of the first is built.
#[test]
fn an_update_of_main_takes_the_newest_commit_with_a_program() {
    let h = heel();
    h.installs(0, "--main");
    let first = h.merges("first");
    h.publishes_the_newest();
    let second = h.merges("second");
    h.heel(0, "update");
    h.lacks("missing");
    assert_eq!(h.stands(), format!("{first} main"));
    let more = " A newer one is still being built: run heel update again in a few minutes to get it";
    let said = h.out();
    let is_it =
        |line: &&str| line.starts_with("updated to ") && line.contains(&format!("{first} on main")) && line.ends_with(more);
    assert_eq!(said.lines().filter(is_it).count(), 1, "{said}");
    h.heel(0, "update");
    h.has_all(&["still at Heel", "run heel update again in a few minutes"]);
    h.lacks("missing");
    assert_eq!(h.head(), first);
    h.publishes_the_newest();
    h.heel(0, "update");
    h.has("updated to");
    h.lacks("a few minutes");
    assert_eq!(h.head(), second);
    h.heel(0, "update");
    h.has("up to date");
    // GitHub can't be reached: that says so, and doesn't count as not built yet.
    h.merges("third");
    h.set("HEEL_FETCH_PAUSE", "0");
    h.set("HEEL_PANES_URL", "http://127.0.0.1:1");
    h.heel(1, "update");
    h.has_all(&["the download failed", "nothing was changed"]);
}

/// Waiting helps only while GitHub builds it.
#[test]
fn an_update_says_if_a_newer_program_wont_come() {
    let h = heel();
    h.installs(0, "--main");
    h.merges("first");
    let commit = h.newest();
    h.heel(0, "update");
    h.has_all(&["still at", "A newer one is still being built"]);
    h.builds(&[[&commit, "completed", "failure"]]);
    h.heel(0, "update");
    h.has_all(&["still at", "GitHub couldn't build its program"]);
    h.lacks("minutes");
    // Also for a merge after that which has nothing to build, and is fine by itself.
    h.adds("source/README.md", "# new");
    h.git("source", "commit -qam docs");
    h.heel(0, "update");
    h.has("GitHub couldn't build its program");
    h.builds(&[]);
    h.heel(0, "update");
    h.has("it has no program, and GitHub isn't building one");
    h.lacks("minutes");
    h.write("fake/builds", "a page to log in at\n");
    h.heel(0, "update");
    h.has("run heel update again in a few minutes");
    // And where nothing older will do.
    h.in_git("checkout -q -b feat/mine");
    h.commits_of_mine();
    h.builds(&[[&commit, "completed", "failure"]]);
    h.heel(1, "update --main");
    h.has_all(&["nothing was changed", "GitHub couldn't build it"]);
    h.lacks("minutes.");
    h.builds(&[[&commit, "queued", ""]]);
    h.heel(1, "update --main");
    h.has("Try again in some minutes");
}

/// A build can end between the look for its program and the question whether GitHub still builds it.
#[test]
fn an_update_takes_a_program_that_comes_during_it() {
    let h = heel();
    h.installs(0, "--main");
    let first = h.merges("first");
    h.publishes_meanwhile();
    h.heel(0, "update");
    h.has("updated to");
    h.lacks("newer one");
    h.lacks("missing");
    assert_eq!(h.head(), first);
    // Also if the one before it couldn't be built.
    h.merges("second");
    let second = h.newest();
    let third = h.merges("third");
    h.publishes_meanwhile();
    h.builds(&[[&second, "completed", "failure"]]);
    h.heel(0, "update");
    h.has("updated to");
    h.lacks("newer one");
    assert_eq!(h.head(), third);
    // It's there, but broken: that is no word on whether it's built.
    h.merges("fourth");
    let later = h.publishes_meanwhile();
    h.write(format!("{later}/SHA256SUMS"), "broken\n");
    h.heel(0, "update");
    h.has_all(&["still at", "run heel update again in a few minutes"]);
    fs::remove_dir_all(later.strip_suffix(".later").unwrap()).unwrap();
    // And where nothing older will do.
    h.in_git("checkout -q -b feat/mine");
    h.commits_of_mine();
    let fifth = h.merges("fifth");
    h.publishes_meanwhile();
    h.heel(0, "update --main");
    h.has("updated to");
    h.lacks("newer one");
    h.lacks("missing");
    assert_eq!(h.stands(), format!("{fifth} main"));
}

/// However many came after it that aren't built.
#[test]
fn an_update_finds_a_program_from_long_ago() {
    let h = heel();
    h.installs(0, "--main");
    let first = h.merges("first");
    h.publishes_the_newest();
    for n in 1..=12 {
        h.merges(&format!("later {n}"));
    }
    h.heel(0, "update");
    h.has("updated to");
    assert_eq!(h.head(), first);
}

/// Whoever works on Heel gets a commit with git, and has exactly that, whether its program is built or not.
#[test]
fn an_update_never_goes_back() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "--main");
    let pulled = h.merges("pulled");
    h.in_git("pull -q");
    let on_main = format!("{pulled} main");
    // It has no program yet, so there is nothing to install. An update says that too, and where it stands.
    h.installs(1, "--main");
    h.has("isn't published yet");
    assert_eq!(h.stands(), on_main);
    h.heel(1, "update");
    h.has_all(&["up to date", "isn't published yet"]);
    assert_eq!(h.stands(), on_main);
    h.merges("newer");
    h.heel(1, "update");
    h.has("still at");
    assert_eq!(h.stands(), on_main);
    // From a release, main is still where it was left. None of its commits is built, so there is nothing to go to.
    let main = || h.in_git("rev-parse --short main");
    h.in_git("checkout -q v0.1.0");
    h.heel(1, "update --main");
    h.has("nothing was changed");
    assert_eq!((h.branch(), main()), (String::new(), pulled.clone()));
    // From a branch of one's own, main never gets what is on that.
    h.in_git("checkout -q main");
    h.in_git("checkout -q -b feat/mine");
    let mine = h.commits_of_mine();
    h.heel(1, "update --main");
    h.has("nothing was changed");
    assert_eq!((h.stands(), main()), (format!("{mine} feat/mine"), pulled.clone()));
    // Not even if all that is new in main is in that branch already: main waits for the program.
    h.in_git("fetch -q");
    h.in_git("merge -q --no-edit origin/main");
    let mine = h.head();
    h.heel(1, "update --main");
    h.has("nothing was changed");
    assert_eq!((h.stands(), main()), (format!("{mine} feat/mine"), pulled.clone()));
    // A commit by its name.
    h.in_git(&format!("checkout -q --detach {pulled}"));
    h.heel(1, "update");
    h.has("nothing was changed");
    assert_eq!(h.head(), pulled);
}

/// As after a `git pull` of what CI hasn't built yet, once the program from before is gone too.
#[test]
fn an_update_leads_out_of_a_version_without_a_program() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "--main");
    let pulled = h.merges("pulled");
    h.in_git("pull -q");
    fs::remove_dir_all(h.bin()).unwrap();
    h.heel(1, "update");
    h.has("missing  Heel's program, which heel update needs: it isn't published yet");
    assert_eq!(h.stands(), format!("{pulled} main"));
    h.heel(1, "--version");
    h.has("which heel --version needs");
    // main's newest one knows how, and says where it stands. It goes by its own name, so it's nobody's program.
    let key = h.key_of(&root().to_string_lossy());
    h.write("panes/panes-newest/key", format!("{key}\n"));
    h.heel(0, "--version");
    h.has(&format!("({pulled} on main)"));
    h.lacks("missing");
    h.is_gone(h.own_program());
    h.passes(["test", "-x", &format!("{}/heel-{key}", h.bin())]);
    h.publishes_the_newest();
    let fixed = h.merges("fixed");
    h.publishes_the_newest();
    h.heel(0, "update");
    h.has("updated to");
    assert_eq!(h.stands(), format!("{fixed} main"));
    let programs: Vec<String> = names(h.bin()).into_iter().filter(|name| name.starts_with("heel-")).collect();
    assert_eq!(programs, [format!("heel-{}", h.key_of(&h.clone))]);
    // A broken one is no way out.
    h.merges("again");
    h.in_git("pull -q");
    fs::remove_dir_all(h.bin()).unwrap();
    h.write("panes/panes-newest/key", "../../etc\n");
    h.heel(1, "update");
    h.has("isn't published yet");
}

/// main here can be from long ago. It's never gone to like that, as that version's program may be nowhere any more.
#[test]
fn an_update_to_main_goes_there_at_once_or_not_at_all() {
    let h = heel();
    h.installs(0, "--main");
    let first = h.head();
    h.changes_and_releases("v0.1.0");
    h.changes();
    h.heel(0, "update --release");
    let was = h.head();
    // A file of the user's in the way, which git doesn't know, and which it ignores.
    h.write("source/NOTES.md", "new\n");
    h.git("source", "add -A");
    h.changes();
    h.write("heel/NOTES.md", "mine\n");
    let notes = || h.text("heel/NOTES.md");
    h.heel(1, "update --main");
    h.has_all(&["NOTES.md", &format!("couldn't switch {} to main: see above", h.clone)]);
    assert_eq!((h.stands(), notes()), (format!("{was} "), "mine\n".to_owned()));
    h.adds("heel/.git/info/exclude", "NOTES.md");
    h.heel(1, "update --main");
    assert_eq!((h.stands(), notes()), (format!("{was} "), "mine\n".to_owned()));
    h.in_git(&format!("checkout -q --detach {first}"));
    h.in_git(&format!("branch -q -f main {first}"));
    h.in_git("checkout -q main");
    h.heel(1, "update");
    assert_eq!((h.stands(), notes()), (format!("{first} main"), "mine\n".to_owned()));
    fs::rename(h.at("heel/NOTES.md"), h.at("mine")).unwrap();
    h.heel(0, "update");
    h.has("updated to");
    assert_eq!(notes(), "new\n");
    // A main with commits of the user's own.
    h.heel(0, "update --release");
    h.in_git("checkout -q main");
    let mine = h.commits_of_mine();
    h.in_git("checkout -q v0.1.0");
    h.heel(1, "update --main");
    h.has(&format!("main in {} has commits that GitHub's main hasn't, so nothing was changed", h.clone));
    assert_eq!((h.stands(), h.in_git("rev-parse --short main")), (format!("{was} "), mine));
}

#[test]
fn an_update_to_a_release_loses_nothing_of_the_users() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    let was = h.head();
    h.write("source/NOTES.md", "new\n");
    h.git("source", "add -A");
    h.changes_and_releases("v0.2.0");
    h.write("heel/NOTES.md", "mine\n");
    h.adds("heel/.git/info/exclude", "NOTES.md");
    h.heel(1, "update");
    h.has_all(&["NOTES.md", &format!("couldn't switch {} to v0.2.0: see above", h.clone)]);
    assert_eq!((h.head(), h.text("heel/NOTES.md")), (was, "mine\n".to_owned()));
    fs::remove_file(h.at("heel/NOTES.md")).unwrap();
    // A commit that only a tag keeps, and GitHub has that tag for another one.
    let mine = h.commits_of_mine();
    h.in_git("tag -f v0.2.0");
    h.heel(1, "update");
    h.has("has commits that are on no branch, so nothing was changed");
    assert_eq!((h.head(), h.in_git("rev-parse --short v0.2.0")), (mine.clone(), mine.clone()));
    h.in_git("tag mine");
    h.heel(0, "update");
    h.is_at("Heel 0.2.0");
    assert_eq!(h.in_git("rev-parse --short mine"), mine);
    // The release itself can be on no branch, as one of an older line. That isn't the user's.
    h.on_a_branch_that_goes(|| h.changes_and_releases("v0.2.1"));
    h.heel(0, "update");
    h.is_at("Heel 0.2.1");
    h.heel(0, "update");
    h.has("up to date: Heel 0.2.1");
}

#[test]
fn an_update_never_moves_where_the_program_cant_be_put() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    let was = h.head();
    h.changes_and_releases("v0.2.0");
    if with_no_writing_to(&[&h.bin()], || h.heel(1, "update")) {
        h.has_all(&[&format!("nothing can be written to {}", h.bin()), "nothing was changed"]);
        assert_eq!(h.head(), was);
    }
}

/// As a `=`, which a command can take for a variable.
#[test]
fn an_update_works_in_any_folder() {
    let h = heel_in("a=b/my 'heel' $1");
    h.releases("v0.1.0");
    h.installs(0, "");
    h.changes_the_program("changed");
    h.releases("v0.2.0");
    h.publishes_the_newest();
    h.heel(0, "update");
    h.has("updated to Heel 0.2.0");
    h.is_at("Heel 0.2.0");
    h.passes(["test", "-x", &h.own_program()]);
}

/// What is there now is that version, and the next update brings it to its end.
#[test]
fn a_version_that_cant_link_itself_in_says_so() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    h.changes_and_releases("v0.2.0");
    fs::rename(h.command(), h.at("old")).unwrap();
    if !with_no_writing_to(&[&h.in_home(".local/bin")], || h.heel(1, "update")) {
        return;
    }
    let what = "linking it in didn't work: see above. Once that's sorted out, run heel update again";
    h.has_all(&["updated to Heel 0.2.0", what]);
    h.is_at("Heel 0.2.0");
    h.heel(0, "update");
    h.has("up to date");
    h.is_installed();
}

// --- Stopped on the way ---

/// An update in a group of its own, as in a terminal, with the commands in `bin/` first.
fn starts_to_update<'a>(h: &'a Heel, words: &'a [&'a str]) -> Started<'a> {
    let (path, command) = (h.with_bin(), format!("{}/bin/heel", h.clone));
    // Whoever runs the checks may have told them to ignore some of these.
    let in_its_own_group = r#"$SIG{$_} = "DEFAULT" for qw(INT HUP TERM); setpgrp; exec @ARGV"#;
    h.starts(&[&[&path, "perl", "-e", in_its_own_group, &command, "update"], words].concat()[..])
}

/// For a stand-in: until the check says so, or half a minute.
fn waits(h: &Heel) -> String {
    format!("n=0; while [ ! -e '{}' ] && [ $n -lt 300 ]; do n=$((n + 1)); sleep 0.1; done", h.at("goes-on"))
}

/// Once git moves a clone that `moves_slowly`, the first file waits for the word to go on, and says something, as git does by itself when
/// that takes a while.
fn has_a_slow_git(h: &Heel) {
    let (slow, moves, git) = (h.at("slow"), h.at("moves"), h.real("git"));
    let begins = format!("case \" $* \" in *\" checkout \"*|*\" merge \"*) : >'{slow}' ;; esac");
    h.tool("git", &format!("#!/bin/sh\n{begins}\nexec '{git}' \"$@\"\n"));
    let waits = waits(h);
    let first = format!("if mv '{slow}' '{moves}' 2>/dev/null; then\n  {waits}\n  echo \"half of it\" >&2 || exit 1\nfi");
    h.script("writes", &format!("#!/bin/sh\n{first}\nexec cat\n"));
}

fn moves_slowly(h: &Heel) {
    h.git(&h.clone, ["config", "filter.slow.smudge", &format!("'{}'", h.at("writes"))]);
    h.git(&h.clone, ["config", "filter.slow.clean", "cat"]);
    h.write("heel/.git/info/attributes", "* filter=slow\n");
}

fn forgets(h: &Heel, files: &[&str]) {
    files.iter().for_each(|file| fs::remove_file(h.at(file)).unwrap());
}

/// Whichever moment it is: nothing has moved, nothing is left, and the same command goes on.
#[test]
fn a_stopped_update_has_changed_nothing() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    let was = h.head();
    h.changes_the_program("changed");
    h.releases("v0.2.0");
    h.publishes_the_newest();
    let (unpacks, tar) = (h.at("unpacks"), h.real("tar"));
    let fails = format!("if [ -e '{}' ]; then : >'{}'; exit 1; fi", h.at("fails"), h.at("ended"));
    h.tool("tar", &format!("#!/bin/sh\n: >'{unpacks}'\n{}\n{fails}\nexec '{tar}' \"$@\"\n", waits(&h)));
    for signal in ["INT", "TERM"] {
        let update = starts_to_update(&h, &[]);
        until("it unpacks", || h.has_file("unpacks"));
        // As Ctrl-C, to all of them, and only to heel, as from another window.
        if signal == "INT" {
            update.and_all_get(signal);
        } else {
            update.gets(signal);
        }
        h.write("goes-on", "");
        assert_eq!(update.ends(), 130, "{signal}: {}", h.out());
        assert_eq!(h.head(), was);
        forgets(&h, &["unpacks", "goes-on"]);
        assert_eq!(names(h.bin()), [format!("heel-{}", h.key_of(&h.clone))]);
    }
    // A killed one leaves a folder. One that runs a day later takes it away, but nothing that could be somebody's.
    let left = || -> Vec<String> { names(h.bin()).into_iter().filter(|name| name.starts_with("next.")).collect() };
    let gets_old = |name: &str| h.passes(["touch", "-t", "202001010000", &format!("{}/{name}", h.bin())]);
    let killed = || {
        let was = left();
        let update = starts_to_update(&h, &[]);
        until("it unpacks", || h.has_file("unpacks"));
        update.gets("KILL");
        assert_ne!(update.ends(), 0);
        h.write("goes-on", "");
        until("its tar has ended", || h.has_file("ended"));
        forgets(&h, &["unpacks", "goes-on", "ended"]);
        left().into_iter().find(|name| !was.contains(name)).expect("it leaves a folder")
    };
    h.write("fails", "");
    let (old, young) = (killed(), killed());
    assert!(left().contains(&old));
    gets_old(&old);
    for (name, file) in [("next.Ab12Cd", "agents/mod.rs"), ("next.Ab12Ce", "notes"), ("next.week", "agents/mod.rs")] {
        h.write(format!("heel/dashboard/bin/{name}/{file}"), "");
        gets_old(name);
    }
    forgets(&h, &["fails"]);
    h.write("goes-on", "");
    h.heel(0, "update");
    h.is_at("Heel 0.2.0");
    let mut stays = ["next.Ab12Ce", "next.week", &young];
    stays.sort_unstable();
    assert_eq!(left(), stays);
}

/// Once it moves the clone, that goes on to its end: a clone halfway would look like one with changes of the user's.
#[test]
fn stopped_while_it_moves_the_clone_that_is_whole() {
    let h = heel();
    h.releases("v0.0.0");
    has_a_slow_git(&h);
    let mut version = 0;
    for (follows, words, signals) in [("main", &["--main"][..], &["INT", "HUP", "KILL"][..]), ("release", &[], &["TERM", "KILL"])]
    {
        h.installs(0, "--main");
        h.heel(0, &format!("update --{follows}"));
        moves_slowly(&h);
        for signal in signals {
            let new = format!("{follows}-{signal}");
            version += 1;
            h.adds("source/bin/heel", &format!("# {new}"));
            h.adds("source/README.md", &new);
            h.write(format!("source/bin/new-{new}"), "new\n");
            h.git("source", "add -A");
            h.changes_and_releases(&format!("v0.{version}.0"));
            let update = starts_to_update(&h, words);
            until("it moves", || h.has_file("moves"));
            // As Ctrl-C, to all of them, and only to heel, as from another window. A kill doesn't wait for git, which goes on by itself then.
            if *signal == "INT" {
                update.and_all_get(signal);
            } else {
                update.gets(signal);
            }
            let status = if *signal == "KILL" {
                let status = update.ends();
                h.write("goes-on", "");
                until("git has moved it", || h.head() == h.newest_in_short());
                status
            } else {
                h.write("goes-on", "");
                update.ends()
            };
            assert!(status != 0, "{new}: it went on");
            assert_eq!(h.out(), "", "{new}");
            assert_eq!(h.head(), h.newest_in_short(), "{new}");
            assert_eq!(h.in_git("status --porcelain"), "", "{new}");
            forgets(&h, &["moves", "goes-on"]);
            h.heel(0, "update");
            h.has(&format!("up to date: Heel 0.{version}.0"));
        }
    }
}

/// Halfway, a clone looks like one with changes of the user's, and an uninstall would take it away from under the update.
#[test]
fn while_one_moves_the_clone_nobody_else_does() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    has_a_slow_git(&h);
    moves_slowly(&h);
    h.changes_and_releases("v0.2.0");
    let (path, clone) = (h.with_bin(), h.clone.clone());
    let update = starts_to_update(&h, &[]);
    until("it moves", || h.has_file("moves"));
    for other in [&["update"][..], &["update", "--main"], &["uninstall", "--yes"]] {
        // Not by `h.heel`, as the start of bin/heel can be half a file now.
        h.exits(1, &[&[&path, &h.own_program(), other[0], &clone], &other[1..]].concat()[..]);
        h.has(&format!("is at work on {clone}, so nothing was changed. Once it's done, run this again"));
        h.lacks("changes of your own");
    }
    h.write("goes-on", "");
    assert_eq!(update.ends(), 0);
    h.has("updated to");
    h.is_at("Heel 0.2.0");
    h.is_installed();
    h.heel(0, "update");
    h.has("up to date");
    // The git of one that was killed goes on alone.
    forgets(&h, &["moves", "goes-on"]);
    h.changes_and_releases("v0.3.0");
    let update = starts_to_update(&h, &[]);
    until("it moves", || h.has_file("moves"));
    update.gets("KILL");
    assert_ne!(update.ends(), 0);
    for other in [&["update"][..], &["uninstall", "--yes"]] {
        h.exits(1, &[&[&path, &h.own_program(), other[0], &clone], &other[1..]].concat()[..]);
        h.has(&format!("is at work on {clone}, so nothing was changed"));
    }
    h.write("goes-on", "");
    until("git has moved it", || h.head() == h.newest_in_short());
    h.heel(0, "update");
    h.is_at("Heel 0.3.0");
    h.is_installed();
}

/// Such as by an uninstall of 0.4.0, which knows no lock. An empty folder in its place would look like somebody else's to get.sh.
#[test]
fn an_update_makes_no_clone_that_was_taken_away() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    h.changes_the_program("changed");
    h.releases("v0.2.0");
    h.publishes_the_newest();
    let fails = format!("case \"$*\" in *SHA256SUMS*) : >'{}'; {}; exit 7 ;; esac", h.at("fetches"), waits(&h));
    h.tool("curl", &format!("#!/bin/sh\n{fails}\nexec '{}' \"$@\"\n", root().join("tests/fakes/curl").display()));
    let update = starts_to_update(&h, &[]);
    until("it fetches the program", || h.has_file("fetches"));
    fs::rename(&h.clone, h.at("away")).unwrap();
    h.write("goes-on", "");
    assert_eq!(update.ends(), 1);
    h.has("the download failed");
    assert!(!fs::exists(&h.clone).unwrap(), "{}", h.out());
}

/// Git goes on then, and ends well. But the old file stays. If it was only changed, the next update calls that a change of the user's.
#[test]
fn what_git_couldnt_replace_is_said() {
    let h = heel();
    for (follows, file) in [("main", "docs/one.md"), ("release", "docs/two.md")] {
        h.write(format!("source/{file}"), "old\n");
        h.git("source", "add -A");
        h.changes_and_releases(&format!("v0.1.{}", follows.len()));
        h.installs(0, "--main");
        h.heel(0, &format!("update --{follows}"));
        h.lacks("unable to");
        fs::remove_file(h.at(&format!("source/{file}"))).unwrap();
        h.git("source", "add -A");
        h.changes_and_releases(&format!("v0.2.{}", follows.len()));
        let was_tried = with_no_writing_to(&[&h.at("heel/docs")], || {
            h.heel(0, "update");
            h.has_all(&["updated to", &format!("unable to unlink '{file}'")]);
        });
        if was_tried {
            fs::remove_file(h.at(&format!("heel/{file}"))).unwrap();
        }
    }
    h.write("source/docs/three.md", "old\n");
    h.git("source", "add -A");
    h.changes_and_releases("v0.3.0");
    h.heel(0, "update");
    h.write("source/docs/three.md", "new\n");
    h.changes_and_releases("v0.4.0");
    let was_tried = with_no_writing_to(&[&h.at("heel/docs")], || {
        h.heel(0, "update");
        h.has_all(&["updated to", "unable to unlink", "docs/three.md"]);
    });
    if was_tried {
        h.heel(1, "update");
        h.has("has changes of your own");
    }
}

/// As one that somebody ended, or the system did: "see above" would have nothing above it.
#[test]
fn a_git_that_fails_without_a_word_is_named() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "--main");
    h.changes();
    let fails = "case \" $* \" in *\" merge \"*) exit 7 ;; esac";
    h.tool("git", &format!("#!/bin/sh\n{fails}\nexec '{}' \"$@\"\n", h.real("git")));
    h.exits(1, [&h.with_bin(), &h.at("heel/bin/heel"), "update"]);
    h.has_all(&["it ended with status 7, without a word", &format!("couldn't update main in {}: see above", h.clone)]);
}

// --- Odd ones ---

#[test]
fn a_tag_called_main_is_in_nobodys_way() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "--main");
    h.in_git("tag main");
    h.changes();
    h.heel(0, "update");
    h.has("updated to Heel 0.1.0 and 1 commit since");
    h.changes();
    h.heel(0, "update --main");
    h.has("updated to Heel 0.1.0 and 2 commits since");
    assert_eq!(h.in_git("symbolic-ref HEAD"), "refs/heads/main");
}

/// At a release that only has its tag here, where GitHub answers curl and not git, as without one's ssh key.
#[test]
fn what_git_cant_ask_is_no_commit_of_the_users() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    h.on_a_branch_that_goes(|| h.changes_and_releases("v0.2.0"));
    h.heel(0, "update");
    h.is_at("Heel 0.2.0");
    h.git("heel", ["remote", "set-url", "origin", &h.at("gone")]);
    h.heel(1, "update");
    let switch = format!("couldn't switch {} to v0.2.0: see above", h.clone);
    h.has_all(&["does not appear to be a git repository", &switch]);
    h.lacks("on no branch");
}

#[test]
fn main_at_a_version_without_a_program_is_no_work_of_the_users() {
    let h = heel();
    h.installs(0, "--main");
    h.releases("v0.1.0");
    h.heel(0, "update --release");
    let was = h.head();
    // A merge brought that one to GitHub's main.
    h.git("source", "checkout -q -b topic");
    h.changes_the_program("topic");
    h.git("source", "checkout -q main");
    h.write("source/other", "x\n");
    h.git("source", "add -A");
    h.changes();
    h.git("source", "merge -q --no-ff -m merge topic");
    h.in_git("fetch -q origin");
    let topic = h.git("source", "rev-parse topic");
    h.in_git(&format!("branch -q -f main {topic}"));
    h.heel(1, "update --main");
    let why =
        "is at a version whose program isn't there yet, so nothing was changed. Run heel update --main again in a few minutes";
    h.has(&format!("main in {} {why}", h.clone));
    h.lacks("GitHub's main hasn't");
    assert_eq!(h.head(), was);
    h.publishes_the_newest();
    h.heel(0, "update --main");
    assert_eq!(h.head(), h.newest_in_short());
}

/// What they have can't be changed any more: how 0.4.0 updates is in tests/update-of-0.4.0.sh, as it was released.
#[test]
fn an_update_by_0_4_0_gets_here() {
    let h = heel();
    h.releases("v0.4.0");
    h.installs(0, "");
    fs::remove_file(h.at("fake/calls")).unwrap();
    let by_0_4_0 = |status: i32, words: &[&str]| {
        let script =
            r#"die() { echo "heel: $*" >&2; exit 1; }; wrong() { die "$2"; }; set -euo pipefail; source "$1"; update "${@:2}""#;
        let released = here("tests/update-of-0.4.0.sh");
        h.exits(status, &[&["bash", "-c", script, "_", &released, &h.clone], words].concat()[..]);
    };
    // It waits for the new version's program.
    h.adds("source/dashboard/src/settings/logic/catalog.rs", "// changed");
    h.changes_and_releases("v0.5.0");
    by_0_4_0(1, &[]);
    h.has_all(&["isn't published yet", "nothing was changed"]);
    h.is_at("Heel 0.4.0");
    h.publishes_the_newest();
    by_0_4_0(0, &[]);
    h.has("updated to Heel 0.5.0, from: Heel 0.4.0");
    h.is_at("Heel 0.5.0");
    let programs: Vec<String> = names(h.bin()).into_iter().filter(|name| name.starts_with("heel-")).collect();
    assert_eq!(programs, [format!("heel-{}", h.key_of(&h.clone))]);
    // And those who followed main.
    h.changes_the_program("again");
    h.publishes_the_newest();
    by_0_4_0(0, &["--main"]);
    h.has("updated to Heel 0.5.0 and 1 commit since");
    assert_eq!(h.branch(), "main");
    h.changes();
    h.heel(0, "update");
    h.has("updated to");
    h.heel(0, "update --release");
    h.is_at("Heel 0.5.0");
}

#[test]
fn the_newest_program_from_before_helps_out() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    let (own, zeros, fs_) = (h.own_program(), format!("{}/heel-000000000000", h.bin()), format!("{}/heel-ffffffffffff", h.bin()));
    let puts_both = || {
        for file in [&zeros, &fs_] {
            let name = file.rsplit('-').next().unwrap();
            h.script(file, &format!("#!/bin/sh\n[ $# -eq 1 ] || echo \"{name} did it\"\n"));
        }
        h.tells(["touch", "-t", "202001010000", &zeros]);
    };
    puts_both();
    h.heel(0, "update");
    h.lacks("did it");
    h.passes([&h.at("heel/dashboard/fetch.sh")]);
    [&zeros, &fs_].iter().for_each(|file| h.is_gone(file));
    puts_both();
    fs::rename(&own, h.at("own")).unwrap();
    h.heel(0, "update");
    h.has("ffffffffffff did it");
    // Some have those set.
    let heel = h.at("heel/bin/heel");
    h.passes(["CLICOLOR=1", "CLICOLOR_FORCE=1", "QUOTING_STYLE=shell-always", &heel, "update"]);
    h.has("ffffffffffff did it");
    h.tells(["touch", "-t", "201901010000", &fs_]);
    h.heel(0, "update");
    h.has("000000000000 did it");
    // One that doesn't start, as in a home that has moved to another kind of computer.
    [&zeros, &fs_].iter().for_each(|file| fs::remove_file(file).unwrap());
    h.script(&own, "no program");
    h.heel(1, "update");
    let anew = format!("To get it anew: rm {own}, then run this again: heel update");
    h.has(&format!("Heel's program doesn't run on this computer. {anew}"));
    h.lacks("ok  ");
    fs::remove_file(&own).unwrap();
    h.heel(0, "update");
    h.has("up to date");
}

/// The Mac's tar ends once it has every file. On a busy machine git is still writing the padding behind them then, and into a pipe that
/// nobody reads any more it fails.
#[test]
fn an_update_doesnt_fail_by_the_end_of_an_archive() {
    let h = heel();
    h.releases("v0.1.0");
    h.installs(0, "");
    h.changes_and_releases("v0.2.0");
    let into_a_pipe = r#"[[ " $* " != *" archive "* || " $* " == *" -o "* || ! -p /dev/stdout ]] || exit 141"#;
    h.tool("git", &format!("#!/usr/bin/env bash\n'{}' \"$@\" || exit\n{into_a_pipe}\n", h.real("git")));
    h.exits(0, [&h.with_bin(), &h.at("heel/bin/heel"), "update"]);
    h.is_at("Heel 0.2.0");
}
