//! watch-ci.sh in a made-up world. That the script runs it is in tests/test-watch-ci.sh.

use super::data::Wait;
use super::logic::Next;
use super::view;
use crate::ask::github;
use crate::shared::ci::{Last, LastEnd, Went};
use crate::world::{and, World, MAIN};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Write;
use std::process::{Command, Stdio};

/// What GitHub has of a commit: each a workflow, how far it is, its number and what it ran for.
fn runs(w: &World, all: &[(&str, &str, i64, &str)]) {
    let run = |(workflow, how, id, event): &(&str, &str, i64, &str)| {
        let how = if *how == "in_progress" { ("in_progress", "") } else { ("completed", *how) };
        json!({"workflowName": workflow, "status": how.0, "conclusion": how.1, "databaseId": id, "event": event})
    };
    *w.list("runs") = all.iter().map(run).collect();
}

/// What it prints after one look, or "" if it goes on.
fn says(wait: &mut Wait) -> String {
    match wait.looks() {
        Next::Again => String::new(),
        Next::Ended(ends) => ends.iter().map(view::line).collect::<Vec<_>>().join("\n"),
        Next::GivesUp => "gives up".to_owned(),
    }
}

fn main() -> Wait {
    Wait::begins(&["main"]).unwrap()
}

#[track_caller]
fn main_says(rest: &str) {
    assert_eq!(says(&mut main()), format!("main {MAIN} {rest}"));
}

#[test]
fn it_waits_for_every_run_of_the_commit() {
    let w = World::new();
    let mut wait = main();
    runs(&w, &[("panes", "success", 8, "push"), ("checks", "in_progress", 7, "push")]);
    assert_eq!(says(&mut wait), "");
    runs(&w, &[("panes", "success", 8, "push"), ("checks", "success", 7, "push")]);
    assert_eq!(says(&mut wait), format!("main {MAIN} success 8"));
}

#[test]
fn one_that_went_wrong_is_named() {
    let w = World::new();
    runs(&w, &[("panes", "success", 9, "push"), ("checks", "failure", 7, "push"), ("docs", "cancelled", 8, "push")]);
    main_says("failure 7 checks");
    // Its runner never came.
    runs(&w, &[("panes", "cancelled", 7, "push"), ("checks", "success", 8, "push")]);
    main_says("cancelled 7 panes");
    runs(&w, &[("checks", "success", 7, "push"), ("checks", "timed_out", 8, "pull_request")]);
    main_says("timed_out 8 checks");
    runs(&w, &[("a", "cancelled", 7, "push"), ("b", "timed_out", 8, "push"), ("c", "startup_failure", 9, "push")]);
    main_says("timed_out 8 b");
}

#[test]
fn skipped_ones_and_earlier_tries_do_not_count() {
    let w = World::new();
    runs(&w, &[("checks", "cancelled", 6, "push"), ("checks", "success", 7, "push"), ("docs", "skipped", 8, "push")]);
    main_says("success 7");
    runs(&w, &[("checks", "neutral", 7, "push"), ("docs", "skipped", 8, "push")]);
    main_says("skipped 8");
}

/// With a pull request, what ran at the push is skipped for that. And a run that the next push ended is the older commit's.
#[test]
fn the_push_counts_beside_the_pull_request() {
    let w = World::new();
    let with =
        |perf| [("checks", "success", 7, "push"), ("checks", "skipped", 8, "pull_request"), ("perf", perf, 9, "pull_request")];
    let mut wait = main();
    runs(&w, &with("in_progress"));
    assert_eq!(says(&mut wait), "");
    runs(&w, &with("success"));
    assert_eq!(says(&mut wait), format!("main {MAIN} success 9"));
    runs(&w, &[("checks", "failure", 7, "push"), ("checks", "skipped", 8, "pull_request")]);
    main_says("failure 7 checks");
    // The older commit's, and that of another branch on this one.
    runs(&w, &[("checks", "cancelled", 6, "push"), ("checks", "cancelled", 9, "push"), ("checks", "success", 8, "push")]);
    let of = [
        json!({"headSha": "older"}),
        json!({"headSha": MAIN, "headBranch": "feat/other"}),
        json!({"headSha": MAIN, "headBranch": "main"}),
    ];
    let all: Vec<Value> = w.list("runs").iter().cloned().zip(of).map(|(run, of)| and(run, of)).collect();
    *w.list("runs") = all;
    main_says("success 8");
}

/// It ends with the first one, and says so of all that have finished by then.
#[test]
fn several_branches_are_waited_for_at_once() {
    let w = World::new();
    for branch in ["feat/a", "feat/b", "feat/c"] {
        w.space("w1", branch);
        w.commit(branch);
        w.push(branch);
    }
    let run = |branch: &str, id: i64, how: &str| {
        let run =
            json!({"workflowName": "checks", "databaseId": id, "event": "push", "headBranch": branch, "headSha": w.head(branch)});
        and(run, if how.is_empty() { json!({"status": "queued"}) } else { json!({"status": "completed", "conclusion": how}) })
    };
    let mut wait = Wait::begins(&["feat/a", "feat/none", "feat/b", "feat/c"]).unwrap();
    *w.list("runs") = vec![run("feat/a", 1, ""), run("feat/b", 2, "")];
    assert_eq!(says(&mut wait), "");
    *w.list("runs") = vec![run("feat/a", 1, "success"), run("feat/b", 2, "failure"), run("feat/c", 3, "")];
    assert_eq!(says(&mut wait), "feat/a feat/a@ success 1\nfeat/b feat/b@ failure 2 checks");
}

/// Without CI it must not hang: a lead's wait would make it look busy for good.
#[test]
fn it_gives_up_when_there_is_no_run() {
    let w = World::new();
    let mut wait = main();
    let five = |wait: &mut Wait| (0..5).map(|_| says(wait)).collect::<Vec<_>>();
    assert_eq!(five(&mut wait), ["", "", "", "", "gives up"]);
    assert_eq!((w.called("gh run list"), &wait.failed), (5, &None));
    // It counts only those one after the other.
    let mut wait = main();
    for _ in 0..3 {
        assert_eq!([says(&mut wait), says(&mut wait)], ["", ""]);
        runs(&w, &[("checks", "in_progress", 7, "push")]);
        assert_eq!(says(&mut wait), "");
        runs(&w, &[]);
    }
    // One that GitHub refuses once is asked again, and in the end it says why.
    let mut wait = main();
    w.with("no-runs");
    assert_eq!(says(&mut wait), "");
    w.without("no-runs");
    runs(&w, &[("checks", "success", 7, "push")]);
    assert_eq!(says(&mut wait), format!("main {MAIN} success 7"));
    w.with("no-runs");
    let mut wait = main();
    assert_eq!(five(&mut wait).last().unwrap(), "gives up");
    assert_eq!(wait.failed.unwrap().to_string(), "gh run list: Resource not accessible by personal access token");
}

#[test]
fn without_github_it_says_so_at_once() {
    let w = World::new();
    w.with("not-github");
    let failed = Wait::begins(&["main"]).err().unwrap();
    assert!(failed.to_string().starts_with("gh repo view: none of the git remotes"), "{failed}");
}

/// may-merge.sh goes by ci-runs.sh, and handover.sh by `Went`: what one takes as green the other must too. On made-up runs, always the
/// same ones.
#[test]
fn the_shell_sees_how_ci_went_as_the_program_does() {
    let w = World::new();
    let mut last: u64 = 7;
    let mut any = |most: usize| {
        last = (last * 1_103_515_245 + 12345) % (1 << 31);
        usize::try_from(last >> 16).unwrap() % most
    };
    let hows = [
        ("completed", "success"),
        ("completed", "success"),
        ("completed", "skipped"),
        ("completed", "skipped"),
        ("completed", "neutral"),
        ("completed", "failure"),
        ("completed", "cancelled"),
        ("completed", "timed_out"),
        ("in_progress", ""),
        ("queued", ""),
    ];
    let on = [json!("feat/x"), json!("feat/x"), json!("feat/x"), json!("feat/other"), json!("try/x"), Value::Null];
    let all: Vec<Vec<Value>> = (0..150)
        .map(|_| {
            // In some no run is for the branch itself.
            let (many, from) = (any(5), [0, 0, 3, 4][any(4)]);
            let run = |id: usize| {
                let (how, on) = (hows[any(hows.len())], &on[from + any(5 - from)]);
                let (event, name) = (["push", "pull_request", "schedule"][any(3)], ["checks", "docs"][any(2)]);
                let (on, of) = (if any(12) == 0 { &Value::Null } else { on }, [json!(5), Value::Null][any(2)].clone());
                json!({"workflowName": name, "workflowDatabaseId": of, "event": event, "headBranch": on, "status": how.0,
                    "conclusion": how.1, "databaseId": any(90) * 10 + id})
            };
            (0..many).map(run).collect()
        })
        .collect();
    let said = |last: &Last| {
        let end = match &last.end {
            LastEnd::Passed => "success",
            LastEnd::Nothing => "nothing",
            LastEnd::Unchecked => "unchecked",
            LastEnd::Runs(how) | LastEnd::Wrong(how) => how,
        };
        format!("{end}\t{}\t{}\t{}\n", last.of, last.workflow, last.branch)
    };
    let mut here = String::new();
    for runs in &all {
        w.list("runs").clone_from(runs);
        here += &match github::went("feat/x", MAIN).unwrap() {
            Went::OnlyTried => "tried\n".to_owned(),
            Went::Runs(runs) => runs.iter().map(said).collect(),
        };
        here += "--\n";
    }
    here += &format!("{}\n{}\n", view::only_tried("feat/x", MAIN), view::tried("try/x"));
    assert_eq!(github::went("try/x", MAIN).unwrap(), Went::OnlyTried);
    here += "tried\n";

    let script = r#"set -euo pipefail; source "$0"
        gh() {
            local on="" query=""
            while (( $# )); do case $1 in --branch) on=$2 ;; --jq) query=$2 ;; esac; shift; done
            jq -r --arg on "$on" "map(select(\$on == \"\" or .headBranch == null or .headBranch == \$on)) | $query" <<<"$runs_there"
        }
        while IFS= read -r runs_there; do ci_runs feat/x "$1" | sed -E $'s/^(skipped|neutral)\t/nothing\t/'; echo --; done
        ci_tried feat/x "$1"; ci_tried try/x "$1"; ci_runs try/x "$1""#;
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../skills/heel-watch/ci-runs.sh");
    let mut bash = Command::new("bash");
    let mut bash = bash.args(["-c", script, file, MAIN]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let lines: String = all.iter().map(|runs| format!("{}\n", json!(runs))).collect();
    let mut stdin = bash.stdin.take().unwrap();
    std::thread::spawn(move || stdin.write_all(lines.as_bytes()).unwrap());
    let there = bash.wait_with_output().unwrap();
    assert!(there.status.success());
    assert_eq!(here, String::from_utf8(there.stdout).unwrap());
    // Each kind was among them.
    let kinds: BTreeSet<&str> = here.lines().map(|line| line.split('\t').next().unwrap()).collect();
    for kind in ["success", "nothing", "unchecked", "failure", "cancelled", "timed_out", "in_progress", "queued", "tried"] {
        assert!(kinds.contains(kind), "none was {kind}");
    }
}
