//! What goes out only after its quick checks: `tools before-push`, the hook that calls it, and which checks go with a change.

use crate::check::{root, until, Check};
use std::fs;
use std::path::Path;

/// A repository with the real tools, four scripts and a test for each, on feat/x. The panes' program is a stand-in.
fn made_up() -> Check {
    let c = Check::new();
    let made = c.t.join("made");
    c.passes(["git", "init", "-q", &c.at("made")]);
    c.cd(&made);
    c.passes("git symbolic-ref HEAD refs/heads/main");
    for name in ["run.sh", "lib.sh", "before-push.sh", "try.sh"] {
        c.script(c.t.join("made/tests").join(name), &fs::read_to_string(root().join("tests").join(name)).expect("it's there"));
    }
    script(&c, "tools/run.sh", &format!("exec '{}' \"$@\"", c.tools()));
    c.write("made/dashboard/binary.sh", "program=\"$(cd \"$(dirname \"${BASH_SOURCE[0]}\")\" && pwd)/bin/none\"\n");
    script(
        &c,
        "dashboard/fetch.sh",
        r##"mkdir -p dashboard/bin; printf "#!/bin/sh\n" >dashboard/bin/none; chmod +x dashboard/bin/none"##,
    );
    script(&c, "tests/stand-in.sh", "echo /bin/ls");
    c.write("made/.gitignore", "/dashboard/bin/\n/dashboard/target/\n");
    script(&c, "bin/apple.sh", "echo from apple");
    script(&c, "bin/pear.sh", r#""$(dirname "$0")/apple.sh""#);
    script(&c, "bin/plum.sh", "echo from plum");
    a_test(&c, "apple", r#"[[ $("$root/bin/apple.sh") == *apple ]] || fail "apple is wrong""#);
    a_test(&c, "plum", r#"[[ $("$root/bin/plum.sh") == *plum ]] || fail "plum is wrong""#);
    a_test(&c, "all", r#"! grep forbidden "$root"/bin/* || fail "a forbidden word""#);
    saves(&c, "first");
    c.passes(["git", "remote", "add", "origin", &c.at("other.git")]);
    c.passes(["git", "init", "-q", "--bare", &c.at("other.git")]);
    c.passes("git push -q origin main");
    c.passes("git checkout -q -b feat/x");
    fs::create_dir(c.t.join("tmp")).expect("can't make it");
    c.set("TMPDIR", c.at("tmp"));
    c.passes("tests/before-push.sh --install");
    assert_eq!(c.out(), "");
    c.set("CLAUDECODE", "1");
    c
}

/// A command in the made-up repository, or by its whole path.
fn script(c: &Check, name: impl AsRef<Path>, text: &str) {
    c.script(c.t.join("made").join(name), &format!("#!/usr/bin/env bash\n{text}\n"));
}

/// A test file with one check, which does that.
fn a_test(c: &Check, name: &str, does: &str) {
    let text = format!(
        "# shellcheck source=tests/lib.sh\nsource \"$(dirname \"$0\")/lib.sh\"\nworks() {{\n  {does}\n}}\ncheck works\nfinish"
    );
    script(c, format!("tests/test-{name}.sh"), &text);
}

fn saves(c: &Check, message: &str) {
    c.passes("git add -A");
    c.passes(["git", "commit", "-q", "-m", message]);
}

/// A script that says that, in a commit of its own.
fn commits(c: &Check, name: &str, text: &str) {
    script(c, name, text);
    saves(c, &format!("{name}: {text}"));
}

/// apple.sh with a mistake that its test finds.
fn a_mistake(c: &Check) {
    commits(c, "bin/apple.sh", "echo from a tree");
}

/// That is at the remote, or nothing.
#[track_caller]
fn there(c: &Check, branch: &str, commit: &str) {
    let said = c.asks(["git", "ls-remote", &c.at("other.git"), &format!("refs/heads/{branch}")]);
    assert_eq!(said.split('\t').next(), Some(commit), "{branch}");
}

const PUSH: &str = "git push origin feat/x";

#[test]
fn one_that_fails_does_not_go_out() {
    let c = made_up();
    a_mistake(&c);
    let short = c.short("HEAD");
    c.exits(1, PUSH);
    for text in
        ["FAIL  apple: works", "apple is wrong", &format!("Not pushed: {short} failed its quick checks"), "tests/before-push.sh"]
    {
        c.has(text);
    }
    c.lacks("ok    "); // the one who reads this is told only what's wrong
    there(&c, "feat/x", "");
    commits(&c, "bin/apple.sh", "echo from apple # again");
    c.passes(PUSH);
    c.has("passed its quick checks, with main at");
    there(&c, "feat/x", &c.commit("HEAD"));
}

/// How that is done is in at_github.rs. Main and tags go out as they did.
#[test]
fn all_checks_at_github_come_before_the_push() {
    let c = made_up();
    script(
        &c,
        "tests/try.sh",
        r#"echo "tried $(git log -1 --format=%s "$1") for $2"; [[ $(git log -1 --format=%s "$1") != bad ]]"#,
    );
    saves(&c, "good");
    let good = c.commit("HEAD");
    c.passes(PUSH);
    c.has("tried good for origin");
    there(&c, "feat/x", &good);
    script(&c, "bin/apple.sh", "echo from apple # new");
    saves(&c, "bad");
    let head = c.short("HEAD");
    c.exits(1, PUSH);
    c.has(&format!("Not pushed: {head} has not passed all checks at GitHub"));
    there(&c, "feat/x", &good);
    // A branch of a try is there to be checked. A mistake here ends it before.
    let tried = c.asks("tools tried --commit HEAD");
    c.passes(["git", "push", "origin", &format!("{tried}:refs/heads/try/{head}-1800000000")]);
    c.lacks("tried");
    c.passes("git push origin HEAD:main");
    c.lacks("tried");
    // Nothing else goes out under such a name.
    for name in [
        "try/some",
        &format!("try/{head}"),
        &format!("try/{head}-1"),
        &format!("try/{head}-1800000001/x"),
        "try/1234567-1800000000",
    ] {
        c.exits(1, ["git", "push", "origin", &format!("{tried}:refs/heads/{name}")]);
        c.has(&format!("Give {name} another name"));
        there(&c, name, "");
    }
    c.exits(1, ["git", "push", "origin", &format!("HEAD:refs/heads/try/{}-1800000000", c.short("HEAD~1"))]);
    c.has("another name");
    c.passes(["git", "push", "origin", "--delete", &format!("try/{head}-1800000000")]);
    a_mistake(&c);
    c.exits(1, PUSH);
    c.lacks("tried");
}

/// Over https git would push it, as it looks the name up again after the hook.
#[test]
fn a_commit_made_meanwhile_does_not_go_out() {
    let c = made_up();
    script(&c, "tests/try.sh", "git commit -q --allow-empty -m meanwhile");
    saves(&c, "good");
    let (good, short) = (c.commit("HEAD"), c.short("HEAD"));
    c.exits(1, PUSH);
    let said = c.out();
    let now = c.short("HEAD");
    assert!(said.contains(&format!("Not pushed: {short} was checked, but feat/x is at {now} by now")), "{said}");
    there(&c, "feat/x", "");
    // Not by a name that moves, it's as good as ever.
    c.passes(["git", "push", "origin", &format!("{good}:refs/heads/feat/x")]);
    there(&c, "feat/x", &good);
}

#[test]
fn the_commit_counts_and_not_the_folder() {
    let c = made_up();
    a_mistake(&c);
    script(&c, "bin/apple.sh", "echo from apple");
    c.exits(1, PUSH);
    c.has("FAIL  apple: works");
    saves(&c, "fixed");
    script(&c, "bin/apple.sh", "echo from a tree");
    c.write("made/bin/not-added.sh", "forbidden\n");
    fs::create_dir_all(c.t.join("made/docs/deep")).expect("can't make it");
    c.cd("docs/deep"); // from any folder
    c.passes(PUSH);
    there(&c, "feat/x", &c.commit("HEAD"));
    // Another branch than the one that's checked out.
    c.passes("git branch -q feat/y main");
    c.passes("git push origin feat/y");
    there(&c, "feat/y", &c.commit("main"));
}

#[test]
fn it_is_checked_with_main_merged_in() {
    let c = made_up();
    commits(&c, "bin/new.sh", "echo strange");
    c.passes(["git", "worktree", "add", "-q", &c.at("main"), "main"]);
    // on_main: that there, pushed as in a terminal.
    let on_main = |what: &dyn Fn()| {
        c.cd(c.t.join("main"));
        what();
        saves(&c, "main's");
        c.passes("git push --no-verify -q origin main");
        c.cd(c.t.join("made"));
    };
    let a_strange_word = || {
        let text = c.text("made/tests/test-all.sh").replace("grep forbidden", "grep strange").replace("a forbidden", "a strange");
        c.write("main/tests/test-all.sh", text);
    };
    on_main(&a_strange_word);
    c.exits(1, PUSH);
    c.has("a strange word");
    commits(&c, "bin/new.sh", "echo known");
    c.passes(PUSH);
    on_main(&|| c.script("main/bin/plum.sh", "#!/usr/bin/env bash\necho from plum # main\n"));
    commits(&c, "bin/plum.sh", "echo from plum # mine");
    c.exits(1, PUSH);
    let said = c.out();
    let head = c.short("HEAD");
    assert!(said.contains(&format!("can't be merged into {head}, because of bin/plum.sh. Merge main")), "{said}");
}

#[test]
fn one_that_has_passed_is_not_checked_again() {
    let c = made_up();
    commits(&c, "bin/apple.sh", "echo from apple # new");
    c.passes("tests/before-push.sh");
    c.lacks("already");
    let head = c.short("HEAD");
    c.passes(PUSH);
    c.has(&format!("{head} has passed its quick checks already"));
    a_mistake(&c);
    c.exits(1, "tests/before-push.sh");
    c.exits(1, "tests/before-push.sh");
}

#[test]
fn only_claudes_pushes_of_branches_are_held() {
    let c = made_up();
    a_mistake(&c);
    c.passes("git tag v1");
    c.passes("git push origin v1");
    c.set("CLAUDECODE", ""); // in a terminal
    c.passes(PUSH);
    there(&c, "feat/x", &c.commit("HEAD"));
    c.set("CLAUDECODE", "1");
    c.passes("git push origin --delete feat/x");
    there(&c, "feat/x", "");
    // A commit from before there was such a script, in the same clone.
    c.passes("git rm -q tests/before-push.sh");
    c.passes("git commit -q -m older");
    c.passes(PUSH);
}

#[test]
fn it_is_there_in_every_worktree_and_leaves_other_hooks_alone() {
    let c = made_up();
    let hook = c.t.join("made/.git/hooks/pre-push");
    c.passes(["git", "worktree", "add", "-q", "-b", "feat/y", &c.at("other"), "main"]);
    c.cd(c.t.join("other"));
    c.script("other/bin/apple.sh", "#!/usr/bin/env bash\necho from a tree\n");
    saves(&c, "a mistake");
    c.exits(1, "git push origin feat/y");
    c.has("FAIL  apple: works");
    c.cd(c.t.join("made"));
    // As .claude/settings.json has it. It sets nothing that would hold for other repos.
    let settings = root().join(".claude/settings.json").to_string_lossy().into_owned();
    let command = c.asks(["jq", "-r", ".hooks.SessionStart[0].hooks[0].command", &settings]);
    assert_eq!(c.asks(["jq", "-c", "keys", &settings]), r#"["hooks"]"#);
    fs::remove_file(&hook).expect("it was there");
    c.set("CLAUDE_PROJECT_DIR", c.at("made"));
    c.passes(["sh", "-c", &command]);
    c.passes(["test", "-x", &hook.to_string_lossy()]);
    c.exits(1, "git config --get core.hooksPath");
    c.write(&hook, "echo mine\n");
    c.passes("tests/before-push.sh --install");
    c.has("run tests/before-push.sh before each push");
    assert_eq!(c.text(&hook), "echo mine\n");
    fs::remove_file(&hook).expect("it was there");
    c.passes(["git", "config", "core.hooksPath", &c.at("theirs")]);
    c.passes("tests/before-push.sh --install");
    c.has("before each push");
    assert!(!hook.exists() && !c.has_file("theirs"), "a hook was written");
}

#[test]
fn the_nearest_checks_come_first() {
    let c = made_up();
    commits(&c, "bin/apple.sh", "echo from apple # new");
    let picks = |since: &str, main: &str| c.asks(["tools", "touched", since, main]);
    assert_eq!(picks("main", "main"), "all:works\napple:works");
    // What was there before the last push has had its turn, and what came from main too.
    commits(&c, "bin/plum.sh", "echo from plum # new");
    assert_eq!(picks("HEAD~1", "main"), "all:works\nplum:works");
    assert_eq!(picks("main", "HEAD~1"), "all:works\nplum:works");
    c.write("made/README.md", "apple and plum\n");
    saves(&c, "docs");
    assert_eq!(picks("HEAD~1", "main"), "all:works");
    c.write("made/dashboard/src/main.rs", "fn apple() {}\n");
    saves(&c, "rust");
    assert!(picks("HEAD~1", "main").contains("rust\nall:works"), "{}", c.out());
    // The one that is named like it, and then the one that it has the words of.
    c.write("made/dashboard/src/plum/mod.rs", "// what\nfn apple() { is(wrong, apple) }\n");
    saves(&c, "rust with a name");
    assert_eq!(picks("HEAD~1", "main"), "rust\nall:works\nplum:works\napple:works");
    // The tests of that Rust run the scripts, where it has such tests.
    for (file, goes) in [
        ("bin/before.sh", false),
        ("dashboard/tests/real/quiet.rs", true),
        ("bin/guard.sh", true),
        ("bin/heel", true),
        ("install.sh", true),
        ("skills/heel-watch/hook.sh", true),
        ("skills/heel-watch/SKILL.md", true),
        ("herdr-plugin.toml", true),
        ("docs/developing.md", false),
        ("tests/fakes/gh", true),
        ("get.sh", false),
    ] {
        c.write(c.t.join("made").join(file), "echo\n");
        saves(&c, file);
        assert_eq!(picks("HEAD~1", "main").contains("rust\nall:works"), goes, "{file}: {}", c.out());
    }
}

#[test]
fn after_a_change_of_the_tools_all_of_theirs_are_near() {
    let c = made_up();
    for name in ["as-merged", "release", "run"] {
        a_test(&c, name, "true");
    }
    saves(&c, "checks of the tools");
    let picks = || c.asks("tools touched HEAD~1 HEAD~1");
    c.write("made/tools/src/tried.rs", "fn apple() {}\n");
    saves(&c, "tried");
    assert_eq!(picks(), "tools\nall:works\nas-merged:works\nrelease:works\nrun:works");
    c.write("made/.github/workflows/release.yml", "on: push\n");
    saves(&c, "a workflow");
    assert_eq!(picks(), "all:works\nrelease:works\nas-merged:works\nrun:works");
    // And none of them after a change of Heel, whatever words they share.
    commits(&c, "bin/apple.sh", "true works root lib.sh finish");
    assert_eq!(picks(), "all:works\napple:works");
}

/// git does that by itself where a branch is merged by its path.
#[test]
fn a_message_names_no_home_folder() {
    let c = made_up();
    script(&c, "bin/apple.sh", "echo from apple # new");
    saves(&c, &format!("Merge branch 'feat/y' of {}/worktrees/feat-y into feat/x", c.at("home")));
    let first = c.short("HEAD");
    script(&c, "bin/pear.sh", "echo from pear");
    saves(&c, "more of it");
    c.exits(1, PUSH);
    c.has("these messages name your home folder");
    c.has(&format!("{first} Merge branch 'feat/y'"));
    c.lacks("more of it");
    there(&c, "feat/x", "");
    c.passes("git reset -q --soft main");
    c.passes("git commit -q -m 'the same\n\nIt was in ~/worktrees before.'");
    c.passes(PUSH);
    there(&c, "feat/x", &c.commit("HEAD"));
}

/// Such as those that a lead shows in a pull request. They have no history with main, whose files they don't have either.
#[test]
fn pictures_go_out_as_they_are() {
    let c = made_up();
    let first = c.asks("git commit-tree HEAD^{tree} -m pictures");
    let push = |commit: &str| c.passes(["git", "push", "origin", &format!("{commit}:refs/heads/screenshots")]);
    push(&first);
    c.has("like a branch of pictures");
    there(&c, "screenshots", &first);
    let more = c.asks(["git", "commit-tree", "HEAD^{tree}", "-p", &first, "-m", "more"]);
    push(&more);
    there(&c, "screenshots", &more);
    c.passes("git checkout -q --orphan alone");
    c.passes("git rm -rqf .");
    c.write("made/picture", "one\n");
    saves(&c, "alone");
    c.passes("git push origin alone");
}

#[test]
fn the_remote_can_have_any_name() {
    let c = made_up();
    c.passes("git remote rename origin github");
    a_mistake(&c);
    c.exits(1, "git push github feat/x");
    c.has("FAIL  apple: works");
    commits(&c, "bin/apple.sh", "echo from apple # new");
    c.passes("git push github feat/x");
    there(&c, "feat/x", &c.commit("HEAD"));
    c.passes("git update-ref -d refs/remotes/github/main");
    c.passes("git config --unset-all remote.github.fetch");
    commits(&c, "bin/apple.sh", "echo from apple # newer");
    c.passes("git push github feat/x");
    c.has("no remote here has a main");
}

/// Whether a process with that number runs.
fn runs(c: &Check, number: &str) -> bool {
    c.run(["kill", "-0", number]) == 0
}

/// A busy machine holds no push up. But what has failed by then has failed.
#[test]
fn what_takes_too_long_is_left_to_ci_and_named() {
    let c = made_up();
    // It lets nobody look into its folder at that moment.
    let leaves = format!(
        r#"left=$(mktemp -d "$TMPDIR/left.XXXXXX"); echo "$left" >'{}'; mkdir -p "$left/none/in"; chmod 000 "$left/none""#,
        c.at("made-there")
    );
    a_test(&c, "apple", &format!("echo $$ >'{}'; {leaves}; sleep 60", c.at("runs")));
    a_test(&c, "plum", "sleep 0");
    saves(&c, "a slow one");
    c.set("HEEL_LIMIT", "6");
    c.passes(PUSH);
    c.has("note  not finished in the time, and left to GitHub: apple:works");
    c.has("2 of the 3 checks that go with the change");
    c.lacks("already");
    there(&c, "feat/x", &c.commit("HEAD"));
    assert!(!runs(&c, c.text("runs").trim()), "the check goes on");
    let left = c.text("made-there");
    assert!(!left.trim().is_empty() && !Path::new(left.trim()).exists(), "a folder of a test that was ended is left: {left}");
    c.passes("tests/before-push.sh");
    c.lacks("already"); // so it's still not taken for passed
    a_test(&c, "plum", "fail 'plum is broken'");
    saves(&c, "broken");
    c.exits(1, PUSH);
    c.has("FAIL  plum: works");
    c.lacks("FAIL  apple");
}

/// As on a machine that's too busy just then.
#[test]
fn what_fails_once_gets_a_second_try() {
    let c = made_up();
    let tries = c.at("tries");
    a_test(&c, "apple", &format!("echo x >>'{tries}'; (( $(wc -l <'{tries}') > 1 )) || fail 'too slow'"));
    saves(&c, "a slow one");
    c.passes(PUSH);
    c.has("passed only at the second try: apple:works");
    assert_eq!(c.text("tries").lines().count(), 2);
    a_test(&c, "apple", &format!("echo x >>'{tries}'; fail 'broken'"));
    saves(&c, "broken");
    c.exits(1, PUSH);
    c.has("FAIL  apple: works");
    assert_eq!(c.text("tries").lines().count(), 4);
}

/// It did fail, and nothing says that it can pass.
#[test]
fn a_second_try_without_time_is_no_pass() {
    let c = made_up();
    let tries = c.at("tries");
    a_test(&c, "apple", &format!("echo x >>'{tries}'; (( $(wc -l <'{tries}') % 2 == 0 )) || fail 'too slow'; sleep 60"));
    saves(&c, "slower still");
    c.set("HEEL_LIMIT", "5");
    c.exits(1, PUSH);
    c.has("FAIL  apple: works");
    c.has("note  the second try had no time for apple:works");
    c.lacks("passed its");
    there(&c, "feat/x", "");
}

/// As cleanup.sh --later does, which waits for its lead with herdr.
#[test]
fn a_process_in_a_group_of_its_own_ends_too() {
    let c = made_up();
    script(&c, "bin/later.sh", r#"sleep 60 & echo "$$ $!" >"$1"; wait"#);
    let file = c.at("runs");
    a_test(
        &c,
        "apple",
        &format!("set -m; nohup \"$root/bin/later.sh\" '{file}' >/dev/null 2>&1 & until [[ -s '{file}' ]]; do sleep 0.1; done"),
    );
    saves(&c, "one that stays");
    c.passes(PUSH);
    c.has("passed its quick checks");
    let both = c.text("runs");
    assert_eq!(both.split_whitespace().count(), 2);
    for one in both.split_whitespace() {
        assert!(!runs(&c, one), "it goes on, or what it started: {both}");
    }
}

#[test]
fn what_has_failed_counts_also_if_the_run_never_ends() {
    let c = made_up();
    script(&c, "tests/run.sh", "echo 'FAIL  apple: works'; sleep 60");
    saves(&c, "a run that hangs");
    c.set("HEEL_LIMIT", "1");
    c.exits(1, PUSH);
    c.has("FAIL  apple: works");
    script(&c, "tests/run.sh", "sleep 60");
    saves(&c, "another");
    c.passes(PUSH);
    c.has("left to GitHub: tests/run.sh itself");
}

#[test]
fn after_a_while_none_begins() {
    let c = made_up();
    a_mistake(&c);
    c.set("HEEL_SECONDS", "0");
    c.passes(PUSH);
    c.has("0 of the 2 checks that go with the change");
}

/// A check that goes on in a folder that is gone would find the real gh.
#[test]
fn stopped_it_leaves_nothing_running() {
    let c = made_up();
    // The check itself, its temp folder, that of the run, and that of all.
    a_test(&c, "apple", &format!("echo \"$$ $T $check_ready $root\" >'{}'; sleep 60", c.at("runs")));
    saves(&c, "a slow one");
    for signal in ["TERM", "HUP"] {
        c.write("runs", "");
        let push = c.starts("tests/before-push.sh");
        until("the check runs", || c.text("runs").ends_with('\n'));
        let said = c.text("runs");
        let (id, folders) = said.trim().split_once(' ').expect("it's both");
        let folders: Vec<&str> = folders.split(' ').collect();
        assert!(folders.len() == 3 && folders.iter().all(|folder| Path::new(folder).is_dir()), "{said}");
        assert!(runs(&c, id), "it doesn't run");
        push.gets(signal);
        assert_eq!(push.ends(), 1, "it said that all is well");
        assert!(!runs(&c, id), "the check goes on");
        for folder in folders {
            assert!(!Path::new(folder).exists(), "{folder} is left");
        }
    }
}

/// All that finds processes or ends them, so that no mistake can reach a real one from here. The ones that ps knows are made up, and
/// their numbers are higher than any system's. HERE is the folder of the run.
const PROCESSES: &str = "\
999999901 1 999999901 S /Applications/Browser --open https://example.com
999999902 999999901 999999901 S its child
999999903 1 999999903 S vi /x/notes
999999904 1 999999904 S vi /before-push.abc/notes
999999905 1 999999905 S vi /before-push.0123456789/notes
999999906 1 999999906 Z HERE/repo/zombie.sh
999999907 1 999999907 S bash HERE/repo/later.sh
999999908 999999907 999999907 S sleep 60
999999909 1 999999909 S vi HERE.old/notes
";

fn stand_ins(c: &Check) {
    c.write("processes", PROCESSES);
    let here = r#"here=$(echo "$TMPDIR"/before-push.*)"#;
    script(c, c.t.join("bin/ps"), &format!("{here}; sed \"s|HERE|$here|\" '{}'", c.at("processes")));
    script(c, c.t.join("bin/kill"), &format!("echo \"$*\" >>'{}'", c.at("ended")));
    for tool in ["pkill", "killall"] {
        script(c, c.t.join("bin").join(tool), &format!("echo \"{tool} $*\" >>'{}'", c.at("ended")));
    }
    c.set("PATH", format!("{}:{}", c.at("bin"), c.asks("sh -c 'echo \"$PATH\"'")));
}

#[test]
fn nothing_is_ended_but_what_goes_by_its_own_folder() {
    let c = made_up();
    commits(&c, "bin/apple.sh", "echo from apple # again");
    stand_ins(&c);
    c.passes("tests/before-push.sh");
    let ended = c.text("ended");
    let of = |signal: &str| {
        let mut all: Vec<&str> = ended.lines().filter_map(|line| line.strip_prefix(signal)).collect();
        all.dedup();
        all
    };
    assert_eq!(of("-TERM"), [" 999999907 999999908"]);
    assert_eq!(of("-KILL"), [" 999999907 999999908"]);
    assert_eq!(ended.lines().filter(|line| !line.starts_with('-')).count(), 0, "{ended}");
    assert_eq!(fs::read_dir(c.t.join("tmp")).expect("it's there").count(), 0, "its folder is left");
}

#[test]
fn without_a_folder_it_stops_and_ends_nothing() {
    let c = made_up();
    commits(&c, "bin/apple.sh", "echo from apple # again");
    stand_ins(&c);
    c.set("TMPDIR", c.at("nowhere"));
    for push in ["tests/before-push.sh", PUSH] {
        c.exits(1, push);
        c.has(&format!("no folder can be made in {}", c.at("nowhere")));
        c.lacks("passed its");
        assert!(!c.has_file("ended"), "it ended something: {}", c.text("ended"));
    }
    there(&c, "feat/x", "");
}
