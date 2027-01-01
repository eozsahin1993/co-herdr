//! review.sh, which every reviewer reads the change with, and hook.sh, which ends a review in Claude Code, with the real git and real
//! processes. And what the report makes of a review that runs, was forgotten or killed. All else about them is in
//! dashboard/src/review/tests/.

use crate::check::{until, Check, Started};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process;
use std::thread::sleep;
use std::time::Duration;

const REVIEW: &str = "skills/heel-review/review.sh";
const HOOK: &str = "skills/heel-review/hook.sh";
const LEAD: &str = "lead";
const COORDINATOR: &str = "coordinator";

/// The lead of feat/x in the pane w1, with a commit that is pushed, and a coordinator in w9. Each has a Claude Code of its own, a process
/// that lives as long as the check.
struct Topic<'a> {
    c: &'a Check,
    tree: PathBuf,
    lead: Started<'a>,
    coordinator: Started<'a>,
}

fn topic(c: &Check) -> Topic<'_> {
    let tree = c.worktree("feat/x");
    c.workspace("w1", &tree, "feat-x");
    for (pane, name, status, cwd) in [("w1", "feat-x", "done", &tree), ("w9", "app-coord", "idle", &c.repo)] {
        let agent = json!({"workspace_id": pane, "pane_id": pane, "name": name, "agent_status": status, "cwd": cwd});
        c.adds("fake/agents", &agent.to_string());
        c.adds("fake/panes", &json!({"pane_id": pane, "cwd": cwd}).to_string());
    }
    for who in [LEAD, COORDINATOR] {
        c.write(format!("{who}/subagents/none"), "");
        c.write(format!("{who}.jsonl"), "");
    }
    let lives = || c.starts("tail -f /dev/null");
    let topic = Topic { c, tree, lead: lives(), coordinator: lives() };
    topic.commits("work");
    topic
}

impl Topic<'_> {
    fn git(&self, words: &str) -> String {
        self.c.within(&self.tree, || self.c.asks(format!("git {words}").as_str()))
    }

    /// The same with this in it, and pushed. Its id.
    fn commits(&self, message: &str) -> String {
        self.git(&format!("commit -q --allow-empty -m '{message}'"));
        self.pushes()
    }

    fn pushes(&self) -> String {
        self.git("push -qf origin feat/x");
        self.head()
    }

    /// A file in its worktree that is committed.
    fn adds(&self, tree: &Path, file: &str, text: &str) {
        self.c.write(tree.join(file), format!("{text}\n"));
        self.c.within(tree, || {
            self.c.passes("git add .");
            self.c.passes(["git", "commit", "-q", "-m", &format!("feat: {file}")]);
        });
    }

    fn head(&self) -> String {
        self.c.commit("feat/x")
    }

    /// What is set in that one's Claude Code.
    fn sets(&self, who: &str) -> [String; 3] {
        let (process, pane) = if who == LEAD { (self.lead.id(), "w1") } else { (self.coordinator.id(), "w9") };
        [format!("CLAUDE_PID={process}"), format!("HERDR_PANE_ID={pane}"), "HEEL_REVIEW_HOOK=1".to_owned()]
    }

    fn within<T>(&self, who: &str, words: &[&str], runs: impl FnOnce(&[&str]) -> T) -> T {
        let sets = self.sets(who);
        runs(&[&sets.each_ref().map(String::as_str), words].concat())
    }

    /// That one runs it. What it prints.
    #[track_caller]
    fn runs(&self, who: &str, given: &str, words: &[&str]) -> String {
        self.within(who, words, |words| self.c.with(given, words));
        self.c.out()
    }

    /// That subagent of its begins its review. The id of it.
    #[track_caller]
    fn reads(&self, who: &str, agent: &str, kind: &str) -> String {
        let said = self.runs(who, "", &["heel", "review", kind, "feat/x"]);
        let line = json!({"type": "user", "message": {"content": said}});
        self.c.adds(&format!("{who}/subagents/agent-{agent}.jsonl"), &line.to_string());
        let id = said.lines().find_map(|line| line.strip_prefix("Review ")?.split_once(':'));
        id.unwrap_or_else(|| panic!("it has no id: {said}")).0.to_owned()
    }

    fn event(&self, who: &str, name: &str, more: &Value) -> String {
        let mut event = json!({"hook_event_name": name, "transcript_path": self.c.at(&format!("{who}.jsonl"))});
        event.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        event.to_string()
    }

    /// Claude Code runs the hook there. What it answers.
    #[track_caller]
    fn hook(&self, who: &str, name: &str, more: &Value) -> String {
        self.runs(who, &self.event(who, name, more), &[HOOK])
    }

    fn end(&self, who: &str, agent: &str, said: &str) -> Value {
        let file = self.c.at(&format!("{who}/subagents/agent-{agent}.jsonl"));
        json!({"agent_id": "x", "agent_transcript_path": file, "last_assistant_message": said, "stop_hook_active": false})
    }

    /// That subagent is over, with this as its last message.
    #[track_caller]
    fn ends(&self, who: &str, agent: &str, said: &str) -> String {
        self.hook(who, "SubagentStop", &self.end(who, agent, said))
    }

    /// The same, beside the check.
    fn begins_to_end(&self, who: &str, name: &str, more: &Value) -> Started<'_> {
        self.within(who, &[HOOK], |words| self.c.starts_with(&self.event(who, name, more), words))
    }

    /// That one has its program by now, and is where it waits for a lock.
    fn waits(&self, hook: &Started) {
        let args = || self.c.exits_any(format!("ps -ww -o args= -p {}", hook.id()).as_str());
        until("its program runs", || {
            args();
            self.c.out().ends_with(" review-hook")
        });
        pause(700);
    }

    /// What git keeps with the branch: a commit, or nothing.
    fn mark(&self, name: &str) -> String {
        self.c.exits_any(format!("git config --get branch.feat/x.{name}").as_str());
        self.c.out()
    }

    /// Which commits have been reviewed, checked and sent back.
    fn marks(&self) -> [String; 3] {
        ["coordReviewed", "coordChecked", "coordSentBack"].map(|name| self.mark(name))
    }

    /// The labels of the lead's pane.
    fn labels(&self) -> Value {
        let agents = self.c.text("fake/agents");
        let mut agents = agents.lines().map(|line| serde_json::from_str::<Value>(line).unwrap());
        agents.find(|agent| agent["name"] == "feat-x").unwrap()["tokens"].take()
    }

    fn has_labels(&self, number: usize) {
        assert_eq!(self.labels().as_object().map_or(0, serde_json::Map::len), number);
    }

    fn file(&self, id: &str) -> String {
        self.c.at(&format!("home/.config/heel/state/reviews/{id}.json"))
    }

    fn kept(&self, id: &str) -> Value {
        serde_json::from_str(&self.c.text(self.file(id))).unwrap()
    }

    /// Something else is written in the file of that review.
    fn changes(&self, id: &str, change: impl FnOnce(&mut Value)) {
        let mut review = self.kept(id);
        change(&mut review);
        self.c.write(self.file(id), review.to_string());
    }

    /// How many reviews run. One that ended without an answer isn't among them, though its file stays for a late one.
    fn open(&self) -> usize {
        let all = fs::read_dir(self.c.at("home/.config/heel/state/reviews")).unwrap();
        let all = all.map(|file| self.c.text(file.unwrap().path())).filter(|text| !text.is_empty());
        all.filter(|text| serde_json::from_str::<Value>(text).unwrap()["ended"] != true).count()
    }

    /// What the report says of the topic now.
    #[track_caller]
    fn row(&self, word: &str) {
        self.c.passes([&self.c.at("heel/dashboard/show.sh"), "report", "--chat"]);
        self.c.has(&format!("**feat-x**: {word}"));
    }

    /// Its pull request, with CI passed on the last commit.
    fn is_green(&self) {
        let pull = json!({"state": "open", "branch": "feat/x", "headRefName": "feat/x", "number": 7, "title": "feat: x", "body": "Why it is so",
            "headRefOid": self.head(), "base": "main", "statusCheckRollup": [{"name": "tests", "conclusion": "SUCCESS"}]});
        self.c.write("fake/pulls", format!("{pull}\n"));
    }
}

fn pause(ms: u64) {
    sleep(Duration::from_millis(ms));
}

// --- What a reviewer reads ---

#[test]
fn it_prints_the_change_and_how_to_end() {
    let c = Check::new();
    let t = topic(&c);
    t.adds(&t.tree, "new.txt", "text");
    c.write(t.tree.join("later.txt"), "later");
    t.runs(LEAD, "", &[REVIEW, "diff", "feat/x"]);
    for part in ["=== Commits", "feat: new.txt", "+text", "verdict: ok", "changes that aren't committed"] {
        c.has(part);
    }
    for part in ["=== The pull request", "as your last command"] {
        c.lacks(part);
    }
    let checks = || t.runs(COORDINATOR, "", &[REVIEW, "check", "feat/x"]);
    checks();
    c.has("or there is none");
    t.is_green();
    checks();
    for part in ["#7 feat: x", "Why it is so", "tests: SUCCESS"] {
        c.has(part);
    }
    c.write("fake/no-checks", "");
    checks();
    let pushed = ["Why it is so", "gh run list --commit", "=== The pull request", "which isn't what was pushed"];
    for part in pushed.iter().chain(&["Reviewed by the lead's reviewer: nothing"]) {
        c.has(part);
    }
    c.lacks("+text");
}

#[test]
fn one_of_a_stack_is_compared_with_the_one_below() {
    let c = Check::new();
    let t = topic(&c);
    t.adds(&t.tree, "below.txt", "below");
    t.pushes();
    let above = c.t.join("worktrees/feat-y");
    c.passes("git branch feat/y feat/x");
    c.passes(["git", "worktree", "add", "-q", &above.to_string_lossy(), "feat/y"]);
    t.adds(&above, "above.txt", "above");
    c.passes("git push -q origin feat/y");
    let pull = json!({"state": "open", "branch": "feat/y", "number": 8, "headRefOid": c.commit("feat/y"), "base": "feat/x"});
    c.adds("fake/pulls", &pull.to_string());
    let reads = |has: &[&str], lacks: &[&str]| {
        t.runs(LEAD, "", &[REVIEW, "diff", "feat/y"]);
        has.iter().for_each(|part| c.has(part));
        lacks.iter().for_each(|part| c.lacks(part));
    };
    reads(&["against feat/x", "+above"], &["+below"]);
    // That one is merged, and its branch is gone.
    c.passes("git push -q origin :feat/x");
    c.passes("git update-ref -d refs/remotes/origin/feat/x");
    reads(&["against main", "+above", "+below"], &[]);
}

// --- What comes of it ---

#[test]
fn a_leads_review_shows_and_is_kept() {
    let c = Check::new();
    let t = topic(&c);
    t.is_green();
    let id = t.reads(LEAD, "a1", "diff");
    t.row("reviewing");
    let head = t.head();
    assert_eq!(t.labels()[format!("review_{id}")], format!("{} diff {}", t.lead.id(), &head[..12]));
    assert_eq!(t.ends(LEAD, "a1", "Two things.\n\n**verdict: fix**"), "");
    assert_eq!(t.marks(), [head.as_str(), "", ""]);
    t.has_labels(0);
    assert_eq!(t.open(), 0);
    t.row("to check");
}

#[test]
fn the_final_check_passes_or_sends_it_back() {
    let c = Check::new();
    let t = topic(&c);
    t.is_green();
    let head = t.head();
    let (passed, back) = (["", head.as_str(), ""], ["", "", head.as_str()]);
    t.reads(COORDINATOR, "c1", "check");
    t.row("reviewing");
    t.ends(COORDINATOR, "c1", "All fine.\nverdict: ok");
    assert_eq!(t.marks(), passed);
    t.row("your review");
    // That one is asked something, and finds a mistake.
    t.ends(COORDINATOR, "c1", "Because of that test.");
    assert_eq!(t.marks(), passed);
    t.ends(COORDINATOR, "c1", "It never runs.\nverdict: fix");
    assert_eq!(t.marks(), back);
    t.reads(COORDINATOR, "c2", "check");
    t.ends(COORDINATOR, "c2", "CI is red.\nVerdict: fix.");
    assert_eq!(t.marks(), back);
    t.row("to check");
    t.reads(COORDINATOR, "c3", "check");
    t.ends(COORDINATOR, "c3", "verdict: ok");
    assert_eq!(t.marks(), passed);
    // A new commit: that one isn't checked.
    t.commits("more");
    t.is_green();
    t.row("to check");
    // Where the coordinator merges: from one to the other and back, only by what was written down for that commit.
    c.passes("skills/heel-settings/settings.sh --project app set Merge me");
    t.row("to check");
    t.reads(COORDINATOR, "c4", "check");
    t.ends(COORDINATOR, "c4", "verdict: ok");
    t.row("to merge");
    t.commits("and more");
    t.is_green();
    t.row("to check");
}

#[test]
fn an_older_commits_review_leaves_a_newer_ones_alone() {
    let c = Check::new();
    let t = topic(&c);
    for verdict in ["fix", "ok"] {
        t.reads(COORDINATOR, &format!("old-{verdict}"), "check");
        let new = t.commits("more");
        t.reads(COORDINATOR, &format!("new-{verdict}"), "check");
        t.ends(COORDINATOR, &format!("new-{verdict}"), "verdict: ok");
        t.ends(COORDINATOR, &format!("old-{verdict}"), &format!("verdict: {verdict}"));
        assert_eq!(t.mark("coordChecked"), new, "{verdict}");
    }
    // But one that was taken back, by setting the branch back, doesn't count any more.
    t.git("reset -q --hard HEAD~1");
    let back = t.pushes();
    t.reads(COORDINATOR, "b1", "check");
    t.ends(COORDINATOR, "b1", "verdict: ok");
    assert_eq!(t.mark("coordChecked"), back);
    // Of a branch written anew, too: the old commit isn't in it any more.
    t.reads(COORDINATOR, "r1", "check");
    t.git("reset -q --hard main");
    let anew = t.commits("anew");
    t.reads(COORDINATOR, "r2", "check");
    t.ends(COORDINATOR, "r2", "verdict: ok");
    t.ends(COORDINATOR, "r1", "verdict: ok");
    assert_eq!(t.mark("coordChecked"), anew);
}

/// As when it was set back on GitHub, or by its lead, and the other side isn't there yet.
#[test]
fn a_branch_set_back_on_one_side_can_be_reviewed_there() {
    let c = Check::new();
    let t = topic(&c);
    let old = t.head();
    let new = t.commits("more");
    t.reads(COORDINATOR, "c1", "check");
    t.ends(COORDINATOR, "c1", "verdict: ok");
    t.reads(LEAD, "a1", "diff");
    t.ends(LEAD, "a1", "verdict: ok");
    assert_eq!(t.marks(), [new.as_str(), &new, ""]);
    // On GitHub: the final check is of that, and the lead's own branch still has the later commit.
    c.passes(format!("git push -qf origin {old}:refs/heads/feat/x").as_str());
    t.reads(COORDINATOR, "c2", "check");
    t.ends(COORDINATOR, "c2", "verdict: ok");
    assert_eq!(t.mark("coordChecked"), old);
    // Here: a lead's reviewer reads that, and GitHub still has the later one.
    c.passes(format!("git push -qf origin {new}:refs/heads/feat/x").as_str());
    t.git(&format!("reset -q --hard {old}"));
    t.reads(LEAD, "a2", "diff");
    t.ends(LEAD, "a2", "verdict: ok");
    assert_eq!(t.mark("coordReviewed"), old);
}

#[test]
fn a_locked_git_config_loses_no_verdict() {
    let c = Check::new();
    let t = topic(&c);
    t.is_green();
    t.reads(COORDINATOR, "c1", "check");
    let lock = c.repo.join(".git/config.lock");
    c.write(&lock, "");
    let hook = t.begins_to_end(COORDINATOR, "SubagentStop", &t.end(COORDINATOR, "c1", "verdict: ok"));
    t.waits(&hook);
    c.remove(&lock.to_string_lossy());
    assert_eq!(hook.ends(), 0, "{}", c.out());
    t.row("your review");
}

/// This process changes the file of the review, and the program waits until it's done with that.
#[test]
fn what_a_reviewer_says_next_is_seen() {
    let c = Check::new();
    let t = topic(&c);
    let (head, lock) = (t.head(), c.at("home/.config/heel/state/review-file.lock"));
    let locks = || symlink(format!("{} ", process::id()), &lock).unwrap();
    let at = |review: &Value, name: &str| review[name].as_f64().unwrap();
    // Git has the ok by now, and its file is about to go.
    let id = t.reads(COORDINATOR, "c1", "check");
    t.changes(&id, |review| {
        review["said_at"] = json!(at(review, "at") + 5000.0);
        review["said"] = json!("ok");
    });
    locks();
    let hook = t.begins_to_end(COORDINATOR, "Stop", &json!({}));
    until("git has it", || t.mark("coordChecked") == head && t.mark("coordVerdict").starts_with(&format!("{head} ok ")));
    pause(300);
    assert!(c.has_file(t.file(&id)), "the file went while it was changed");
    t.changes(&id, |review| {
        review["said_at"] = json!(at(review, "said_at") + 5000.0);
        review["said"] = json!("fix");
    });
    c.remove(&lock);
    assert_eq!(hook.ends(), 0, "{}", c.out());
    assert_eq!(t.marks(), ["", "", &head]);
    assert_eq!((&t.kept(&id)["told"], &t.kept(&id)["said"]), (&json!(true), &Value::Null));
    // A verdict comes while something else is written there.
    let id = t.reads(COORDINATOR, "c2", "check");
    locks();
    let hook = t.begins_to_end(COORDINATOR, "SubagentStop", &t.end(COORDINATOR, "c2", "verdict: fix"));
    t.waits(&hook);
    assert_eq!(t.kept(&id)["said"], Value::Null);
    t.changes(&id, |review| review["kind"] = json!("diff"));
    c.remove(&lock);
    assert_eq!(hook.ends(), 0, "{}", c.out());
    assert_eq!(t.mark("coordReviewed"), head);
    // Or just as the session ends: then it waits for the next look.
    let id = t.reads(COORDINATOR, "c3", "check");
    locks();
    let hook = t.begins_to_end(COORDINATOR, "SessionEnd", &json!({}));
    t.waits(&hook);
    t.changes(&id, |review| {
        review["said_at"] = review["at"].clone();
        review["said"] = json!("fix");
    });
    c.remove(&lock);
    assert_eq!(hook.ends(), 0, "{}", c.out());
    assert_eq!(t.kept(&id)["said"], "fix");
}

#[test]
fn killed_it_is_gone_at_the_next_look() {
    let c = Check::new();
    let mut t = topic(&c);
    t.is_green();
    t.reads(COORDINATOR, "c1", "check");
    t.row("reviewing");
    let another = c.starts("tail -f /dev/null");
    std::mem::replace(&mut t.coordinator, another).kill();
    t.has_labels(1); // it's still there
    t.row("to check");
    // The next review clears up after it.
    t.reads(LEAD, "a1", "diff");
    assert_eq!(t.open(), 1);
}

/// Without the hook, it's told how. Its process is the one below its pane's shell.
#[test]
fn another_kind_of_agent_ends_it_with_a_command() {
    let c = Check::new();
    let t = topic(&c);
    c.write("fake/panes", format!("{}\n", json!({"pane_id": "w1", "cwd": t.tree, "shell": process::id()})));
    // And that one runs it in a shell.
    let agent = c.starts(["HERDR_PANE_ID=w1", "bash", "-c", r#""$0" diff feat/x; exit $?"#, &c.at(&format!("heel/{REVIEW}"))]);
    let its = format!("{}-", agent.id());
    assert_eq!(agent.ends(), 0, "{}", c.out());
    let said = c.out();
    let id = said.lines().find_map(|line| line.strip_prefix("Review ")?.split_once(':')).unwrap().0;
    c.has(&format!("as your last command: {} done {id} ok", c.at(&format!("heel/{REVIEW}"))));
    t.has_labels(1);
    assert!(id.starts_with(&its), "{id} isn't of the agent's process, {its}");
    c.passes([REVIEW, "done", id, "ok"]);
    assert_eq!(t.mark("coordReviewed"), t.head());
    t.has_labels(0);
}

/// At most ends of a turn there is none, and they wait for it.
#[test]
fn without_a_review_the_hook_starts_no_program() {
    let c = Check::new();
    let t = topic(&c);
    t.is_green();
    let hook = c.at(&format!("heel/{HOOK}"));
    let steps = |who: &str, event: &str| t.runs(who, event, &["bash", "-x", &hook]);
    assert!(!steps(COORDINATOR, r#"{"hook_event_name": "Stop"}"#).contains("run_program"), "it starts one: {}", c.out());
    // A lead that read the change itself, without a reviewer: then it does, and ends that one.
    let read = t.runs(LEAD, "", &["heel", "review", "diff", "feat/x"]);
    c.write("lead.jsonl", read);
    t.row("reviewing");
    let steps = steps(LEAD, r#"{"hook_event_name": "Stop", "background_tasks": []}"#);
    assert!(steps.contains("run_program"), "it doesn't start: {steps}");
    assert_eq!((t.mark("coordReviewed").as_str(), t.open()), ("", 0));
    t.row("to check");
}

// --- Without the program ---

/// As after an update, before the new one is there: the hooks can't find it. Commands of the check still have one, in the same clone. Where
/// it was.
fn is_gone(c: &Check) -> String {
    let program = c.is_set("HEEL");
    fs::rename(&program, c.at("heel/program")).unwrap();
    c.set("HEEL", c.at("heel/program"));
    c.set("HEEL_PANES_URL", format!("file://{}", c.at("none")));
    c.set("HEEL_FETCH_PAUSE", "0");
    program
}

/// What such a reviewer says may be a no. Nothing but may-merge.sh lets a commit through, and that has git keep it first.
#[test]
fn without_the_program_an_earlier_ok_does_not_count_any_more() {
    let c = Check::new();
    let t = topic(&c);
    let head = t.head();
    t.is_green();
    let checks = |agent: &str, said: &str| (t.reads(COORDINATOR, agent, "check"), t.ends(COORDINATOR, agent, said)).0;
    let first = checks("c", "verdict: ok");
    assert_eq!(t.mark("coordChecked"), head);
    let of_lead = t.reads(LEAD, "a", "diff");
    let program = is_gone(&c);
    // Nothing of it is a reviewer's.
    let read = "lead/subagents/agent-a.jsonl";
    for own in [String::new(), c.text(read)] {
        c.write("lead.jsonl", own);
        assert_eq!(t.hook(LEAD, "SubagentStop", &json!({})), "");
        assert_eq!(t.hook(LEAD, "Stop", &json!({"last_assistant_message": "verdict: ok"})), "");
    }
    let counts_not = |said: &str| {
        let said: Value = serde_json::from_str(said).unwrap_or_else(|_| panic!("it says nothing: {said}"));
        let text = said["systemMessage"].as_str().unwrap();
        assert!(text.contains("does not count") && text.contains(&c.at("heel/dashboard/fetch.sh")), "{text}");
        assert_eq!(said.as_object().unwrap().len(), 1, "{said}");
        text.contains("An earlier ok still counts")
    };
    // Another subagent is no reviewer.
    c.write("lead/subagents/agent-b.jsonl", "hello");
    assert_eq!(t.ends(LEAD, "b", "verdict: ok"), "");
    assert!(!c.has_file("heel/dashboard/bin/tried"), "it waits for the program, for nothing");
    // The lead's reviewer has nothing to take back. It's as if it had said nothing yet.
    let kept = c.text(t.file(&of_lead));
    let lets_through = format!("home/.config/heel/state/may-merge/{head}");
    c.write(&lets_through, "");
    assert!(!counts_not(&t.ends(LEAD, "a", "verdict: ok")));
    assert!(c.has_file(&lets_through));
    assert_eq!((t.marks(), c.text(t.file(&of_lead))), (["", &head, ""].map(str::to_owned), kept));
    // What is looked at right before a merge.
    let is_let_through = || {
        c.exits_any("heel may-merge feat/x feat/x");
        assert!(c.out().contains("final check") != (t.mark("coordChecked") == head), "{}", c.out());
        t.mark("coordChecked") == head
    };
    assert!(is_let_through());
    // One that has passed it, and answers once more. Or another one, whatever it says.
    let second = t.reads(COORDINATOR, "d", "check");
    c.write(&lets_through, "");
    assert!(!counts_not(&t.ends(COORDINATOR, "c", "well")));
    assert!(!c.has_file(&lets_through), "the merge of a moment ago would still get through");
    assert_eq!((&t.kept(&first)["said"], &t.kept(&second)["said"]), (&json!("fix"), &Value::Null));
    assert!(!is_let_through());
    let passes = || c.passes(format!("git config branch.feat/x.coordChecked {head}").as_str());
    passes();
    // Nor does an ok that git couldn't take yet.
    let mut waits = t.kept(&second);
    waits["said"] = json!("ok");
    c.write(t.file("1-1"), waits.to_string());
    // That one was begun later, but this is from now.
    t.changes(&second, |review| review["at"] = json!(review["at"].as_f64().unwrap() - 5000.0));
    assert!(!counts_not(&t.ends(COORDINATOR, "d", "verdict: ok")));
    assert!(!is_let_through());
    assert!(!is_let_through(), "the ok that waited came after it");
    // It says so if it can't write that down.
    passes();
    fs::create_dir(t.file(&second) + ".new").unwrap();
    assert!(counts_not(&t.ends(COORDINATOR, "d", "verdict: fix")));
    fs::remove_dir(t.file(&second) + ".new").unwrap();
    fs::create_dir(c.at(&lets_through)).unwrap();
    assert!(counts_not(&t.ends(COORDINATOR, "d", "verdict: fix")), "the merge can't be taken back");
    fs::remove_dir(c.at(&lets_through)).unwrap();
    assert!(!counts_not(&t.ends(COORDINATOR, "d", "verdict: fix")));
    // It's there again: the one that reads it once more counts, and that of the lead is over.
    fs::rename(c.at("heel/program"), &program).unwrap();
    c.set("HEEL", &program);
    assert!(!is_let_through());
    pause(1100); // where a second is the same, a no counts
    checks("e", "verdict: ok");
    assert!(is_let_through());
    c.write("lead.jsonl", "");
    t.hook(LEAD, "Stop", &json!({"background_tasks": []}));
    assert_eq!(t.open(), 0);
}

/// Then that one takes the verdict, as ever.
#[test]
fn the_one_from_before_keeps_the_verdict() {
    let c = Check::new();
    let t = topic(&c);
    t.reads(COORDINATOR, "c", "check");
    is_gone(&c);
    fs::hard_link(c.at("heel/program"), c.at("heel/dashboard/bin/heel-000000000000")).unwrap();
    c.script("../heel/dashboard/fetch.sh", "#!/bin/sh\nsleep 0.1\n");
    assert!(t.ends(COORDINATOR, "c", "well").contains(r#""decision":"block""#), "{}", c.out());
    assert_eq!(t.ends(COORDINATOR, "c", "verdict: ok"), "");
    assert_eq!(t.mark("coordChecked"), t.head());
    assert_eq!(t.ends(COORDINATOR, "c", "verdict: fix"), "");
    assert_eq!(t.marks(), ["", "", &t.head()]);
}

/// Also if somebody tried in vain just now. The older one of the same reviewer is over, and its answer isn't for that.
#[test]
fn the_program_can_come_while_the_hook_waits() {
    let c = Check::new();
    let t = topic(&c);
    t.reads(COORDINATOR, "c", "check");
    t.reads(COORDINATOR, "c", "diff");
    is_gone(&c);
    let comes = "#!/usr/bin/env bash\nsource \"${0%/*}/binary.sh\"; sleep 0.5; mv \"${0%/*}/../program\" \"$program\"\n";
    c.with(comes, ["sh", "-c", r#"cat >"$0""#, &c.at("heel/dashboard/fetch.sh")]);
    c.passes([
        "bash",
        "-c",
        r#"source "$0/binary.sh"; cd "$program_dir/bin"; echo "$program_key" | tee tried >failed; fetch_failed"#,
        &c.at("heel/dashboard"),
    ]);
    assert!(t.ends(COORDINATOR, "c", "well").contains(r#""decision":"block""#), "{}", c.out());
    let mut again = t.end(COORDINATOR, "c", "verdict: ok");
    again["stop_hook_active"] = json!(true); // after it was asked for a verdict
    assert_eq!(t.hook(COORDINATOR, "SubagentStop", &again), "");
    assert_eq!(t.marks(), [t.head().as_str(), "", ""]);
}

/// What sessions of before review.sh run around a review.
#[test]
fn one_that_ran_before_this_is_told() {
    let c = Check::new();
    c.passes("skills/heel-review/reviewing.sh start feat-x");
    c.has("review.sh check <branch>");
    c.passes("skills/heel-review/reviewing.sh end");
    c.not_called("herdr");
}
