//! The lead of feat/x with its real hook, and what herdr has of it.

use crate::check::{until, Check, Started};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process;

/// What Claude Code runs at each event.
pub const HOOK: &str = "skills/heel-watch/hook.sh";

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
        let lead = Lead { c: self, tree, file, is_worker: false };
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
    is_worker: bool,
}

impl Lead<'_> {
    /// Its hook gets that event. What it answers.
    #[track_caller]
    pub fn event(&self, name: &str, more: Value) -> String {
        let mut event = json!({"hook_event_name": name});
        event.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.gets(&event.to_string())
    }

    /// The same with that as it is.
    #[track_caller]
    pub fn gets(&self, event: &str) -> String {
        self.runs(event, &[HOOK]);
        self.c.out()
    }

    /// It runs that itself, with that to read.
    #[track_caller]
    pub fn runs(&self, given: &str, words: &[&str]) {
        self.within(words, |words| self.c.with(given, words));
    }

    /// And it goes on beside the check, as a group.
    pub fn starts(&self, given: &str, words: &[&str]) -> Started<'_> {
        self.within(words, |words| self.c.starts_a_group(given, words))
    }

    /// Its hook gets that, and is ended as `ends` does it, as soon as that file is there.
    #[track_caller]
    pub fn is_ended_at(&self, file: &str, event: &Value, also: &[&str], ends: impl FnOnce(&Started)) {
        let mut hook = self.starts(&event.to_string(), &[also, &[HOOK]].concat());
        until("it comes to that", || self.c.has_file(file) || !hook.is_running());
        assert!(self.c.has_file(file), "it never came to that");
        ends(&hook);
        hook.ends();
    }

    fn within<T>(&self, words: &[&str], runs: impl FnOnce(&[&str]) -> T) -> T {
        let set = format!("TURN_FILE={}", self.file);
        let worker: &[&str] = if self.is_worker { &["HEEL_WORKER=1"] } else { &[] };
        self.c.within(&self.tree, || runs(&[&[set.as_str()], worker, words].concat()))
    }

    /// A worker of it, in the same worktree.
    pub fn worker(&self, name: &str) -> Lead<'_> {
        let file = Path::new(&self.file).with_file_name(format!("{name}.json")).to_string_lossy().into_owned();
        Lead { c: self.c, tree: self.tree.clone(), file, is_worker: true }
    }

    /// The coordinator told it something, and so a turn begins.
    pub fn is_asked(&self) {
        self.is_told("From the coordinator: do it");
    }

    /// Somebody writes that into its pane.
    pub fn is_told(&self, text: &str) -> String {
        self.event("UserPromptSubmit", json!({"prompt": text}))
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

    /// The folder with that.
    pub fn turns(&self) -> &Path {
        Path::new(&self.file).parent().unwrap()
    }

    /// What its hook leaves beside it where something had to be written down and couldn't.
    pub fn marks(&self) -> Vec<PathBuf> {
        let of = format!("{}.unknown.", self.file);
        let all = fs::read_dir(self.turns()).unwrap().map(|file| file.unwrap().path());
        all.filter(|file| file.to_string_lossy().starts_with(&of)).collect()
    }

    pub fn mark(&self) {
        self.c.write(format!("{}.unknown.a", self.file), "");
    }

    /// Whether what is written down counts: it can be read, and there is no mark beside it.
    pub fn is_known(&self) -> bool {
        let notes: Value = serde_json::from_str(&self.c.text(&self.file)).unwrap_or_default();
        self.marks().is_empty() && notes["version"] == 1
    }

    /// What may-merge says of what the user wrote to it or its workers.
    pub fn talks(&self) -> String {
        self.c.exits_any("heel may-merge feat/x feat/x");
        self.c.has("no open pull request from feat/x"); // else it didn't come to that, and nothing would mean nothing
        let said = self.c.out();
        let of = |line: &&str| line.contains("the user wrote to") || line.contains("nobody knows whether the user wrote to");
        said.lines().filter(of).collect()
    }

    /// Someone else writes there, for as long as this is kept.
    pub fn is_locked(&self) -> File {
        let lock = File::options().append(true).create(true).open(self.turns().join(".lock")).unwrap();
        lock.lock().unwrap();
        lock
    }

    /// A review that this session began: the pane that reviews, and the one that asked. Its file.
    pub fn a_review(&self, by: &str, pane: &str) -> String {
        let data = self.c.asks(["bash", "-c", r#"source "$1/bin/installed.sh"; echo "$data""#, "_", &self.c.at("heel")]);
        let file = format!("{data}/state/reviews/{}-11.json", process::id());
        let review = json!({"kind": "diff", "by": by, "pane": pane, "branch": "feat/x", "commit": "abc", "repo": "x"});
        self.c.write(&file, review.to_string());
        file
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
