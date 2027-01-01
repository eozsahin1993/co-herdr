//! Topics that wait until another one is merged, `topic.sh feat/b waits feat/a` and waiting.sh, by what the real git says of the
//! branches. How its pull requests are read, and each line that is said, is in dashboard/src/waiting/tests/.

use crate::check::Check;
use serde_json::{json, Value};
use std::ops::Deref;
use std::path::{Path, PathBuf};

const NOWHERE: &str = "1111111111111111111111111111111111111111";

/// feat/a and feat/b, ten minutes old, each with a worktree, a commit and an idle lead.
struct Two {
    c: Check,
    a: PathBuf,
    b: PathBuf,
}

impl Deref for Two {
    type Target = Check;

    fn deref(&self) -> &Check {
        &self.c
    }
}

impl Two {
    fn new() -> Self {
        let c = Check::new();
        c.set("WAIT_DEAD", "0"); // the made-up herdr knows at once who is gone
        let then = c.asks(["jq", "-rn", "now - 600 | floor | \"@\\(.) +0000\""]);
        c.set("GIT_COMMITTER_DATE", then);
        let [a, b] = ["a", "b"].map(|name| {
            let tree = c.worktree(&format!("feat/{name}"));
            commit(&c, &tree, name);
            c.passes(["git", "push", "-q", "origin", &format!("feat/{name}")]);
            c.workspace(&format!("w{name}"), &tree, &format!("feat-{name}"));
            tree
        });
        c.unset("GIT_COMMITTER_DATE");
        let two = Two { c, a, b };
        two.leads_are_in(&two.repo);
        two
    }

    /// And feat/b waits for feat/a.
    fn waits() -> Self {
        let two = Self::new();
        two.passes("heel topic feat/b waits feat/a");
        two.has("feat/b waits until feat/a is merged");
        two
    }

    fn leads_are_in(&self, folder: &Path) {
        let one = |name| json!({"workspace_id": format!("w{name}"), "pane_id": format!("w{name}"), "name": format!("feat-{name}"), "agent_status": "idle", "cwd": folder});
        self.write("fake/agents", format!("{}\n{}\n", one("a"), one("b")));
    }

    /// A pull request from that branch as it is here, into main. If it has ended, then after the wait began.
    fn pull(&self, branch: &str, number: u32, state: &str) -> Value {
        self.exits_any(["git", "rev-parse", "--verify", "--quiet", branch]);
        let end = (state != "open").then_some("2099-01-01T00:00:00Z");
        json!({"branch": branch, "number": number, "state": state, "base": "main", "headRefOid": self.out(), "isCrossRepository": false,
            "mergedAt": end.filter(|_| state == "merged"), "closedAt": end, "mergeCommit": null})
    }

    /// One of feat/a that ended so many seconds ago, at that commit.
    fn ended(&self, state: &str, commit: &str, ago: u32) -> Value {
        let at = self.asks(["jq", "-rn", &format!("now - {ago} | todate")]);
        let mut pull = self.pull("feat/a", 1, state);
        pull["headRefOid"] = json!(commit);
        pull["closedAt"] = json!(at);
        if state == "merged" {
            pull["mergedAt"] = json!(at);
            pull["mergeCommit"] = json!({"oid": self.commit("main")});
        }
        pull
    }

    /// All that GitHub has.
    fn pulls(&self, all: &[Value]) {
        self.write("fake/pulls", all.iter().map(|one| format!("{one}\n")).collect::<String>());
    }

    /// The commit that feat/a's pull request has on GitHub: one more than that branch has here, as after "Update branch".
    fn updated(&self, from: &str) -> String {
        let (origin, there) = (self.at("origin.git"), self.t.join("github"));
        self.passes(["git", "clone", "-q", &origin, &there.to_string_lossy()]);
        self.within(&there, || {
            self.passes(["git", "checkout", "-q", from]);
            self.passes("git commit -q --allow-empty -m 'Merge branch main'");
            self.passes("git push -q origin HEAD:refs/pull/1/head");
            self.commit("HEAD")
        })
    }

    /// feat/a is merged as GitHub does it with a squash: main has another commit.
    fn squashed(&self) {
        commit(self, &self.repo, "feat: a (#1)");
        self.passes("git push -q origin main");
        self.pulls(&[merged_as(self.pull("feat/a", 1, "merged"), &self.commit("main"))]);
    }

    /// What the report gets to know of feat/b's wait.
    #[track_caller]
    fn stands(&self, state: &str) {
        let facts = self.asks("heel waiting --facts");
        let fields: Vec<&str> = facts.split('\t').collect();
        assert_eq!((fields.len(), fields[0], fields.last().copied()), (3, "feat/b", Some(state)), "{facts}");
    }

    /// What the coordinator is told to do with it: that word, or "" for nothing.
    #[track_caller]
    fn says(&self, word: &str) {
        let said = self.asks("heel waiting");
        assert_eq!(said.lines().filter_map(|line| line.split(' ').next()).collect::<Vec<_>>().join(" "), word, "{said}");
    }

    /// What git keeps of who waits for whom.
    fn marks(&self) -> String {
        self.exits_any(["git", "config", "--get-regexp", r"\.coord(waits|name)"]);
        self.out()
    }

    /// It has gone on with what it waited for, and nothing of that is left.
    #[track_caller]
    fn is_over(&self) {
        self.passes(["git", "-C", &self.b.to_string_lossy(), "merge", "-q", "--no-edit", "main"]);
        self.stands("over");
        self.says("");
        assert_eq!(self.marks(), "");
    }

    #[track_caller]
    fn refuses(&self, call: &str, why: &str) {
        self.exits(1, format!("heel topic {call}").as_str());
        self.has(why);
    }
}

fn commit(c: &Check, folder: &Path, name: &str) {
    c.passes(["git", "-C", &folder.to_string_lossy(), "commit", "-q", "--allow-empty", "-m", name]);
}

fn merged_as(mut pull: Value, commit: &str) -> Value {
    pull["mergeCommit"] = json!({"oid": commit});
    pull
}

/// It ended long before the wait began, when the branch was at another commit.
fn long_ago(mut pull: Value) -> Value {
    for end in ["mergedAt", "closedAt"] {
        if !pull[end].is_null() {
            pull[end] = json!("2001-01-01T00:00:00Z");
        }
    }
    pull["headRefOid"] = json!("older");
    pull
}

fn into(mut pull: Value, base: &str) -> Value {
    pull["base"] = json!(base);
    pull
}

#[test]
fn it_waits_as_long_as_the_other_is_open() {
    let c = Two::waits();
    c.stands("open");
    c.says("");
    c.pulls(&[c.pull("feat/a", 1, "open")]);
    c.stands("open");
    c.says("");
    let all = c.asks("heel waiting --all");
    assert_eq!(all.split_whitespace().collect::<Vec<_>>().join(" "), "still feat/b it waits until feat/a is merged");
    assert_eq!(c.asks("heel topic feat/b"), "it waits until feat/a is merged");
}

#[test]
fn it_ends_by_the_merge_and_the_coordinator_is_told_until_it_goes_on() {
    let c = Two::waits();
    c.squashed();
    c.stands("merged");
    c.says("go");
    c.has("it waited for feat/a, which is merged now");
    // Told once and forgotten, or with a new session: it's said again, also where the coordinator looks after a restart.
    c.says("go");
    c.passes("heel quiet");
    c.has("waits for feat/a: see below");
    c.has("go    feat/b");
    // Its lead takes in main: it has gone on, whoever told it.
    c.is_over();
}

/// But not to a lead that waits for a worker of its own, in the same worktree.
#[test]
fn the_wait_for_an_agent_tells_the_coordinator() {
    let c = Two::waits();
    c.squashed();
    c.passes("heel wait-agent feat-a");
    c.has("feat-a settled");
    c.lacks("go    feat/b");
    c.cd(c.worktree("web-coord"));
    c.leads_are_in(&c.a);
    c.passes("heel wait-agent feat-a");
    c.has("feat-a settled");
    c.has("go    feat/b");
}

#[test]
fn the_sweep_after_a_merge_tells_the_coordinator() {
    let sweep = "skills/heel-cleanup/sweep.sh";
    let c = Two::waits();
    c.squashed();
    c.passes(sweep);
    c.has("done  wa");
    c.has("go    feat/b");
    c.passes([sweep, "--remove", "feat-a"]);
    c.has("removed, local branch deleted");
    c.has("go    feat/b");
    // Its branch is gone by now, and with it its marks.
    c.exits(1, "git show-ref --verify --quiet refs/heads/feat/a");
    c.says("go");
    // The hourly one has no reader, but keeps what it knows.
    c.passes([sweep, "--remove-done"]);
    c.lacks("feat/b");
}

#[test]
fn one_closed_without_a_merge_is_for_the_user_to_decide() {
    let c = Two::waits();
    let closed = c.pull("feat/a", 1, "closed");
    c.pulls(std::slice::from_ref(&closed));
    c.stands("closed");
    c.says("ask");
    c.has("feat/a, whose pull request was closed without a merge");
    c.has("topic.sh feat/b go");
    // Opened again, or with another pull request, it's as before.
    c.pulls(&[closed, c.pull("feat/a", 2, "open")]);
    c.stands("open");
    c.says("");
}

#[test]
fn one_that_is_dropped_is_for_the_user_to_decide() {
    let c = Two::waits();
    c.passes(["git", "worktree", "remove", "--force", &c.a.to_string_lossy()]);
    c.passes("git branch -qD feat/a");
    c.stands("open"); // it's still on GitHub
    c.passes("git push -q origin :feat/a");
    c.stands("gone");
    c.says("ask");
    c.has("feat/a, whose branch is gone without a merge");
}

#[test]
fn one_that_is_renamed_is_still_the_same() {
    let c = Two::waits();
    c.passes("git branch -m feat/a feat/better");
    c.passes("git push -q origin :feat/a feat/better");
    assert_eq!(c.asks("heel waiting --facts"), "feat/b\tfeat/better\topen");
    // Another one gets the old name: that isn't the one.
    c.passes("git branch feat/a main");
    assert_eq!(c.asks("heel waiting --facts"), "feat/b\tfeat/better\topen");
    c.pulls(&[merged_as(c.pull("feat/better", 1, "merged"), &c.commit("feat/better"))]);
    c.stands("merged");
    // And if its branch goes before anybody looked at that.
    c.passes("skills/heel-cleanup/sweep.sh --remove feat-a");
    c.pulls(&[]);
    c.says("go");
    c.has("it waited for feat/better");
}

#[test]
fn the_one_that_waits_can_be_renamed_too() {
    let c = Two::waits();
    c.passes("git branch -m feat/b feat/c");
    c.squashed();
    c.says("go");
    c.has("feat/c");
}

#[test]
fn an_older_pull_request_from_that_branch_does_not_count() {
    let c = Two::waits();
    let old = [long_ago(c.pull("feat/a", 1, "merged")), long_ago(c.pull("feat/a", 2, "closed")), c.pull("feat/a", 3, "open")];
    for so_far in 1..=old.len() {
        c.pulls(&old[..so_far]);
        c.stands("open");
    }
    let mut fork = c.pull("feat/a", 1, "merged");
    fork["isCrossRepository"] = json!(true);
    c.pulls(&[fork]);
    c.stands("open");
}

#[test]
fn nothing_waits_for_one_that_ended_before() {
    let c = Two::new();
    // The same commit is about it, also if the branch was made again since.
    for ago in [300, 900] {
        c.pulls(&[c.ended("closed", &c.commit("feat/a"), ago)]);
        c.refuses("feat/b waits feat/a", "closed without a merge");
        assert_eq!(c.marks(), "");
    }
    let more = c.updated("feat/a");
    c.pulls(&[c.ended("closed", &more, 300)]);
    c.refuses("feat/b waits feat/a", "closed without a merge");
    c.pulls(&[c.ended("merged", &more, 300)]);
    c.refuses("feat/b waits feat/a", "feat/a is merged already");
    assert_eq!(c.marks(), "");
    // Where that commit can't be fetched, the times tell.
    c.pulls(&[c.ended("merged", NOWHERE, 300)]);
    c.refuses("feat/b waits feat/a", "feat/a is merged already");
    // Open again, or with more in the works, it isn't at its end.
    c.pulls(&[c.ended("closed", &more, 300), c.pull("feat/a", 2, "open")]);
    c.passes("heel topic feat/b waits feat/a");
    c.stands("open");
    c.passes("heel topic feat/b go");
    c.pulls(&[c.ended("closed", &more, 300)]);
    commit(&c, &c.a, "work");
    c.passes("heel topic feat/b waits feat/a");
    c.stands("open");
}

/// What is here isn't in it, although that is older: so it can't have been about this one.
#[test]
fn one_that_never_had_what_is_here_does_not_count() {
    let c = Two::new();
    let other = c.updated("main");
    c.pulls(&[c.ended("closed", &other, 300), c.ended("merged", &other, 300)]);
    c.passes("heel topic feat/b waits feat/a");
    c.stands("open");
}

/// The branch was made again from the same place, after an earlier one of that name had its pull request closed.
#[test]
fn one_that_ended_before_the_branch_was_made_does_not_count() {
    let c = Two::new();
    let more = c.updated("feat/a");
    c.pulls(&[c.ended("closed", &more, 900), c.ended("merged", &more, 900)]);
    c.passes("heel topic feat/b waits feat/a");
    c.stands("open");
    c.says("");
}

#[test]
fn what_ended_while_github_could_not_be_read_is_found_later() {
    let c = Two::new();
    let more = c.updated("feat/a");
    commit(&c, &c.repo, "work");
    c.pulls(&[c.ended("merged", &more, 300)]);
    c.write("fake/gh-down", "");
    let origin = c.asks("git remote get-url origin");
    c.passes("git remote set-url origin https://127.0.0.1:1/x/y.git");
    c.passes("heel topic feat/b waits feat/a");
    c.stands("unknown");
    c.says("");
    c.passes("heel waiting --all");
    c.has("still feat/b");
    c.passes(["git", "remote", "set-url", "origin", &origin]);
    c.remove("fake/gh-down");
    c.stands("merged");
    c.says("go");
}

#[test]
fn nothing_waits_for_the_default_branch() {
    let c = Two::new();
    c.refuses("feat/b waits main", "main is the default branch");
    assert_eq!(c.marks(), "");
}

/// git has no note of the default branch, as after a `git remote add`. Another topic is checked out, and has feat/a in it.
#[test]
fn what_is_checked_out_is_not_taken_for_the_default_branch() {
    let c = Two::waits();
    c.write("fake/not-github", "");
    c.passes("git checkout -q -b feat/z");
    c.passes("git merge -q --no-edit feat/a");
    c.passes("git remote set-head origin --delete");
    c.stands("open");
    c.says("");
    assert_eq!(c.asks("heel waiting --of main"), "default");
    assert_eq!(c.asks("heel waiting --of feat/z"), "open");
    c.passes("git update-ref -d refs/remotes/origin/main");
    c.stands("open");
    c.says("");
    // GitHub knows what it's called.
    c.remove("fake/not-github");
    c.write("fake/default-branch", "trunk\n");
    assert_eq!(c.asks("heel waiting --of trunk"), "default");
    // If that says nothing either, one merged into another topic isn't taken for merged, and nothing of it is written down.
    let merged = merged_as(into(c.pull("feat/a", 1, "merged"), "feat/z"), &c.commit("feat/a"));
    c.pulls(&[merged, c.pull("feat/z", 2, "open")]);
    c.stands("open");
    c.write("fake/default-branch", "");
    c.stands("unknown");
    c.says("");
    assert!(!c.marks().contains("coordwaitsdone"), "{}", c.out());
    c.write("fake/default-branch", "trunk\n");
    c.stands("open");
    c.says("");
}

#[test]
fn two_at_once_do_not_wait_for_each_other() {
    let c = Two::new();
    for _ in 0..3 {
        let both = [c.starts("heel topic feat/b waits feat/a"), c.starts("heel topic feat/a waits feat/b")];
        let mut ends = both.map(|one| (one.ends(), c.out()));
        ends.sort();
        assert!(ends[0].0 == 0 && ends[1].0 == 1 && ends[1].1.contains("only one can wait for another"), "{ends:?}");
        assert_eq!(c.asks(["git", "config", "--get-regexp", r"\.coordwaits$"]).lines().count(), 1);
        c.passes("heel topic feat/a go");
        c.passes("heel topic feat/b go");
    }
}

/// In a stack: its pull request is merged into the topic below it, so main doesn't have it yet.
#[test]
fn one_merged_into_another_topic_is_not_merged_yet() {
    let c = Two::waits();
    let a = merged_as(into(c.pull("feat/a", 1, "merged"), "feat/below"), &c.commit("feat/a"));
    let with = |below: &str| c.pulls(&[a.clone(), c.pull("feat/below", 2, below)]);
    c.pulls(std::slice::from_ref(&a));
    c.stands("open");
    c.says("");
    with("open");
    c.stands("open");
    c.exits(1, ["heel", "may-merge", "feat/b", &c.commit("feat/b")]);
    c.has("it waits until feat/a is merged");
    with("closed");
    c.stands("closed");
    // Without git's own note of which is the default branch, GitHub is asked.
    c.pulls(std::slice::from_ref(&a));
    c.passes("git remote set-head origin --delete");
    c.stands("open");
    commit(&c, &c.repo, "feat: both (#2)");
    c.passes("git push -q origin main");
    c.pulls(&[a.clone(), merged_as(c.pull("feat/below", 2, "merged"), &c.commit("main"))]);
    c.stands("merged");
    c.says("go");
    c.is_over();
}

/// Each way to merge without a pull request.
#[test]
fn without_github_git_tells_of_the_merge() {
    let c = Two::waits();
    c.write("fake/not-github", "");
    c.stands("open");
    c.passes("git merge -q --no-edit feat/a");
    c.stands("merged");
    // As soon as anybody but the report has looked, the branch isn't needed for it any more.
    c.says("go");
    c.passes(["git", "worktree", "remove", "--force", &c.a.to_string_lossy()]);
    c.passes("git branch -qD feat/a");
    c.passes("git push -q origin :feat/a");
    c.says("go");
    c.is_over();
}

#[test]
fn a_new_branch_is_not_taken_for_a_merged_one() {
    let c = Two::new();
    let new = c.worktree("feat/new");
    c.passes("heel topic feat/b waits feat/new");
    c.stands("open");
    // Nor one that only has what is new in main.
    commit(&c, &c.repo, "work");
    c.passes("git push -q origin main");
    c.passes(["git", "-C", &new.to_string_lossy(), "merge", "-q", "main"]);
    assert_eq!(c.commit("feat/new"), c.commit("main"));
    c.stands("open");
}

#[test]
fn its_lead_can_die_and_herdr_restart() {
    let c = Two::waits();
    c.write("fake/agents", "");
    c.write("fake/workspaces", "");
    c.stands("open");
    c.passes("heel quiet");
    c.has("still feat/b");
    c.squashed();
    c.passes("heel quiet");
    c.has("go    feat/b");
}

/// The other one's name is what finds it after it was renamed, for each that waits for it.
#[test]
fn one_that_goes_on_leaves_the_others_waiting() {
    let c = Two::waits();
    let third = c.worktree("feat/c");
    commit(&c, &third, "c");
    c.passes("heel topic feat/c waits feat/a");
    c.squashed();
    c.passes(["git", "-C", &c.b.to_string_lossy(), "merge", "-q", "--no-edit", "main"]);
    c.says("go");
    c.has("feat/c");
    assert_eq!(c.asks(["git", "config", "--get-regexp", r"\.coordwaits$"]), "branch.feat/c.coordwaits feat/a");
    assert_eq!(c.asks("git config branch.feat/a.coordName"), "feat/a");
}

/// GitHub takes a moment, and in that the coordinator can have changed it.
#[test]
fn what_was_changed_while_it_looks_stays() {
    let c = Two::waits();
    let third = c.worktree("feat/c");
    commit(&c, &third, "c");
    c.squashed();
    let (changed, gh) = (c.at("changed"), c.made_up("gh"));
    c.script(
        "gh",
        &format!(
            "#!/bin/sh\n[ -e '{changed}' ] || {{ : >'{changed}'; \"$HEEL\" topic feat/b go; \"$HEEL\" topic feat/b waits feat/c; }} \
             >/dev/null\nexec '{gh}' \"$@\"\n"
        ),
    );
    c.passes("heel waiting");
    assert!(c.has_file("changed"), "GitHub wasn't asked");
    assert_eq!(c.asks("git config branch.feat/b.coordWaits"), "feat/c");
    assert!(!c.marks().contains("coordwaitsdone"), "{}", c.out());
    c.stands("open");
}

#[test]
fn it_can_be_ended_or_changed_by_hand() {
    let c = Two::waits();
    let third = c.worktree("feat/c");
    commit(&c, &third, "c");
    c.passes("heel topic feat/b waits feat/c");
    c.passes("heel waiting --all");
    c.has("until feat/c is merged");
    c.lacks("feat/a");
    c.passes("heel topic feat/b go");
    c.has("It was: feat/c");
    assert_eq!(c.asks("heel waiting --all"), "");
    c.passes("heel topic feat/b go");
}

#[test]
fn only_one_waits_for_another() {
    let c = Two::waits();
    c.passes("git branch feat/c main");
    c.refuses("feat/a waits feat/b", "feat/b itself waits for feat/a");
    c.refuses("feat/c waits feat/b", "feat/b itself waits for feat/a");
    c.refuses("feat/a waits feat/c", "feat/b waits for feat/a");
    c.passes("heel topic feat/c waits feat/a");
    // Also under another name than it had then.
    c.passes("git branch -m feat/a feat/better");
    c.passes("git branch feat/d main");
    c.refuses("feat/better waits feat/d", "waits for feat/better");
}

#[test]
fn only_for_an_open_topic_of_this_project() {
    let c = Two::waits();
    c.refuses("feat/b waits feat/none", "there is no branch feat/none");
    c.refuses("feat/none waits feat/a", "there is no branch feat/none");
    c.squashed();
    c.passes("git branch feat/c main");
    c.refuses("feat/c waits feat/a", "feat/a is merged already");
    c.exits(1, "git config --get branch.feat/c.coordWaits");
}

#[test]
fn nothing_is_merged_before_what_it_waits_for() {
    let c = Two::waits();
    let (its, asks) = (c.pull("feat/b", 2, "open"), ["heel", "may-merge", "feat/b", &c.commit("feat/b")]);
    c.pulls(std::slice::from_ref(&its));
    c.exits(1, asks);
    c.has("no   it waits until feat/a is merged");
    c.squashed();
    c.adds("fake/pulls", &its.to_string());
    c.exits(1, asks);
    c.has("no   "); // for other reasons
    c.lacks("it waits until");
}

#[test]
fn without_any_wait_nothing_is_asked() {
    let c = Two::new();
    for how in ["--all", "--facts"] {
        assert_eq!(c.asks(["heel", "waiting", how]), "");
    }
    assert_eq!(c.text("fake/calls"), "");
}
