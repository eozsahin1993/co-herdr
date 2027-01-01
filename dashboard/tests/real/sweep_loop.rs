//! The hourly cleanup, with rounds a second apart: one loop for each Claude session, of which one has the repo's lock and sweeps. What
//! its lock says and how long it waits by itself is in dashboard/src/hourly/tests/.

use crate::check::{until, Check};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

const LOOP: &str = "skills/heel-cleanup/sweep-loop.sh";
const LOG: &str = "home/.config/heel/state/app.sweep.log";

/// The processes of a session's loops. One that starts a program of its own looks like more for a moment, but never like fewer.
fn processes(session: u32) -> Vec<String> {
    let found =
        Command::new("pgrep").args(["-f", &format!("sweep-loop[.]sh --run {session} ")]).output().expect("pgrep is there");
    String::from_utf8_lossy(&found.stdout).lines().map(str::to_owned).collect()
}

fn loops(session: u32) -> usize {
    processes(session).len()
}

/// Whether that process is there.
fn lives(process: &str) -> bool {
    Command::new("ps").args(["-p", process]).stdout(Stdio::null()).status().expect("ps is there").success()
}

/// What starts the loops: stand-ins for Claude sessions, each a process that only lives.
struct Sessions {
    c: Check,
    all: RefCell<Vec<Child>>,
    now: Cell<u32>,
}

impl Deref for Sessions {
    type Target = Check;

    fn deref(&self) -> &Check {
        &self.c
    }
}

impl Sessions {
    /// The first one, which commands are from until there is a `next`.
    fn new() -> Self {
        let c = Check::new();
        c.set("SWEEP_EVERY", "1");
        c.set("SWEEP_TICK", "0.1");
        let its = Sessions { c, all: RefCell::default(), now: Cell::default() };
        its.next();
        its
    }

    fn next(&self) -> u32 {
        let one = Command::new("sleep").arg("120").stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("sleep is there");
        self.now.set(one.id());
        self.set("CLAUDE_PID", one.id().to_string());
        self.all.borrow_mut().push(one);
        self.now.get()
    }

    fn ends(&self, session: u32) {
        let mut all = self.all.borrow_mut();
        let one = all.iter_mut().find(|one| one.id() == session).expect("it was started here");
        one.kill().and_then(|()| one.wait()).expect("it's ours");
    }

    /// It starts its loop, which then has the lock, or another one's.
    #[track_caller]
    fn starts(&self) {
        self.passes(LOOP);
        self.has("the hourly cleanup of app runs");
    }

    /// The topic of that branch, whose commit is in main too, so that the cleanup calls it done.
    fn topic(&self, branch: &str, space: &str, status: &str) -> PathBuf {
        let (tree, label) = (self.worktree(branch), branch.replace('/', "-"));
        let linked = json!({"is_linked_worktree": true, "repo_key": self.repo.join(".git"), "checkout_path": tree});
        self.within(&tree, || self.passes(["git", "commit", "-q", "--allow-empty", "-m", branch]));
        self.passes(["git", "merge", "-q", "-m", "merge", branch]);
        self.passes("git push -q origin main");
        self.adds(
            "fake/agents",
            &json!({"workspace_id": space, "pane_id": space, "name": label, "agent_status": status, "cwd": tree}).to_string(),
        );
        self.adds(
            "fake/workspaces",
            &json!({"workspace_id": space, "label": label, "agent_status": status, "worktree": linked}).to_string(),
        );
        tree
    }

    /// GitHub never answers. Gives the process that asked, once there is one.
    fn hangs(&self) -> impl Fn() -> String + '_ {
        self.script("gh", "#!/bin/sh\necho $$ >>\"$FAKE/hung\"\nexec sleep 600\n");
        || {
            until("a round asks GitHub", || !self.text("fake/hung").is_empty());
            self.text("fake/hung").lines().next().unwrap().to_owned()
        }
    }

    /// "<pid>|<start>|<pid>|<start>", of the loop and of its session. "" if nobody has it.
    fn lock(&self) -> String {
        let lock = fs::read_link(self.repo.join(".git/heel-sweep"));
        lock.map(|text| text.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn has_lock(&self, session: u32) -> bool {
        self.lock().split('|').nth(2) == Some(&session.to_string())
    }

    #[track_caller]
    fn logs(&self, text: &str) {
        until(&format!("the log has: {text}"), || self.text(LOG).contains(text));
    }
}

impl Drop for Sessions {
    /// A loop ends with its session, and only then the folder can go. One that is broken doesn't stay behind either.
    fn drop(&mut self) {
        let all = self.all.get_mut();
        for one in all.iter_mut() {
            let _ = one.kill();
            let _ = one.wait();
        }
        let began = Instant::now();
        while all.iter().any(|one| loops(one.id()) > 0) && began.elapsed() < Duration::from_secs(30) {
            thread::sleep(Duration::from_millis(50));
        }
        for process in all.iter().flat_map(|one| processes(one.id())) {
            let _ = Command::new("kill").args(["-KILL", &process]).status();
        }
    }
}

#[test]
fn it_removes_what_is_done_and_says_so_only_in_its_log() {
    let its = Sessions::new();
    let [_, blocked, working] = [("feat/x", "w1", "idle"), ("feat/y", "w2", "blocked"), ("feat/z", "w3", "working")]
        .map(|(branch, space, status)| its.topic(branch, space, status));
    its.starts();
    its.logs("w1 feat-x: removed");
    let rounds = || its.text("fake/calls").lines().filter(|call| call.starts_with("herdr workspace list")).count();
    until("it has looked three times", || rounds() >= 3);
    assert!(blocked.exists() && working.exists(), "it removed one that isn't idle: {}", its.text(LOG));
}

#[test]
fn it_goes_on_after_a_failed_round() {
    let its = Sessions::new();
    its.write("fake/gh-down", "");
    let tree = its.topic("feat/x", "w1", "idle");
    its.starts();
    its.logs("that round failed");
    assert!(tree.exists(), "removed with GitHub unreachable");
    its.remove("fake/gh-down");
    its.logs("w1 feat-x: removed");
}

#[test]
fn it_stops_a_round_that_hangs() {
    let its = Sessions::new();
    its.set("SWEEP_LIMIT", "3");
    let hung = its.hangs();
    its.starts();
    let asks = hung();
    its.logs("the round took over 3 seconds, stopped");
    its.logs("that round failed");
    until("what hung is over", || !lives(&asks));
}

#[test]
fn only_one_runs_per_repo() {
    let its = Sessions::new();
    its.starts();
    let first = its.lock();
    its.passes(LOOP);
    its.has("already runs");
    its.cd(its.worktree("other/tree"));
    its.passes(LOOP);
    its.has("already runs");
    assert_eq!(its.lock(), first);
    until("there is one loop", || loops(its.now.get()) == 1);
}

/// Two coordinators in one repo: the second one's loop waits for the first to end.
#[test]
fn a_second_session_stands_by_and_takes_over() {
    let its = Sessions::new();
    its.starts();
    let (first, held) = (its.now.get(), its.lock());
    let second = its.next();
    its.starts();
    its.passes(LOOP);
    its.has("already runs");
    // Long enough for a round, and for many looks at the lock.
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(its.lock(), held);
    its.ends(first);
    until("the second one has the lock", || its.has_lock(second));
    its.topic("feat/x", "w1", "idle");
    its.logs("w1 feat-x: removed");
}

/// The same session, at the same moment, over an old lock: both may run, but only one has the lock and sweeps. The second one may still
/// take it from the first, once. Then it stays.
#[test]
fn two_started_at_once_leave_one_sweeping() {
    let its = Sessions::new();
    std::os::unix::fs::symlink("1|long ago|1|long ago", its.repo.join(".git/heel-sweep")).unwrap();
    let both = [LOOP, LOOP].map(|one| its.c.starts(one));
    for one in both {
        one.ends();
    }
    until("its session has the lock", || its.has_lock(its.now.get()));
    until("it stays with one", || {
        let first = its.lock();
        thread::sleep(Duration::from_millis(800));
        !first.is_empty() && its.lock() == first
    });
}

#[test]
fn it_ends_with_its_session() {
    let its = Sessions::new();
    its.set("SWEEP_EVERY", "600");
    its.starts();
    let session = its.now.get();
    its.ends(session);
    until("its loop is over", || loops(session) == 0);
    assert_eq!(its.lock(), "", "the lock is still there");
}

/// After a restart the old loop hasn't noticed yet that its session is gone.
#[test]
fn a_new_session_takes_over_from_a_dead_one() {
    let its = Sessions::new();
    its.set("SWEEP_TICK", "600");
    its.starts();
    let (old, held) = (its.now.get(), its.lock());
    its.ends(old);
    let new = its.next();
    its.set("SWEEP_TICK", "0.1");
    its.starts();
    until("the new one has the lock", || its.has_lock(new));
    until("there is one loop", || loops(new) == 1);
    assert_eq!(loops(old), 1, "the old one had ended, so this shows nothing");
    its.passes(["kill", held.split('|').next().unwrap()]);
    until("the old loop is over", || loops(old) == 0);
    assert!(its.has_lock(new), "it took the lock with it");
}

/// With all that the round has started, and the lock is free for the next one. But not when only its terminal closes.
#[test]
fn it_ends_when_it_is_told_to() {
    let its = Sessions::new();
    let hung = its.hangs();
    its.starts();
    let asks = hung();
    let held = its.lock();
    let its_loop = held.split('|').next().unwrap();
    its.passes(["kill", "-HUP", its_loop]);
    thread::sleep(Duration::from_millis(300));
    assert!(lives(its_loop), "it ended with its terminal");
    let told = Instant::now();
    its.passes(["kill", its_loop]);
    until("the loop is over", || !lives(its_loop));
    until("and what it had started", || !lives(&asks));
    assert!(told.elapsed() < Duration::from_secs(20), "only the 30 seconds that GitHub has for an answer ended it");
    assert_eq!(its.lock(), "", "the lock is still there");
}
