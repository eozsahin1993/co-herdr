//! /heel cleanup in a topic: what goes on once the lead's turn is over, as a process of its own. What it says before is in
//! dashboard/src/cleanup/tests/, and what counts as finished in dashboard/src/sweep/tests/.

use crate::check::{until, Check};
use serde_json::{json, Value};
use std::ops::Deref;
use std::path::PathBuf;

const CLEANUP: &str = "skills/heel/cleanup.sh";
const LOG: &str = "home/.config/heel/state/app.sweep.log";

/// The lead of feat/x, in the middle of its turn, in the workspace w1. What the check runs, it runs there.
struct Lead {
    c: Check,
    tree: PathBuf,
}

impl Deref for Lead {
    type Target = Check;

    fn deref(&self) -> &Check {
        &self.c
    }
}

impl Lead {
    fn new() -> Self {
        let c = Check::new();
        let tree = c.worktree("feat/x");
        c.workspace("w1", &tree, "feat-x");
        c.agent("feat-x", "working", &tree);
        for (name, value) in [("HERDR_WORKSPACE_ID", "w1"), ("HERDR_PANE_ID", "w1"), ("CLEANUP_TICK", "0.1")] {
            c.set(name, value);
        }
        c.cd(&tree);
        let lead = Lead { c, tree };
        lead.is("working");
        lead
    }

    /// And all of its branch is in main.
    fn merged() -> Self {
        let lead = Self::new();
        lead.passes("git commit -q --allow-empty -m work");
        let repo = lead.repo.to_string_lossy().into_owned();
        lead.passes(["git", "-C", &repo, "merge", "-q", "-m", "merge", "feat/x"]);
        lead.passes("git push -q origin main feat/x");
        lead
    }

    /// Each line of that file with what `change` makes of it, all at once.
    fn changes(&self, name: &str, mut change: impl FnMut(&mut Value)) {
        let was = self.text(name);
        let all = was.lines().map(|line| {
            let mut one = serde_json::from_str(line).expect("it's JSON");
            change(&mut one);
            format!("{one}\n")
        });
        self.write(name, all.collect::<String>());
    }

    /// Its status in herdr from now on, and that of its workspace.
    fn is(&self, status: &str) {
        for name in ["fake/workspaces", "fake/agents"] {
            self.changes(name, |one| one["agent_status"] = json!(status));
        }
    }

    /// How many of its turns have ended, as herdr counts them.
    fn turns(&self, count: u32) {
        self.changes("fake/agents", |one| one["completion_seq"] = json!(count));
    }

    fn log(&self) -> String {
        self.text(LOG)
    }

    #[track_caller]
    fn logs(&self, text: &str) {
        until(&format!("the log has: {text}"), || self.log().contains(text));
    }

    #[track_caller]
    fn is_gone(&self) {
        self.logs("w1 feat-x: removed, local branch deleted");
        assert!(!self.tree.exists(), "the worktree is still there");
        self.within(&self.repo.clone(), || self.exits(1, "git show-ref --verify --quiet refs/heads/feat/x"));
    }

    /// It says why in the log and then in herdr, and that's the last thing it does.
    #[track_caller]
    fn stays_and_says(&self, why: &str) {
        self.logs(why);
        until(&format!("herdr shows: {why}"), || {
            self.text("fake/calls").lines().any(|call| call.contains("wasn't cleaned up") && call.contains(why))
        });
        self.called("herdr notification show feat-x wasn't cleaned up");
        self.is_there();
    }

    #[track_caller]
    fn is_there(&self) {
        assert!(self.tree.exists(), "it's gone: {}", self.log());
        self.not_called("worktree remove");
    }

    /// The log is there from when something waits. Looking for the process would find that of another check, too.
    #[track_caller]
    fn nothing_waits(&self) {
        assert!(!self.has_file(LOG), "something waits to remove it: {}", self.log());
    }

    /// What the user saw, as the last call printed it.
    fn state(&self) -> String {
        self.out().lines().find_map(|line| line.strip_prefix("state: ")).expect("it printed a state").to_owned()
    }
}

#[test]
fn a_finished_topic_goes_once_its_leads_turn_is_over() {
    for topic in ["", "feat/x"] {
        let lead = Lead::merged();
        lead.passes([CLEANUP, topic]);
        lead.has("feat-x: done (all in main)");
        lead.has("as soon as your turn is over");
        // It has looked at the lead many times by then.
        let looks = || lead.text("fake/calls").matches("herdr agent list").count();
        let before = looks();
        until("it looks at the lead again and again", || looks() > before + 5);
        lead.is_there();
        lead.is("idle");
        lead.is_gone();
        lead.logs("w1 feat-x: removed, local branch deleted, remote branch deleted");
    }
}

#[test]
fn it_stays_if_the_lead_goes_on_or_something_opens_meanwhile() {
    let lead = Lead::merged();
    // The lead goes on right after the first look that finds it idle.
    lead.write("goes-on", "");
    let herdr = lead.made_up("herdr");
    let on = lead.at("goes-on");
    lead.script(
        "herdr",
        &format!(
            r#"#!/bin/bash
said=$("{herdr}" "$@") || exit
echo "$said"
if [[ "$1 $2" == "agent list" && $said == *'"idle"'* && -e "{on}" ]]; then
  rm "{on}"; sed 's/"idle"/"working"/' "$FAKE/agents" >"$FAKE/works"; mv "$FAKE/works" "$FAKE/agents"
fi
"#
        ),
    );
    lead.passes(CLEANUP);
    lead.is("idle");
    lead.stays_and_says("its lead went on after /heel cleanup");
    assert!(!lead.has_file("goes-on"), "it didn't look while the lead was idle");
    lead.passes(CLEANUP);
    // First the worker, as the lead's turn is all that it waits for.
    let worker = json!({"workspace_id": "w1", "pane_id": "p9", "name": "feat-x-tests", "agent_status": "working"});
    lead.write("fake/agents", format!("{}{worker}\n", lead.text("fake/agents")));
    lead.changes("fake/agents", |one| {
        if one["name"] == "feat-x" {
            one["agent_status"] = json!("done");
        }
    });
    lead.stays_and_says("an agent in it is working");
}

/// A short one, that starts and ends between two looks at the lead: herdr counts the turns that ended.
#[test]
fn a_turn_during_the_last_check_keeps_it() {
    let lead = Lead::merged();
    let gh = lead.made_up("gh");
    lead.script(
        "gh",
        &format!(
            r#"#!/bin/sh
sed 's/"completion_seq":5/"completion_seq":6/' "$FAKE/agents" >"$FAKE/later"; mv "$FAKE/later" "$FAKE/agents"
exec "{gh}" "$@"
"#
        ),
    );
    lead.passes(CLEANUP);
    lead.turns(5);
    lead.is("idle");
    lead.stays_and_says("its lead had another turn meanwhile");
}

#[test]
fn it_is_dropped_only_as_the_user_saw_it() {
    let lead = Lead::new();
    lead.passes("git commit -q --allow-empty -m work");
    let file = lead.tree.join("a");
    lead.write(&file, "a");
    lead.passes("git add a");
    lead.exits(1, CLEANUP);
    let seen = lead.state();
    lead.write(&file, "b");
    lead.exits(1, [CLEANUP, "--drop", &seen]);
    lead.has("isn't as the user saw it");
    lead.nothing_waits();
    lead.passes([CLEANUP, "--drop", &lead.state()]);
    // Another change before it goes: it stays.
    lead.write(&file, "c");
    lead.is("idle");
    lead.stays_and_says("it has changed since the user saw");
    lead.is("working");
    lead.exits(1, CLEANUP);
    lead.passes([CLEANUP, "--drop", &lead.state()]);
    lead.is("idle");
    lead.is_gone();
}
