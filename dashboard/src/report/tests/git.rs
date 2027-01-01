//! The report with the real git: how far a branch is where no GitHub says so, which is told by git's history, and what the other
//! scripts write down in it.

use crate::world::World;
use serde_json::json;

/// Topics feat/t1, feat/t2 and so on, each with the status of its lead.
fn topics(w: &World, all: &[&str]) {
    for (n, status) in (1..).zip(all) {
        w.topic(&format!("w{n}"), &format!("feat/t{n}"), status);
    }
}

/// In the worktree of feat/t<n>.
#[track_caller]
fn git_in(w: &World, n: i32, args: &str) {
    w.git(&format!("-C {} {args}", w.tree(&format!("feat/t{n}"))));
}

#[test]
fn without_github_git_says_how_far_it_is() {
    let mut w = World::with_git();
    w.settings("- Merge: you");
    w.with("not-github");
    topics(&w, &["working", "idle", "idle", "idle", "blocked", "idle", "idle", "idle", "idle"]);
    for n in [1, 3, 4, 5, 6, 7, 9] {
        w.commit(&format!("feat/t{n}"));
    }
    w.mark("feat/t4", "coordChecked", &w.head("feat/t4"));
    w.runs(700, 1, "claude");
    w.labelled("w6", 700);
    w.git("merge -q --no-ff -m Merged feat/t7");
    git_in(&w, 8, "merge -q --ff-only main"); // it only follows, and has done nothing
    git_in(&w, 9, "reset -q --hard main"); // that was a try
    w.report(113, 30);
    w.has("9 open · 1 recently merged · not on GitHub");
    w.lacks("gh can't read");
    w.has("work    review  merged");
    for (name, row) in [
        ("feat-t1", "working      ◉━━━━━━━○───────○  0m"),
        ("feat-t2", "idle         ◉───────○───────○  0m"),
        ("feat-t3", "to check     ●━━━━━━━◉───────○  0m"),
        ("feat-t4", "your review  ●━━━━━━━●───────○  0m"),
        ("feat-t5", "needs you    ◉───────○───────○  0m"),
        ("feat-t6", "reviewing    ●━━━━━━━◉━━━━━━━○  0m"),
        ("feat-t7", "idle         ●━━━━━━━●━━━━━━━●  0m"),
        ("feat-t8", "idle         ◉───────○───────○  0m"),
        ("feat-t9", "idle         ◉───────○───────○  0m"),
    ] {
        w.row_ends(name, row);
    }
    w.has("  ✓ work-on-feat/t7");
    w.chat();
    w.has("**app** · 9 open · 1 needs you · not on GitHub");
    for line in ["- **feat-t2**: idle\n", "- **feat-t4**: your review · reviewed\n", "- **feat-t7**: idle · merged\n"] {
        w.has(line);
    }
    w.has("- work-on-feat/t7");
    w.lacks("pull request");
}

#[test]
fn only_commits_still_on_a_branch_can_be_merged() {
    let mut w = World::with_git();
    w.with("not-github");
    topics(&w, &["idle"; 6]);
    for n in 1..=6 {
        w.commit(&format!("feat/t{n}"));
        let merge = format!("merge -q --no-ff -m Merged feat/t{n}");
        match n {
            1 => {
                git_in(&w, n, "commit -q --allow-empty -m two");
                git_in(&w, n, "reset -q --hard HEAD~1");
                w.git(&merge);
            }
            // Thrown away, from here on.
            2 => git_in(&w, n, "switch -q -C feat/t2 main"),
            3 => {
                git_in(&w, n, "switch -q --detach");
                w.git("branch -q -f feat/t3 main");
                git_in(&w, n, "switch -q feat/t3");
            }
            // Its commit is another one now.
            4 => {
                git_in(&w, n, "rebase -q main");
                w.git("merge -q feat/t4");
            }
            5 => {
                git_in(&w, n, "reset -q --hard main");
                git_in(&w, n, "rebase -q main");
            }
            // It follows after its merge.
            _ => {
                w.git(&merge);
                git_in(&w, n, "reset -q --hard main");
            }
        }
    }
    w.report(113, 30);
    for n in [1, 4, 6] {
        w.row_ends(&format!("feat-t{n}"), " ●━━━━━━━●━━━━━━━●  0m");
    }
    for n in [2, 3, 5] {
        w.row_ends(&format!("feat-t{n}"), " ◉───────○───────○  0m");
    }
}

/// git alone tells that there's no GitHub.
#[test]
fn what_was_merged_without_github_is_from_git() {
    let mut w = World::with_git();
    w.with("gh-down");
    let day = |day: f64| w.state().now += day * 86_400.0;
    for branch in ["feat/m1", "feat/m2"] {
        w.new_branch(branch);
        day(1.0);
        w.commit(branch);
    }
    w.git("remote remove origin");
    w.git("merge -q feat/m1"); // only ahead: that leaves no commit
    day(1.0);
    w.git("merge -q -m Merged feat/m2");
    w.git("commit -q --allow-empty -m by-hand");
    w.report(50, 22);
    w.has("not on GitHub");
    w.in_order(&["merged", "✓ work-on-feat/m2", "✓ work-on-feat/m1"]);
    for other in ["by-hand", "Merged", "can't read"] {
        w.lacks(other);
    }
}

/// How a topic stands with the one that it waits for is up to waiting.sh, and what is queued to start-lead.sh.
#[test]
fn it_goes_by_the_scripts_for_what_stands_still() {
    let mut w = World::with_git();
    w.settings("- Workers: 1");
    w.topic("w1", "feat/a", "working");
    w.topic("w2", "feat/b", "idle");
    w.commit("feat/a");
    assert!(crate::topic::topic(&["feat/b", "waits", "feat/a"]).is_ok());
    w.write("x.md", "do x");
    w.state().sets.insert("HERDR_ENV", "1".to_owned());
    let (mut lines, brief) = (vec![], w.folder().join("x.md"));
    let words = ["fix/late", "--brief", brief.to_str().unwrap()];
    assert!(crate::lead::start_lead(&words, &mut |line| lines.push(line.to_owned())).is_ok(), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("queued fix/late")), "{lines:?}");
    w.report(113, 22);
    w.row_has("feat-b", " waiting ");
    w.row_has("fix-late", " queued ");
    w.in_order(&["feat-a", "feat-b", "    for feat-a", "fix-late", "    limited by Busy at once (1)"]);
    // Renamed, it has the same row as before.
    let a = w.tree("feat/a");
    w.git(&format!("-C {a} branch -m feat/better"));
    w.report(113, 22);
    w.has("    for feat-a");
    w.git(&format!("-C {a} branch -m feat/a"));
    let later = "2099-01-01T00:00:00Z";
    let commit = json!({"oid": "0123456789012345678901234567890123456789"});
    w.merged("feat/a", 2, json!({"mergedAt": later, "closedAt": later, "mergeCommit": commit}));
    w.report(113, 22);
    w.row_has("feat-b", " idle ");
    w.has("    feat-a is merged, so it can go on");
    // The report only looks: that is still for the coordinator to be told.
    let mut told = vec![];
    crate::waiting::waiting(false, &mut |line| told.push(line.to_owned())).unwrap();
    assert!(told.iter().any(|line| line.starts_with("go    feat/b")), "{told:?}");
}
