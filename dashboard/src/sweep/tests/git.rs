//! A topic with the real git, for what sweep.sh finds and removes: no made-up one would show what a worktree or a branch really loses.

use crate::start::Stop;
use crate::sweep::asked;
use crate::world::World;
use serde_json::{json, Value};
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};

/// What it said, also on the side.
pub struct Said(String);

impl Said {
    pub fn of(lines: &[String]) -> Self {
        Said(lines.join("\n"))
    }

    #[track_caller]
    pub fn has(&self, text: &str) -> &Self {
        assert!(self.0.contains(text), "not there: {text}\n{}", self.0);
        self
    }

    #[track_caller]
    pub fn lacks(&self, text: &str) -> &Self {
        assert!(!self.0.contains(text), "there: {text}\n{}", self.0);
        self
    }

    #[track_caller]
    pub fn is(&self, text: &str) {
        assert_eq!(self.0, text);
    }

    pub fn lines(&self) -> std::str::Lines<'_> {
        self.0.lines()
    }

    /// What the user agrees to lose, as --check gives it.
    #[track_caller]
    pub fn state(&self) -> String {
        let state =
            self.0.lines().find_map(|line| line.strip_prefix("state: ")).unwrap_or_else(|| panic!("no state: {}", self.0));
        assert!(state.len() == 12 && state.bytes().all(|c| c.is_ascii_hexdigit()), "{state}");
        state.to_owned()
    }
}

/// The topic feat/x, open in the workspace w1. Its lead would be in the pane w1:p1.
pub struct Topic(World);

impl Deref for Topic {
    type Target = World;

    fn deref(&self) -> &World {
        &self.0
    }
}

/// With nothing committed, and nobody in it.
pub fn topic() -> Topic {
    let its = repo();
    its.begins("w1", "feat/x");
    its
}

/// The same with a commit that is in main too.
pub fn merged() -> Topic {
    let its = topic();
    its.commit("feat/x");
    its.lands("feat/x");
    its.push("feat/x");
    its
}

/// Without any topic.
pub fn repo() -> Topic {
    Topic(World::with_git())
}

impl Topic {
    // --- sweep.sh ---

    fn ends(&self, words: &str, turn: Option<&str>) -> (Said, i32) {
        self.state().warned.clear();
        if let Some(turn) = turn {
            self.state().sets.insert("HEEL_LEAD_TURN", turn.to_owned());
        }
        let words: Vec<&str> = words.split_whitespace().collect();
        let mut lines = vec![];
        let done = asked(&words, &mut |line| lines.push(line.to_owned()));
        self.state().sets.remove("HEEL_LEAD_TURN");
        let (why, status) = done.map_or_else(|Stop(why, status)| (why, status), |()| (String::new(), 0));
        lines.append(&mut self.state().warned);
        lines.extend(Some(why).filter(|why| !why.is_empty()));
        (Said(lines.join("\n")), status)
    }

    /// Whether it does all of it or not.
    pub fn runs(&self, words: &str) -> Said {
        self.ends(words, None).0
    }

    #[track_caller]
    pub fn passes(&self, words: &str) -> Said {
        let (said, status) = self.ends(words, None);
        assert_eq!(status, 0, "{words}: {}", said.0);
        said
    }

    /// The same for a lead that asked for it itself, after that turn.
    #[track_caller]
    pub fn passes_after(&self, turn: &str, words: &str) -> Said {
        let (said, status) = self.ends(words, Some(turn));
        assert_eq!(status, 0, "{words}: {}", said.0);
        said
    }

    #[track_caller]
    pub fn fails(&self, words: &str, with: i32) -> Said {
        let (said, status) = self.ends(words, None);
        assert_eq!(status, with, "{words}: {}", said.0);
        said
    }

    /// What the list says of feat-x, with one blank for many.
    #[track_caller]
    pub fn is(&self, verdict: &str, branch: &str, why: &str) {
        let Said(all) = self.passes("");
        let line = all.lines().find(|line| line.contains(" w1 ")).unwrap_or_else(|| panic!("not there: {all}"));
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(line, format!("{verdict} w1 feat-x {branch} {why}"));
    }

    /// Nothing was told to go, and its folder is there.
    #[track_caller]
    pub fn is_there(&self) {
        assert!(!self.was_called("worktree remove"), "{}", self.files().text("calls").unwrap());
        assert!(Path::new(&self.tree("feat/x")).is_dir());
    }

    /// Neither the hourly round takes it, nor whoever names it.
    #[track_caller]
    pub fn stays(&self) {
        self.stays_by_itself();
        self.passes("--remove w1").has("left alone");
        self.is_there();
    }

    /// The hourly round says nothing of it. Whoever names it is another matter.
    #[track_caller]
    pub fn stays_by_itself(&self) {
        self.passes("--remove-done").is("");
        self.is_there();
    }

    pub fn was_called(&self, call: &str) -> bool {
        self.files().text("calls").unwrap_or_default().contains(call)
    }

    // --- herdr ---

    /// Another topic, with a worktree of its own.
    pub fn begins(&self, space: &str, branch: &str) {
        self.space(space, branch);
        self.is_now(space, "idle");
    }

    /// A workspace for a folder that is there already, or isn't.
    pub fn opens(&self, space: &str, path: &str, label: &str) {
        let tree = json!({"is_linked_worktree": true, "repo_key": self.common(), "checkout_path": path});
        self.list("workspaces").push(json!({"workspace_id": space, "label": label, "agent_status": "idle", "worktree": tree}));
    }

    /// herdr's one status for all that is in that workspace.
    pub fn is_now(&self, space: &str, status: &str) {
        for one in self.list("workspaces").iter_mut().filter(|one| one["workspace_id"] == space) {
            one["agent_status"] = json!(status);
        }
    }

    /// A pane shows a Claude Code, with that above its input and that below.
    pub fn shows(&self, pane: &str, above: &str, below: &str) {
        let rule = "─".repeat(32);
        self.says(&format!("screen-{pane}"), &format!("{above}\n\n{rule}\n❯\n{rule}\n  {below}\n"));
    }

    // --- git ---

    /// main has all of that branch, here and at the remote.
    pub fn lands(&self, branch: &str) {
        self.git(&format!("merge -q -m merge {branch}"));
        self.git("push -q origin main");
    }

    /// In its worktree.
    #[track_caller]
    pub fn git_there(&self, args: &str) -> String {
        self.git(&format!("-C {} {args}", self.tree("feat/x")))
    }

    /// A file in its worktree.
    pub fn puts(&self, name: &str, text: &str) {
        let file = Path::new(&self.tree("feat/x")).join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// The commit that the remote has as that branch, "" if it has none.
    pub fn at_remote(&self, branch: &str) -> String {
        let all = self.git(&format!("ls-remote origin refs/heads/{branch}"));
        all.split('\t').next().unwrap_or_default().to_owned()
    }

    pub fn has_branch(&self, branch: &str) -> bool {
        !self.git(&format!("for-each-ref refs/heads/{branch}")).is_empty()
    }

    /// Another clone of the remote, on feat/x, with a commit that only that one has.
    pub fn elsewhere(&self) -> String {
        let root = self.folder().to_string_lossy().into_owned();
        let other = format!("{root}/other");
        self.git(&format!("clone -q {root}/origin.git {other}"));
        let begin = if self.at_remote("feat/x").is_empty() { "" } else { " origin/feat/x" };
        self.git(&format!("-C {other} checkout -q -B feat/x{begin}"));
        self.git(&format!("-C {other} commit -q --allow-empty -m from-elsewhere"));
        other
    }

    // --- What is written down of its agents ---

    /// The file about the turns of one in its worktree.
    pub fn file(&self, agent: &str) -> PathBuf {
        PathBuf::from(self.common()).join(format!("worktrees/feat-x/turns/{agent}.json"))
    }

    pub fn has_notes(&self, agent: &str, notes: &Value) {
        self.notes("feat/x", agent, &notes.to_string());
    }

    /// Nobody can read what is written down of that one.
    pub fn is_broken(&self, agent: &str) {
        self.notes("feat/x", agent, "");
    }

    pub fn has_no_notes(&self, agent: &str) {
        fs::remove_file(self.file(agent)).unwrap();
    }

    /// Something had to be written down of that one, and couldn't.
    pub fn has_a_mark(&self, agent: &str) {
        fs::write(self.file(agent).with_extension("json.unknown.a1"), "").unwrap();
    }

    pub fn has_no_marks(&self, agent: &str) {
        fs::remove_file(self.file(agent).with_extension("json.unknown.a1")).unwrap();
    }
}

/// What the agents' files have is JSON, so a test can change one thing in it.
pub fn with(mut notes: Value, name: &str, value: Value) -> Value {
    notes[name] = value;
    notes
}
