//! `tools try`: a commit's checks at GitHub before it's pushed, with a gh made up here and a remote in a folder.

use crate::check::{root, until, Check};
use std::time::SystemTime;

const FOR_A_PERSON: &str = "A person can push it all the same, in a terminal of their own: git push";

/// It says of a run what is in runs and jobs.<run>, and writes down what is at the remote each time it's asked.
const GH: &str = r#"#!/usr/bin/env bash
echo "gh $*" >>"$T/asked"
[[ ! -e $T/no-gh ]] || { echo "not logged in" >&2; exit 1; }
case "$1 $2" in
  "repo view") json=$(jq -nc --argjson fork "$(cat "$T/fork" 2>/dev/null || echo false)" '{nameWithOwner: "me/app", isFork: $fork}') ;;
  "api "*/jobs\?*) id=${2%/jobs*}; json=$(cat "$T/jobs.${id##*/}") ;;
  "api "*/runs\?*)
    [[ ! -e $T/silent ]] || { echo "no answer" >&2; exit 1; }
    git ls-remote "$T/origin.git" "refs/heads/try/*" >"$T/there"; branch=${2#*branch=}; branch=${branch%%&*}
    [[ ! -e $T/then ]] || { [[ -e $T/once ]] && mv "$T/then" "$T/runs"; touch "$T/once"; }
    json=$(grep -q "refs/heads/$branch\$" "$T/there" && cat "$T/runs" || echo '{"workflow_runs": []}') ;;
  "run view") cat "$T/log.$3"; exit ;;
esac
while [[ $1 != --jq ]]; do shift; done
jq -r "$2" <<<"$json"
"#;

/// A commit on feat/x with two workflows for each push, and what GitHub says of it: that all is well.
fn made() -> Check {
    let c = Check::new();
    c.script("bin/gh", GH);
    c.set("T", c.at(""));
    c.set("HEEL_TRY_EVERY", "0.05");
    c.set("PATH", format!("{}:{}", c.at("bin"), c.asks("sh -c 'echo \"$PATH\"'")));
    for name in ["checks", "install", "release", "perf"] {
        let file = format!(".github/workflows/{name}.yml");
        c.write(c.repo.join(&file), std::fs::read(root().join(&file)).expect("it's there"));
    }
    saves(&c, "first");
    c.passes("git push -q origin main");
    c.passes("git checkout -q -b feat/x");
    changes(&c, "mine");
    runs(&c, "runs", &["completed", "completed"]);
    jobs(&c, 1, &["success lints", "success tests (1)"]);
    jobs(&c, 2, &["success touched", "skipped linux"]);
    c
}

fn saves(c: &Check, message: &str) {
    c.passes("git add -A");
    c.passes(["git", "commit", "-q", "-m", message]);
}

fn changes(c: &Check, message: &str) {
    c.write(c.repo.join("mine"), format!("{message}\n"));
    saves(c, message);
}

/// The runs of checks and install, or only of the first, with the status of each. They are never red themselves.
fn runs(c: &Check, file: &str, statuses: &[&str]) {
    runs_that(c, file, statuses, "success");
}

/// The same, with that end of the first.
fn runs_that(c: &Check, file: &str, statuses: &[&str], ended: &str) {
    let run = |(n, (name, status)): (usize, (&str, &&str))| {
        let (id, ended) = (n + 1, if n == 0 { ended } else { "success" });
        format!(
            r#"{{"id": {id}, "status": "{status}", "conclusion": "{ended}", "html_url": "https://at.example/{id}", "path": ".github/workflows/{name}.yml"}}"#
        )
    };
    let all: Vec<String> = ["checks", "install"].into_iter().zip(statuses).enumerate().map(run).collect();
    c.write(file, format!(r#"{{"workflow_runs": [{}]}}"#, all.join(", ")));
}

/// Those of that run, each as "<how it ended> <name>".
fn jobs(c: &Check, run: usize, all: &[&str]) {
    let job = |job: &&str| {
        let (ended, name) = job.split_once(' ').expect("it has both");
        format!(r#"{{"name": "{name}", "conclusion": "{ended}"}}"#)
    };
    c.write(format!("jobs.{run}"), format!(r#"{{"jobs": [{}]}}"#, all.iter().map(job).collect::<Vec<_>>().join(", ")));
}

/// What GitHub kept of the first run, a line for each of a job and what it said.
fn log(c: &Check, lines: &[(&str, &str)]) {
    let line = |(job, said): &(&str, &str)| format!("{job}\tRun tests/run.sh\t2026-01-01T00:00:00.1Z {said}\n");
    c.write("log.1", lines.iter().map(line).collect::<String>());
}

/// The branches of tries that are at the remote.
fn tries(c: &Check) -> Vec<String> {
    let there = c.asks(["git", "ls-remote", &c.at("origin.git"), "refs/heads/try/*"]);
    there.lines().filter_map(|line| line.split('\t').nth(1)).map(str::to_owned).collect()
}

fn no_try_is_left(c: &Check) {
    assert_eq!(tries(c), [""; 0]);
}

#[test]
fn when_all_is_green_it_passes_and_leaves_no_branch() {
    let c = made();
    let (commit, short, main) = (c.commit("HEAD"), c.short("HEAD"), c.short("main"));
    c.passes("tools try");
    c.has(&format!("{short} passed all checks at GitHub, with main at {main} merged in"));
    c.has("https://at.example/2");
    // The same files on top of it, but not itself.
    let there = c.text("there");
    let (tried, branch) = there.trim_end().split_once('\t').expect("it was there");
    assert_eq!(c.commit(&format!("{tried}^")), commit);
    assert_eq!(c.commit(&format!("{tried}^{{tree}}")), c.commit("HEAD^{tree}"));
    assert!(c.text("asked").contains(&format!("head_sha={tried}&")), "it asked for another");
    let at = branch.strip_prefix(&format!("refs/heads/try/{short}-")).expect("it's named after the commit");
    assert!(at.len() == 10 && at.bytes().all(|one| one.is_ascii_digit()), "it was {branch}");
    no_try_is_left(&c);
    // Not again, unless main has moved on.
    c.write("asked", "");
    c.passes("tools try");
    c.has("has passed all checks at GitHub already");
    assert_eq!(c.text("asked"), "");
    let more = c.asks("git commit-tree -p main -m more main^{tree}");
    c.passes(["git", "push", "-q", "origin", &format!("{more}:main")]);
    c.passes(["tools", "try", &commit, &c.at("origin.git")]);
    c.has("passed all checks at GitHub, with");
}

/// As in a try no run is.
#[test]
fn a_red_job_is_what_counts() {
    let c = made();
    jobs(&c, 1, &["success lints", "failure tests (1)", "timed_out tests (2)"]);
    log(
        &c,
        &[
            ("tests (1)", "##[group]Run tests/run.sh"),
            ("tests (1)", "the command"),
            ("tests (1)", "##[endgroup]"),
            ("tests (1)", "      stopped up to step 3"),
            ("tests (1)", "ok    move: works"),
            ("tests (1)", "      expected: \x1b[31mapple\x1b[0m"),
            ("tests (1)", "      got:      pear"),
            ("tests (1)", "FAIL  fruit: is an apple"),
            ("tests (1)", "ok    late: works"),
            ("tests (2)", &"x".repeat(5000)),
            ("tests (2)", "FAIL  other: works"),
        ],
    );
    c.exits(1, "tools try");
    c.has("FAIL  checks at GitHub, with main at");
    c.has("merged in: failure tests (1), timed_out tests (2)");
    c.has("https://at.example/1");
    c.has("tests (1):\n        expected: apple\n        got:      pear\n  FAIL  fruit: is an apple\ntests (2):\n  xxx");
    c.has("xxx\n  FAIL  other: works");
    assert!(c.out().len() < 2000, "too much: {}", c.out().len());
    ["ok   ", "step 3", "the command", "FAIL  install"].iter().for_each(|text| c.lacks(text));
    no_try_is_left(&c);
    c.exits(1, "tools try");
    c.lacks("already");
    jobs(&c, 1, &["skipped lints", "skipped tests"]);
    c.exits(1, "tools try");
    c.has("none of its jobs ran");
    jobs(&c, 1, &["cancelled tests"]);
    c.exits(1, "tools try");
    c.has("cancelled tests");
    // Ended before its last job began, which then counts as skipped.
    jobs(&c, 1, &["success lints", "skipped tests"]);
    runs_that(&c, "runs", &["completed", "completed"], "cancelled");
    c.exits(1, "tools try");
    c.has("the run is cancelled");
}

#[test]
fn of_a_long_log_the_end_is_shown() {
    let c = made();
    jobs(&c, 1, &["failure tests (1)"]);
    let lines: Vec<String> = (1..=150).map(|n| format!("line {n}.")).collect();
    log(&c, &lines.iter().map(|line| ("tests (1)", line.as_str())).collect::<Vec<_>>());
    c.exits(1, "tools try");
    c.lacks("line 50.");
    c.has("tests (1):\n  line 51.\n");
    c.has("line 150.");
}

#[test]
fn what_fails_by_chance_is_named() {
    let c = made();
    jobs(&c, 1, &["failure tests (1)"]);
    log(&c, &[("tests (1)", "FAIL  fruit: is an apple"), ("tests (1)", "FAIL  fruit: is an apple")]);
    c.exits(1, "tools try");
    c.has("push once more");
    c.lacks("by chance: fix it");
    // A change that mends it isn't chance.
    c.passes(["git", "commit", "-q", "--allow-empty", "-m", "the same files"]);
    let same = c.commit("HEAD");
    changes(&c, "mended");
    jobs(&c, 1, &["success tests (1)"]);
    c.passes("tools try");
    c.lacks("fruit");
    c.passes(["tools", "try", &same]);
    c.has("fails by chance: fix it, or name it in your report\n        fruit: is an apple");
    assert_eq!(c.out().matches("is an apple").count(), 1);
}

#[test]
fn it_waits_for_each_workflow_that_a_push_starts() {
    let c = made();
    runs(&c, "runs", &["completed"]);
    runs(&c, "then", &["completed", "in_progress"]);
    let mut one = c.starts("tools try");
    until("it asked twice", || !c.has_file("then"));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(one.is_running(), "it was done before install was");
    runs(&c, "runs.new", &["completed", "completed"]);
    c.passes(["mv", &c.at("runs.new"), &c.at("runs")]);
    assert_eq!(one.ends(), 0, "{}", c.out());
    changes(&c, "more");
    runs(&c, "runs", &["completed"]);
    c.exits(1, "HEEL_TRY_START=0 tools try");
    c.has("GitHub hasn't started .github/workflows/install.yml for try/");
    c.has("[skip ci]");
    runs(&c, "runs", &["completed", "queued"]);
    c.exits(1, "HEEL_TRY_MINUTES=0 tools try");
    c.has("aren't done after 0 minutes: https://at.example/1 https://at.example/2");
    no_try_is_left(&c);
}

#[test]
fn without_an_answer_it_is_refused_with_a_way_for_a_person() {
    let c = made();
    c.write("silent", "");
    c.exits(1, "tools try");
    c.has("GitHub doesn't say how the checks went: no answer");
    c.has(FOR_A_PERSON);
    no_try_is_left(&c);
    c.write("no-gh", "");
    c.exits(1, "tools try");
    c.has("not logged in");
    c.has(&format!("gh can't read {}", c.at("origin.git")));
    c.has(FOR_A_PERSON);
    let git = c.asks("sh -c 'command -v git'");
    c.passes(["mkdir", &c.at("few")]);
    c.passes(["ln", "-s", &git, &c.at("few/git")]);
    c.exits(1, ["env", &format!("PATH={}", c.at("few")), c.tools(), "try"]);
    c.has("this needs gh");
    c.has(FOR_A_PERSON);
    c.passes(["rm", &c.at("no-gh")]);
    c.script("origin.git/hooks/pre-receive", "#!/bin/sh\necho 'not here' >&2; exit 1\n");
    c.exits(1, "tools try");
    c.has("couldn't be pushed: remote: not here");
    c.has(FOR_A_PERSON);
    c.passes(["git", "remote", "set-url", "origin", &c.at("nowhere")]);
    c.exits(1, "tools try");
    c.has("origin can't be reached");
    c.has(FOR_A_PERSON);
}

#[test]
fn stopped_it_takes_its_branch_along_and_a_later_one_what_is_left() {
    let c = made();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).expect("it's after 1970").as_secs();
    runs(&c, "runs", &["in_progress", "in_progress"]);
    for signal in ["TERM", "INT", "HUP"] {
        c.write("there", "");
        let one = c.starts("HEEL_TRY_EVERY=0.2 tools try");
        until("its branch is there", || !c.text("there").is_empty());
        assert_eq!(tries(&c).len(), 1);
        one.gets(signal);
        assert_eq!(one.ends(), 1, "{signal}: {}", c.out());
        assert_eq!(tries(&c), [""; 0], "{signal}");
    }
    // One that was killed for good, one that may still run, and one of somebody's own.
    let recent = format!("refs/heads/try/1234567-{}", now - 60);
    for name in [&format!("refs/heads/try/1234567-{}", now - 4000), &recent, "refs/heads/try/mine"] {
        c.passes(["git", "push", "-q", "origin", &format!("main:{name}")]);
    }
    runs(&c, "runs", &["completed", "completed"]);
    c.passes("tools try");
    assert_eq!(tries(&c), [&recent, "refs/heads/try/mine"]);
}

#[test]
fn some_are_not_tried() {
    let c = made();
    let commit = c.commit("HEAD");
    c.write("fork", "true");
    c.passes("tools try");
    c.has("me/app is a fork, and its pull request runs the checks");
    c.passes("git rm -rq .github");
    saves(&c, "pictures");
    c.passes("tools try");
    assert_eq!(c.out(), "");
    // A failure of one from before would be a mail to the user.
    c.passes(["rm", &c.at("fork")]);
    c.passes(["git", "checkout", "-q", &commit, ".github"]);
    let file = c.repo.join(".github/workflows/install.yml");
    let text: String =
        c.text(&file).lines().filter(|line| !line.contains("continue-on-error")).map(|line| format!("{line}\n")).collect();
    c.write(&file, text);
    saves(&c, "older");
    c.exits(1, "tools try");
    c.has(".github/workflows/install.yml is from before there were tries");
    no_try_is_left(&c);
    // Nor what is at no remote with a main.
    c.passes(["git", "init", "-q", "--bare", &c.at("empty.git")]);
    c.passes(["tools", "try", &commit, &c.at("empty.git")]);
    c.has("has no main to check it with");
}
