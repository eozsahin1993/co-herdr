//! `tools test`, which is tests/run.sh, and lib.sh's `check`, with test files made up here: in parts, as in CI, every check runs once,
//! and nothing that goes wrong is lost. And that the made-up gh and herdr let no mistake through that the real ones would stop.

use crate::check::{files, root, Check};
use std::fs;

/// The two of them in a folder of their own, with programs that need no building.
fn made_up() -> Check {
    let c = Check::new();
    fs::create_dir_all(c.t.join("made/tests/fakes")).expect("can't make it");
    c.write("made/tests/lib.sh", fs::read(root().join("tests/lib.sh")).expect("it's there"));
    c.write("made/dashboard/binary.sh", "program=/bin/ls\n");
    c.script("made/tests/stand-in.sh", "#!/bin/sh\necho /bin/ls\n");
    c.cd(c.t.join("made"));
    c
}

/// tests/test-<name>.sh, with these checks. Each writes down that it ran, and then does that.
fn a_test(c: &Check, name: &str, does: &str, checks: &str) {
    let ran = c.at("ran");
    let one = |check: &str| format!("{check}() {{ echo \"{name} {check}\" >>'{ran}'; {does}; }}\n");
    let functions: String = checks.split(' ').map(one).collect();
    let calls: String = checks.split(' ').map(|check| format!("check {check}\n")).collect();
    c.write(format!("made/tests/test-{name}.sh"), format!("source \"$(dirname \"$0\")/lib.sh\"\n{functions}{calls}finish\n"));
}

/// Those that ran since this was asked last, in order.
fn ran(c: &Check) -> Vec<String> {
    let mut ran: Vec<String> = c.text("ran").lines().map(str::to_owned).collect();
    ran.sort();
    c.write("ran", "");
    ran
}

#[test]
fn in_parts_every_check_runs_once() {
    let c = made_up();
    a_test(&c, "one", ":", "a b c d e f g");
    a_test(&c, "two", ":", "a");
    a_test(&c, "three", ":", "a b c");
    c.passes("tools test one two three");
    let all = ran(&c);
    assert_eq!(all.len(), 11);
    for parts in [1, 2, 4, 13] {
        for part in 0..parts {
            c.passes(format!("tools test --part {part}/{parts}"));
        }
        assert_eq!(ran(&c), all, "in {parts} parts");
    }
    // A new file, named nowhere.
    a_test(&c, "new", ":", "x y");
    for part in 0..3 {
        c.passes(format!("tools test --part {part}/3"));
    }
    let now = ran(&c);
    assert_eq!(now.len(), 13);
    assert!(all.iter().all(|one| now.contains(one)) && now.contains(&"new x".to_owned()), "{now:?}");
    for part in ["3/3", "4/3", "1", "x/2", "", "+0/2", "0/2/1"] {
        c.exits(2, ["tools", "test", "--part", part]);
    }
    c.exits(2, "tools test --part");
}

/// Though they are made only once for a whole run.
#[test]
fn each_check_has_repos_of_its_own() {
    let c = made_up();
    let looks_and_breaks = r#"equals "$(git rev-list --count main) $(git ls-remote origin | cut -f2 | paste -sd, -)" "1 HEAD,refs/heads/main"
    equals "$(git remote get-url origin) $(git rev-parse origin/HEAD)" "$T/origin.git $(git -C "$T/origin.git" rev-parse main)"
    git commit -q --allow-empty -m more && git push -q origin main main:other && rm -rf .git/config "$T/origin.git/objects""#;
    a_test(&c, "one", looks_and_breaks, "a b c");
    a_test(&c, "two", looks_and_breaks, "a");
    c.passes("HEEL_AT_ONCE=1 tools test one two");
    assert_eq!(ran(&c).len(), 4);
}

#[test]
fn a_failure_shows_in_its_own_part() {
    let c = made_up();
    a_test(&c, "one", ":", "a b");
    a_test(&c, "two", "fail 'not two'", "a");
    c.exits(1, "tools test one two");
    for text in ["ok    one: a", "ok    one: b", "      not two\nFAIL  two: a", "1 failed:\n  two: a"] {
        c.has(text);
    }
    let failed: i32 = (0..3).map(|part| c.run(format!("tools test --part {part}/3"))).sum();
    assert_eq!(failed, 1);
}

/// With stand-ins: a ShellCheck that finds each "echo badly", and a cargo that finds nothing.
#[test]
fn a_finding_of_shellcheck_fails_the_lints() {
    let c = made_up();
    let shellcheck = c.at("shellcheck");
    c.script(&shellcheck, "#!/usr/bin/env bash\n! grep -s 'echo badl[y]' \"${!#}\"\n");
    c.script("made/tests/shellcheck.sh", &format!("#!/bin/sh\necho '{shellcheck}'; echo 'note  it is another version' >&2\n"));
    c.write("made/bin/apple.sh", "echo well\n");
    c.write("made/bin/plum.sh", "echo badly\n");
    c.exits(1, "tools test --lints");
    c.has("ok    shellcheck: bin/apple.sh");
    c.has("1 failed:\n  shellcheck: bin/plum.sh");
    c.has("note  it is another version");
    c.write("made/bin/plum.sh", "echo well\n");
    c.passes("tools test --lints");
    c.has("ok    shellcheck: bin/plum.sh");
    // Every file in shell is looked at, wherever it is.
    let there = [
        "get.sh",
        "install.sh",
        "bin/heel",
        "skills/heel-watch/topic.sh",
        "tests/fakes/gh",
        "dashboard/fetch.sh",
        "tools/run.sh",
    ];
    there.iter().for_each(|file| c.write(c.t.join("made").join(file), "echo badly\n"));
    c.exits(1, "tools test --lints");
    there.iter().for_each(|file| c.has(&format!("FAIL  shellcheck: {file}")));
    // But what has several names only once, by its own.
    c.passes("ln -s plum.sh made/bin/pear.sh");
    c.exits(1, "tools test --lints");
    c.has("shellcheck: bin/plum.sh");
    c.lacks("bin/pear.sh");
    c.script("made/tests/shellcheck.sh", "#!/bin/sh\necho 'none can be got' >&2; exit 1\n");
    c.exits(1, "tools test --lints");
    c.has("none can be got\nFAIL  shellcheck");
}

/// The format, the lints and the tests of both, by a cargo that writes down what it's asked and where.
#[test]
fn the_lints_have_the_rust_of_both_folders() {
    let c = made_up();
    c.script("made/tests/shellcheck.sh", "#!/bin/sh\necho true\n");
    c.write("made/dashboard/Cargo.toml", "");
    c.write("made/tools/Cargo.toml", "");
    c.script(
        "bin/cargo",
        &format!("#!/bin/sh\necho \"${{PWD##*/}}: $*\" >>'{0}'; [ \"$1 $PWD\" != \"$(cat '{0}.bad')\" ]\n", c.at("asked")),
    );
    c.set("PATH", format!("{}:{}", c.at("bin"), c.asks("sh -c 'echo \"$PATH\"'")));
    c.passes("tools test --lints");
    let mut asked: Vec<String> = c.text("asked").lines().map(str::to_owned).collect();
    asked.sort();
    assert_eq!(
        asked,
        [
            "dashboard: clippy --quiet --locked --all-targets -- -D warnings",
            "dashboard: fmt --check",
            "dashboard: test --quiet --locked",
            "tools: clippy --quiet --locked --all-targets -- -D warnings",
            "tools: fmt --check",
            "tools: test --quiet --locked --bins",
        ]
    );
    c.write("asked.bad", format!("clippy {}\n", c.at("made/tools")));
    c.exits(1, "tools test --lints");
    c.has("ok    cargo clippy\n");
    c.has("1 failed:\n  cargo clippy of the tools");
}

/// As when memory runs out. The checks beside it are printed all the same.
#[test]
fn one_that_is_killed_counts_as_failed() {
    let c = made_up();
    let kills = r#"sh -c "echo \$PPID" >"$T/me"; kill -9 "$(ps -o ppid= -p "$(cat "$T/me")" | tr -d " ")""#;
    a_test(&c, "one", kills, "killed");
    a_test(&c, "two", ":", "a");
    // Its place is free again for the next: with one alone, too.
    c.exits(1, "HEEL_AT_ONCE=1 tools test one two");
    c.has("ok    two: a");
    c.has("it was killed\nFAIL  one: killed");
    c.has("1 failed:\n  one: killed");
}

#[test]
fn a_file_that_breaks_counts_as_failed() {
    let c = made_up();
    a_test(&c, "one", ":", "a");
    c.write("made/tests/test-two.sh", "nonsense(\n");
    for words in ["one two", "--part 0/2", "--part 1/2"] {
        c.exits(1, format!("tools test {words}"));
        c.has("FAIL  tests/test-two.sh: exited");
        c.has("nonsense");
    }
    c.exits(1, "tools test one two");
    c.has("ok    one: a");
    c.exits(1, "tools test gone");
    c.has("there is no test gone");
}

/// Its checks wouldn't be known, or not all of them.
#[test]
fn a_file_that_ends_without_finish_counts_as_failed() {
    let c = made_up();
    a_test(&c, "two", ":", "a");
    for end in ["", "exit 0\n"] {
        a_test(&c, "one", "fail 'not one'", "a");
        let text = c.text("made/tests/test-one.sh");
        c.write("made/tests/test-one.sh", text.strip_suffix("finish\n").expect("it has it").to_owned() + end);
        c.exits(1, "tools test one two");
        c.has("FAIL  tests/test-one.sh: ended without finish");
        c.has("ok    two: a");
        // Also when no check of it is in this part.
        for part in ["0/9", "8/9"] {
            c.exits(1, format!("tools test --part {part}"));
            c.has("tests/test-one.sh: ended without finish");
        }
    }
    a_test(&c, "one", ":", "a");
    c.passes("tools test one two");
}

#[test]
fn a_single_check_can_be_run() {
    let c = made_up();
    a_test(&c, "one", ":", "a b_c");
    a_test(&c, "two", ":", "a b");
    c.passes("tools test one:b_c two:a");
    c.has("ok    one: b c");
    c.has("ok    two: a");
    c.lacks("one: a");
    c.lacks("two: b");
    c.exits(1, "tools test one:a one:c");
    c.has("ok    one: a");
    c.has("FAIL  run.sh: there is no check one:c");
    // Without run.sh, all of a file, one after the other.
    c.passes("bash tests/test-one.sh");
    assert_eq!(c.out(), "ok    one: a\nok    one: b c");
}

/// Those in tests/checks/, by the same names: a cargo that says it has built a program, which is made up too.
#[test]
fn those_in_rust_are_run_beside_them() {
    let c = made_up();
    a_test(&c, "one", ":", "a");
    c.write("made/tests/checks/main.rs", "");
    c.write("made/tests/checks/one.rs", "");
    c.write("made/tests/checks/both_of_it.rs", "");
    let checks = c.at("checks");
    let says = format!(r#"{{"target":{{"name":"checks"}},"executable":"{checks}","fresh":true}}"#);
    c.script(
        "bin/cargo",
        &format!("#!/bin/sh\necho '{{\"target\":{{\"name\":\"heel-tools\"}},\"executable\":\"/bin/false\"}}'; echo '{says}'\n"),
    );
    c.set("PATH", format!("{}:{}", c.at("bin"), c.asks("sh -c 'echo \"$PATH\"'")));
    let does = r#"#!/bin/sh
case $1 in
  --list) printf 'one::b: test\nboth_of_it::works_well: test\nboth_of_it::never_works: test\n' ;;
  both_of_it::never_works) printf "\nrunning 1 test\n\nthread 'x' panicked at y:1:2:\nit isn't so\ntest both_of_it::never_works ... FAILED\n\nfailures:\n\nfailures:\n    both_of_it::never_works\n\ntest result: FAILED. 0 passed\n"; exit 1 ;;
  *) echo "$*" >>"$FAKE/rust"; printf '\nrunning 1 test\ntest %s ... ok\n\ntest result: ok. 1 passed\n' "$1" ;;
esac
"#;
    fs::create_dir_all(c.t.join("made/tools")).expect("can't make it");
    c.script(&checks, does);
    c.passes("tools test one");
    c.has("ok    one: a");
    c.has("ok    one: b\n");
    c.lacks("both");
    c.passes("tools test both-of-it:works_well both_of_it:works_well");
    c.has("ok    both-of-it: works well");
    c.exits(1, "tools test --part 0/1");
    c.has("ok    one: a");
    c.has("      thread 'x' panicked at y:1:2:\n      it isn't so\nFAIL  both-of-it: never works\n");
    c.has("4 checks of the test files");
    c.lacks("test result");
    // Without a program there are no checks, and that's no pass.
    c.script("bin/cargo", "#!/bin/sh\necho 'error: it does not compile' >&2; exit 1\n");
    for words in ["both-of-it", "--part 0/1"] {
        c.exits(1, format!("tools test {words}"));
        c.has("error: it does not compile\nFAIL  the build of tests/checks");
    }
}

#[test]
fn only_as_many_at_once_as_it_may() {
    let c = made_up();
    let log = c.at("log");
    a_test(&c, "one", &format!("echo start >>'{log}'; sleep 0.3; echo end >>'{log}'"), "a b c d e f");
    c.passes("HEEL_AT_ONCE=2 tools test one");
    let (mut now, mut most) = (0, 0);
    for line in c.text("log").lines() {
        now += if line == "start" { 1 } else { -1 };
        most = most.max(now);
    }
    assert_eq!(most, 2);
}

/// Every check of this repo has a text that the picking goes by: its own function's, and not the whole file.
#[test]
fn the_names_are_those_of_the_functions() {
    let c = Check::new();
    for file in files("tests", "sh") {
        let Some(suite) = file.file_stem().and_then(|name| name.to_str()?.strip_prefix("test-")) else { continue };
        let text = c.text(&file);
        let names = c.asks(["env", "HEEL_CHECK=?", "bash", &file.to_string_lossy()]);
        for check in names.lines().filter(|name| *name != "finish") {
            assert!(text.contains(&format!("\n{check}() ")), "{suite}: {check} is no function at the beginning of a line");
        }
    }
}

#[test]
fn the_made_up_commands_are_strict() {
    let c = Check::new();
    c.fake("pulls", r#"{"state": "open", "branch": "feat/a", "number": 1, "headRefOid": "", "base": "main"}"#);
    c.fake("pulls", r#"{"state": "merged", "branch": "feat/b", "number": 2, "headRefOid": "", "base": "main"}"#);
    let numbers = |state: &str| c.asks(format!("gh pr list {state} --json number --jq 'map(.number) | join(\" \")'"));
    assert_eq!(numbers(""), "1"); // gh gives only the open ones, unless it's told otherwise
    assert_eq!(numbers("--state all"), "1 2");
    let to = c.at("to");
    c.passes(["mkdir", &to, &c.at("fake/programs")]);
    let gets = |status: i32, more: &str| c.exits(status, format!("gh release download v1 {more}"));
    gets(1, &format!("--dir '{to}'"));
    c.has("release not found");
    c.fake("releases", r#"{"tagName": "v1"}"#);
    gets(1, &format!("--dir '{to}'"));
    c.has("no assets to download");
    ["heel-a", "heel-b", "sums", "other"].iter().for_each(|name| c.write(format!("fake/programs/{name}"), ""));
    gets(1, &format!("--dir '{to}' --pattern 'none-*'"));
    c.has("no assets match the file pattern");
    gets(1, &format!("--dir '{}'", c.at("none")));
    gets(0, &format!("--dir '{to}' --pattern 'heel-*' --pattern sums"));
    assert_eq!(c.asks(["ls", &to]), "heel-a\nheel-b\nsums");
    // The one thing where the real herdr takes more: a config that isn't there is ok to it.
    c.exits(1, format!("HERDR_CONFIG_PATH={} herdr config check", c.at("none")));
    c.has(&c.at("none"));
    c.write("config", "onboarding = false\n");
    c.passes(format!("HERDR_CONFIG_PATH={} herdr config check", c.at("config")));
    assert_eq!(c.text("fake/checked"), "onboarding = false\n");
}
