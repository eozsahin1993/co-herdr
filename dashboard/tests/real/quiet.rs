//! quiet.sh with the real git, and with a program that is gone by then. All else is in dashboard/src/quiet/tests/.

use crate::check::Check;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process;

/// The one lead, on feat/x in workspace w1. Nothing but what `notes` says is written down about it.
fn lead(c: &Check, status: &str) -> PathBuf {
    let tree = c.worktree("feat/x");
    c.workspace("w1", &tree, "feat-x");
    c.agent("feat-x", status, &tree);
    tree
}

fn notes(c: &Check, more: &Value) {
    let mut all = json!({"version": 1, "role": "lead", "pid": process::id()});
    all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    c.write("code/app/.git/worktrees/feat-x/turns/feat-x.json", all.to_string());
}

/// What it prints, with one blank for many.
#[track_caller]
fn quiet(c: &Check) -> Vec<String> {
    c.asks("heel quiet").lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

#[test]
fn a_commit_is_after_what_was_handed_over() {
    let c = Check::new();
    let tree = lead(&c, "idle");
    let turn = json!({"n": 2, "how": "done", "ended": 1, "waits": []});
    notes(&c, &json!({"turn": turn, "handover": {"state": "ready", "turn": 2, "commit": c.commit("feat/x")}}));
    assert_eq!(quiet(&c), ["read feat-x idle handed over: ready"]);
    c.within(&tree, || c.passes("git commit -q --allow-empty -m more"));
    assert_eq!(quiet(&c), ["read feat-x idle"]);
    // That job is another process's by now, which has the same number.
    let turn = json!({"n": 2, "how": "done", "ended": 1, "waits": [{"type": "shell"}]});
    notes(&c, &json!({"turn": turn}));
    assert_eq!(quiet(&c), ["wait feat-x idle"]);
    notes(&c, &json!({"turn": turn, "pid_began": "another time"}));
    assert_eq!(quiet(&c), ["read feat-x idle"]);
}

#[test]
fn what_the_user_wrote_is_about_each_branch_that_the_worktree_was_on() {
    let c = Check::new();
    let tree = lead(&c, "idle");
    let on = |words: &[&str]| c.within(&tree, || c.passes(&[&["git", "checkout", "-q"], words].concat()[..]));
    notes(&c, &json!({"user_wrote": 90, "ordered": 50, "turn": {"n": 2, "how": "done", "ended": 1, "waits": []}}));
    on(&["-b", "feat/part-two"]);
    let said = quiet(&c);
    assert!(said.len() == 1 && said[0].starts_with("read feat-x idle the user wrote to it at "), "{said:?}");
    on(&["feat/x"]);
    c.write("fake/agents", "");
    c.write("fake/workspaces", "");
    assert!(quiet(&c)[0].starts_with("read feat/x gone the user wrote to it at "), "{}", c.out());
    // Their word that one of its branches can be merged isn't about the others.
    on(&["feat/part-two"]);
    c.passes("heel topic feat/x merge 'merge it'");
    assert!(quiet(&c)[0].starts_with("read feat/part-two gone "), "{}", c.out());
    c.lacks("feat/x ");
    notes(&c, &json!({"user_wrote": 90, "ordered": 95}));
    assert_eq!(quiet(&c), Vec::<String>::new());
}

#[test]
fn a_branch_is_known_by_its_name_alone() {
    let c = Check::new();
    let tree = lead(&c, "idle");
    let git = |words: &str| c.within(&tree, || c.passes(format!("git {words}").as_str()));
    // Without a commit yet, and with another one that differs only in its letters, which a Mac takes for the same file.
    git("checkout -q --orphan feat/new");
    git("config branch.feat/new.coordHold true");
    assert_eq!(quiet(&c), ["read feat-x idle on hold: the user talks with its lead"]);
    git("branch Feat/held main");
    git("config branch.Feat/held.coordHold true");
    // Of a setting that is there twice, the last one counts.
    git("config branch.Feat/held.coordHoldWhy before");
    git("config --add branch.Feat/held.coordHoldWhy 'until Friday'");
    let held = "read Feat/held gone on hold: until Friday";
    assert_eq!(quiet(&c), ["read feat-x idle on hold: the user talks with its lead", held]);
    git("checkout -q feat/x");
    git("checkout -q --detach");
    git("branch -D Feat/held");
    assert_eq!(quiet(&c), ["read feat-x idle"]);
}

/// An update removes the program of the version before while that still asks around.
#[test]
fn what_waits_comes_below_also_if_the_program_is_gone_by_then() {
    let c = Check::new();
    lead(&c, "done");
    c.worktree("feat/y");
    c.passes("heel topic feat/y waits feat/x");
    let (program, gh) = (c.is_set("HEEL"), c.made_up("gh"));
    for goes in [false, true] {
        if goes {
            c.script("gh", &format!("#!/bin/sh\nrm -f '{program}'\nexec '{gh}' \"$@\"\n"));
        }
        c.passes("heel quiet");
        c.has("read  feat-x");
        c.has("still feat/y");
        assert_eq!(c.has_file(&program), !goes);
    }
}
