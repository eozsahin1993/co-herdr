//! The lead of feat/x with its real hook, and what herdr has of it.

use crate::check::Check;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process;

impl Check {
    /// A linked worktree on a new branch from main.
    pub fn worktree(&self, branch: &str) -> PathBuf {
        let path = self.t.join("worktrees").join(branch.replace('/', "-"));
        let words = [
            "git",
            "-C",
            &self.repo.to_string_lossy(),
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            &path.to_string_lossy(),
            "origin/main",
        ];
        self.passes(words);
        path
    }

    /// An open workspace of a worktree.
    pub fn workspace(&self, id: &str, path: &Path, label: &str) {
        let tree = json!({"is_linked_worktree": true, "repo_key": self.repo.join(".git"), "checkout_path": path});
        let line = json!({"workspace_id": id, "label": label, "agent_status": "idle", "worktree": tree});
        self.adds("fake/workspaces", &line.to_string());
    }

    /// The only agent that herdr has.
    pub fn agent(&self, name: &str, status: &str, folder: &Path) {
        let one = json!({"workspace_id": "w1", "pane_id": "w1", "name": name, "agent_status": status, "cwd": folder});
        self.write("fake/agents", format!("{one}\n"));
    }

    /// The lead feat-x on feat/x in its worktree, with the hook, and a process that lives: this one. What the check itself runs, is the
    /// coordinator's.
    pub fn lead(&self, status: &str) -> Lead<'_> {
        let tree = self.worktree("feat/x");
        self.set("WAIT_DEAD", "0"); // the made-up herdr knows at once who is gone
        self.set("CLAUDE_PID", process::id().to_string());
        let file = self.repo.join(".git/worktrees/feat-x/turns/feat-x.json").to_string_lossy().into_owned();
        let lead = Lead { c: self, tree, file };
        lead.now_is(status);
        lead.event("SessionStart", json!({"source": "startup"}));
        lead
    }
}

pub struct Lead<'a> {
    c: &'a Check,
    pub tree: PathBuf,
    /// Where its hook writes down its turns.
    pub file: String,
}

impl Lead<'_> {
    /// Its hook gets that event. What it answers.
    #[track_caller]
    pub fn event(&self, name: &str, more: Value) -> String {
        let mut event = json!({"hook_event_name": name});
        event.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let set = format!("TURN_FILE={}", self.file);
        self.c.within(&self.tree, || self.c.with(&event.to_string(), [set.as_str(), "skills/heel-watch/hook.sh"]));
        self.c.out()
    }

    /// The coordinator told it something, and so a turn begins.
    pub fn is_asked(&self) {
        self.event("UserPromptSubmit", json!({"prompt": "From the coordinator: do it"}));
    }

    /// Its turn is over, with that as its last word.
    #[track_caller]
    pub fn stops(&self, said: &str) -> String {
        let more =
            json!({"stop_hook_active": false, "last_assistant_message": said, "background_tasks": [], "session_crons": []});
        self.event("Stop", more)
    }

    /// Its state in herdr.
    pub fn now_is(&self, status: &str) {
        self.c.agent("feat-x", status, &self.tree);
    }

    /// What is written down.
    pub fn notes(&self) -> Value {
        serde_json::from_str(&self.c.text(&self.file)).expect("it's JSON")
    }

    /// Its pane has a question open, as the AskUserQuestion tool shows it.
    pub fn shows_a_question(&self) {
        let screen = "Which one?\n❯ 1. Blue\n  2. Red\n\nEnter to select · ↑/↓ to navigate · Esc to\ncancel\n";
        self.c.write("fake/screen-w1", screen);
        self.now_is("blocked");
    }
}

/// The event that the answer of a hook is for, and what it tells the agent.
pub fn told(answer: &str) -> (String, String) {
    let answer: Value = serde_json::from_str(answer).unwrap_or_else(|_| panic!("it told it nothing: {answer}"));
    let word = |name: &str| answer["hookSpecificOutput"][name].as_str().unwrap_or_default().to_owned();
    (word("hookEventName"), word("additionalContext"))
}
