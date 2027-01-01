//! What GitHub runs, and on what: `tools as-merged` in a checkout like GitHub's, and `tools tried` and `ran-at-push` after it.

use crate::check::Check;

/// The time of main's own commits is by GitHub's clock, and so is the push. In seconds since this.
const BEGAN: i64 = 1_800_000_000;

/// The time of the commits from now on.
fn at(c: &Check, seconds: i64) {
    for who in ["AUTHOR", "COMMITTER"] {
        c.set(&format!("GIT_{who}_DATE"), format!("@{} +0000", BEGAN + seconds));
    }
}

/// A commit on that branch, pushed.
fn on(c: &Check, branch: &str, file: &str, text: &str) {
    c.passes(["git", "checkout", "-q", branch]);
    c.write(c.repo.join(file), format!("{text}\n"));
    c.passes("git add -A");
    c.passes(["git", "commit", "-q", "-m", &format!("{file}: {text}")]);
    c.passes(["git", "push", "-q", "origin", branch]);
}

/// Main with three files, and feat/x from there.
fn made() -> Check {
    let c = Check::new();
    at(&c, 0);
    c.write(c.repo.join("both"), "1\n2\n3\n4\n5\n");
    c.passes("git add -A");
    c.passes("git commit -q -m both");
    on(&c, "main", "one", "1");
    on(&c, "main", "two", "2");
    c.passes("git checkout -q -b feat/x");
    c
}

/// What GitHub tells a machine of its own.
struct Run<'a> {
    c: &'a Check,
    event: &'a str,
    branch: &'a str,
    /// If it's no push of that branch.
    by: Option<&'a str>,
    /// When, in seconds.
    pushed: i64,
    before: &'a str,
    workflow: &'a str,
}

impl<'a> Run<'a> {
    fn of(c: &'a Check, event: &'a str, branch: &'a str) -> Self {
        Run { c, event, branch, by: None, pushed: 100, before: "", workflow: "checks" }
    }

    fn sets(&self) {
        let c = self.c;
        for (name, value) in [
            ("GITHUB_EVENT_NAME", self.event.to_owned()),
            ("GITHUB_REF", self.by.map_or_else(|| format!("refs/heads/{}", self.branch), str::to_owned)),
            ("GITHUB_OUTPUT", c.at("output")),
            ("GITHUB_ENV", c.at("env")),
            ("GITHUB_REPOSITORY", "me/app".to_owned()),
            ("GITHUB_WORKFLOW_REF", format!("me/app/.github/workflows/{}.yml@refs/heads/{}", self.workflow, self.branch)),
            ("PUSHED_AT", (BEGAN + self.pushed).to_string()),
            ("BEFORE", self.before.to_owned()),
        ] {
            c.set(name, value);
        }
    }

    /// `as-merged` with those paths, on a checkout of the last commit alone, in run/.
    #[track_caller]
    fn checks(&self, status: i32, paths: &str) {
        let c = self.c;
        for file in ["env", "output"] {
            c.write(file, "");
        }
        c.passes(["rm", "-rf", &c.at("run")]);
        let origin = format!("file://{}", c.at("origin.git"));
        c.passes(["git", "clone", "-q", "--depth", "1", "--branch", self.branch, &origin, &c.at("run")]);
        c.cd(c.at("run"));
        self.sets();
        c.set("GITHUB_SHA", c.commit("HEAD"));
        c.exits(status, format!("tools as-merged {paths}"));
        c.cd(&c.repo);
    }

    #[track_caller]
    fn passes(&self, paths: &str) {
        self.checks(0, paths);
    }

    /// What `tried` says in the first job of that push, with main as it was then.
    #[track_caller]
    fn counts(&self, green: bool) {
        let c = self.c;
        c.script(
            "gh/gh",
            r#"#!/usr/bin/env bash
echo "$*" >>"$T/asked"
[[ ! -e $T/no-gh ]] || { echo "no answer" >&2; exit 1; }
case $2 in */jobs\?*) json=$T/jobs ;; *"head_sha=$TRIED&"*) json=$T/runs ;; *) exit 1 ;; esac
jq -r "$4" "$json"
"#,
        );
        c.set("T", c.at(""));
        c.write("asked", "");
        // As its try made it, elsewhere and earlier.
        let tried = c.asks("TZ=Asia/Tokyo GIT_AUTHOR_NAME=else tools tried --commit HEAD");
        let commit = c.commit("HEAD");
        assert_ne!(tried, commit);
        c.set("TRIED", tried);
        // Before there was a main, there is nothing to merge in.
        if self.pushed > 0 {
            self.passes("");
        }
        self.sets();
        c.set("GITHUB_SHA", commit);
        c.write("output", "");
        c.cd(c.at("run"));
        let path = format!("{}:{}", c.at("gh"), c.asks("sh -c 'echo \"$PATH\"'"));
        c.passes(["env", &format!("PATH={path}"), env!("CARGO_BIN_EXE_heel-tools"), "tried"]);
        c.cd(&c.repo);
        assert_eq!(c.text("output"), format!("green={green}\n"), "output: {}", c.out());
    }
}

#[test]
fn a_push_is_checked_with_main_as_it_was_then() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    at(&c, 50);
    on(&c, "main", "new", "1");
    at(&c, 200);
    on(&c, "main", "later", "1");
    let run = Run::of(&c, "push", "feat/x");
    run.passes("");
    let said = c.out();
    assert_eq!(said, format!("checked with main at {} merged in", c.short("main~1")));
    let is_with_new_alone = || c.has_file("run/mine") && c.has_file("run/new") && !c.has_file("run/later");
    assert!(is_with_new_alone());
    // By now main has moved on. The next job of that run, or that run again, still has the same.
    at(&c, 300);
    on(&c, "main", "even-later", "1");
    run.passes("");
    assert!(is_with_new_alone());
    Run { pushed: 250, ..run }.passes("");
    assert!(c.has_file("run/later"));
}

#[test]
fn one_that_has_main_already_is_checked_as_it_is() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    Run::of(&c, "push", "feat/x").passes("");
    assert_eq!(c.asks(["git", "-C", &c.at("run"), "rev-parse", "HEAD"]), c.commit("HEAD"));
}

#[test]
fn when_main_cant_be_merged_in_it_says_so_in_one_line() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "both", "mine");
    at(&c, 20);
    on(&c, "main", "both", "theirs");
    Run::of(&c, "push", "feat/x").checks(1, "");
    let said = c.out();
    let main = c.short("main");
    assert_eq!(
        said,
        format!(
            "::error::Nothing was checked: main ({main}) can't be merged into this branch, because of both. Merge main into it, and push that."
        )
    );
}

#[test]
fn main_versions_and_pull_requests_are_checked_as_they_are() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    for (event, branch, by) in [
        ("push", "main", "refs/heads/main"),
        ("push", "main", "refs/tags/v0.1.0"),
        ("pull_request", "feat/x", "refs/pull/7/merge"),
        ("workflow_dispatch", "feat/x", "refs/heads/feat/x"),
    ] {
        Run { by: Some(by), ..Run::of(&c, event, branch) }.passes("");
        assert_eq!(c.out(), "", "{event} {by}");
        assert_eq!(c.asks(["git", "-C", &c.at("run"), "rev-parse", "HEAD"]), c.commit(branch), "{event} {by}");
        // All is checked for a version, and by hand.
        assert_eq!(c.text("env").is_empty(), event != "pull_request", "{event} {by}");
    }
}

#[test]
fn touched_is_all_that_the_branch_changes_and_nothing_of_mains() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "src/a.rs", "1");
    on(&c, "feat/x", "mine", "1");
    at(&c, 50);
    on(&c, "main", "one", "changed");
    let run = Run::of(&c, "push", "feat/x");
    // Its last push changed only mine, and what the one before changed still counts.
    run.passes("src/*.rs nothing");
    c.has("touched=true");
    assert_eq!(c.text("output"), "touched=true\n");
    run.passes("src");
    c.has("touched=true");
    run.passes("two nothing");
    c.has("touched=false");
    run.passes("one");
    c.has("touched=false"); // main's
    assert_eq!(c.text("env"), format!("HEEL_SINCE={}\n", c.commit("main")));
}

#[test]
fn on_main_it_is_what_the_push_changed() {
    let c = made();
    let before = c.commit("main");
    at(&c, 10);
    on(&c, "main", "three", "1");
    on(&c, "main", "four", "1");
    let run = Run { before: &before, ..Run::of(&c, "push", "main") };
    run.passes("three");
    c.has("touched=true");
    run.passes("two");
    c.has("touched=false");
    // But the checks are all run there, whatever the push changed.
    assert_eq!(c.text("env"), "");
    // Without what it was before, all counts.
    Run { before: "0000000000000000000000000000000000000000", ..run }.passes("two");
    c.has("touched=true");
    Run::of(&c, "workflow_dispatch", "main").passes("two");
    c.has("touched=true");
}

#[test]
fn a_forks_pull_request_is_compared_with_its_base() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    at(&c, 20);
    on(&c, "main", "theirs", "1");
    c.passes("git checkout -q -b merged main");
    c.passes("git merge -q --no-edit feat/x");
    c.passes("git push -q origin merged"); // as GitHub makes it
    let run = Run { by: Some("refs/pull/7/merge"), ..Run::of(&c, "pull_request", "merged") };
    run.passes("mine");
    c.has("touched=true");
    run.passes("theirs");
    c.has("touched=false");
}

// --- The try before a push ---

/// The run of checks.yml that gh tells of, for the commit that is checked out: of that branch, begun then, with those ends of itself
/// and of its jobs.
fn a_try(c: &Check, branch: &str, began: i64, ended: &str, jobs: &str) {
    let began = c.asks(["jq", "-nr", &format!("{} | todateiso8601", BEGAN + began)]);
    c.write(
        "runs",
        format!(
            r#"{{"workflow_runs": [{{"id": 7, "path": ".github/workflows/checks.yml", "head_branch": "{branch}", "conclusion": "{ended}",
                "created_at": "{began}", "html_url": "https://at.example/7"}}]}}"#
        ),
    );
    let jobs: Vec<String> = jobs.split_whitespace().map(|job| format!(r#"{{"conclusion": "{job}"}}"#)).collect();
    c.write("jobs", format!(r#"{{"jobs": [{}]}}"#, jobs.join(", ")));
}

fn name_of_a_try(c: &Check, at: i64) -> String {
    format!("try/{}-{}", c.short("HEAD"), BEGAN + at)
}

#[test]
fn a_green_try_of_the_same_with_the_same_main_counts() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    at(&c, 50);
    on(&c, "main", "new", "1");
    c.passes("git checkout -q feat/x");
    let name = name_of_a_try(&c, 60);
    a_try(&c, &name, 62, "success", "success skipped");
    let run = Run::of(&c, "push", "feat/x");
    run.counts(true);
    let said = c.out();
    let (mine, main) = (c.short("HEAD"), c.short("main"));
    let why =
        format!("Nothing runs a second time: all of it has passed for {mine} with main at {main}, in the try before this push: ");
    assert_eq!(said, format!("::notice::{why}https://at.example/7\n{why}https://at.example/7"));
    // Main has moved on since, or had when the clock of the one who pushed was wrong, or its run was late.
    at(&c, 80);
    on(&c, "main", "newer", "1");
    c.passes("git checkout -q feat/x");
    run.counts(false);
    Run { pushed: 70, ..run }.counts(true);
    let run = Run::of(&c, "push", "feat/x");
    a_try(&c, &name_of_a_try(&c, 90), 62, "success", "success");
    run.counts(false);
    a_try(&c, &name, 90, "success", "success");
    run.counts(false);
}

#[test]
fn only_a_try_that_passed_in_each_job_counts() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    let name = name_of_a_try(&c, 60);
    let run = Run::of(&c, "push", "feat/x");
    for (branch, ended, jobs) in [
        (name.as_str(), "success", "success failure"),
        (&name, "success", "success cancelled"),
        (&name, "success", "success null"),
        (&name, "success", "skipped"),
        (&name, "success", ""),
        (&name, "cancelled", "success skipped"),
        ("try/mine", "success", "success"),
        ("feat/x", "success", "success"),
    ] {
        a_try(&c, branch, 62, ended, jobs);
        run.counts(false);
    }
    a_try(&c, &name, 62, "success", "success");
    run.counts(true);
    Run { workflow: "install", ..Run::of(&c, "push", "feat/x") }.counts(false);
    c.write("runs", r#"{"workflow_runs": []}"#);
    run.counts(false);
    // Before there was a main, for both.
    a_try(&c, &name_of_a_try(&c, -100_000_000), 62, "success", "success");
    Run { pushed: -100_000_000, ..Run::of(&c, "push", "feat/x") }.counts(false);
    c.write("no-gh", "");
    run.counts(false);
    c.has("::notice::GitHub doesn't say whether a try has checked this already, so all of it runs");
}

#[test]
fn elsewhere_nobody_asks_for_a_try() {
    let c = made();
    at(&c, 10);
    on(&c, "feat/x", "mine", "1");
    c.passes("git push -q origin HEAD:refs/heads/try/1234567-1800000060");
    a_try(&c, &name_of_a_try(&c, 60), 62, "success", "success");
    let nobody_asks = |run: Run| {
        run.counts(false);
        assert_eq!(c.text("asked"), "", "{} {:?}", run.branch, run.by);
    };
    nobody_asks(Run::of(&c, "push", "try/1234567-1800000060"));
    c.passes("git checkout -q main");
    nobody_asks(Run::of(&c, "push", "main"));
    nobody_asks(Run { by: Some("refs/tags/v1"), ..Run::of(&c, "push", "main") });
    at(&c, 20);
    on(&c, "main", "more", "1");
    c.passes("git merge -q --no-edit feat/x");
    c.passes("git push -q origin main");
    nobody_asks(Run { by: Some("refs/pull/1/merge"), ..Run::of(&c, "pull_request", "main") });
}

// --- A pull request ---

/// Only that says so when nothing ran at a push. The pauses are for a run that is late.
#[test]
fn a_pull_request_whose_push_ran_nothing_is_red() {
    let c = Check::new();
    c.set("HEAD_SHA", "1234567890");
    c.set("HEAD_REF", "feat/x");
    c.set("T", c.at(""));
    c.script("quick/sleep", "#!/bin/sh\necho \"$1\" >>\"$T/slept\"\n[ ! -e \"$T/late\" ] || cp \"$T/late\" \"$FAKE/runs\"\n");
    c.set("PATH", format!("{}:{}", c.at("quick"), c.asks("sh -c 'echo \"$PATH\"'")));
    let run = |event: &str, branch: &str, commit: &str| {
        format!(
            r#"[{{"databaseId": 1, "workflowName": "checks", "event": "{event}", "headBranch": "{branch}", "headSha": "{commit}"}}]"#
        )
    };
    c.write("fake/runs", run("pull_request", "feat/x", "1234567890"));
    c.exits(1, "tools ran-at-push");
    c.has("::error::No checks ran at the push of 1234567, so nothing was checked. Merge main into feat/x");
    assert_eq!(c.text("slept"), "0\n5\n10\n15\n30\n");
    for (branch, commit) in [("feat/x", "older"), ("feat/y", "1234567890")] {
        c.write("fake/runs", run("push", branch, commit));
        c.exits(1, "tools ran-at-push");
    }
    c.write("late", run("push", "feat/x", "1234567890"));
    c.passes("tools ran-at-push");
    c.has("the checks ran at the push of 1234567");
    c.passes("tools ran-at-push");
    c.write("fake/no-runs", "");
    c.exits(1, "tools ran-at-push");
    c.has("::error::Can't tell whether the checks ran");
}
