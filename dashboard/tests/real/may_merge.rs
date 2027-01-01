//! may-merge.sh where it goes by git's own history, by the names that a branch or its lead has had, or where something happens while it
//! looks. What else it finds is in dashboard/src/may_merge/tests/.

use crate::check::Check;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

const MAY_MERGE: &str = "skills/heel-watch/may-merge.sh";
const TOPIC: &str = "skills/heel-watch/topic.sh";
const REVIEW: &str = "skills/heel-review/review.sh";

/// A topic with nothing in the way: its last commit was reviewed and passed the final check, and its pull request is green.
struct Topic<'a> {
    c: &'a Check,
    tree: PathBuf,
    /// The commit that is checked.
    head: RefCell<String>,
}

fn ready(c: &Check) -> Topic<'_> {
    c.passes("skills/heel-settings/settings.sh set Merge me");
    let topic = Topic { c, tree: c.worktree("feat/x"), head: RefCell::default() };
    topic.commits("work");
    topic.is_checked();
    topic.pulls("feat/x", 7);
    c.write("fake/runs", json!([{"workflowName": "checks", "event": "pull_request", "status": "completed", "conclusion": "success", "databaseId": 1}]).to_string());
    topic
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn short(commit: &str) -> &str {
    &commit[..7]
}

impl Topic<'_> {
    fn head(&self) -> String {
        self.head.borrow().clone()
    }

    fn git(&self, words: &str) {
        self.c.within(&self.tree, || self.c.passes(format!("git {words}").as_str()));
    }

    /// And that is the one to merge.
    fn commits(&self, message: &str) {
        self.git(&format!("commit -q --allow-empty -m '{message}'"));
        self.head.replace(self.c.commit("feat/x"));
    }

    /// As review.sh keeps both.
    fn is_checked(&self) {
        self.marks("feat/x", "coordReviewed", &self.head());
        self.marks("feat/x", "coordChecked", &self.head());
    }

    fn marks(&self, branch: &str, name: &str, value: &str) {
        self.c.passes(format!("git config branch.{branch}.{name} '{value}'").as_str());
    }

    fn unmarks(&self, name: &str) {
        self.c.exits_any(format!("git config --unset branch.feat/x.{name}").as_str());
    }

    fn mark(&self, name: &str) -> String {
        self.c.exits_any(format!("git config --get branch.feat/x.{name}").as_str());
        self.c.out()
    }

    /// The only pull request there is.
    fn pulls(&self, branch: &str, number: u32) {
        let pull = json!({"state": "open", "branch": branch, "number": number, "headRefOid": self.head(), "base": "main"});
        self.c.write("fake/pulls", format!("{pull}\n"));
    }

    #[track_caller]
    fn may(&self, branch: &str) {
        self.c.passes([MAY_MERGE, branch, &self.head()]);
        self.c.has("yes  pull request #");
    }

    #[track_caller]
    fn may_not(&self, branch: &str, why: &str) {
        self.c.exits(1, [MAY_MERGE, branch, &self.head()]);
        self.c.has(&format!("no   {why}"));
        self.c.lacks("yes ");
    }

    /// The user's words, with topic.sh.
    fn says(&self, branch: &str, word: &str, words: &str) {
        self.c.passes([TOPIC, branch, word, words]);
    }

    /// What the hook of the lead in that worktree has written down.
    fn notes(&self, lead: &str, text: &str) {
        self.c.write(self.file(lead), text);
    }

    fn file(&self, lead: &str) -> PathBuf {
        self.c.repo.join(format!(".git/worktrees/{lead}/turns/{lead}.json"))
    }

    fn lets_through(&self) -> bool {
        self.c.has_file(format!("home/.config/heel/state/may-merge/{}", self.head()))
    }

    /// The final check of its branch begins. Its id.
    fn is_read(&self) -> String {
        self.c.passes([&format!("CLAUDE_PID={}", process::id()), REVIEW, "check", "feat/x"]);
        let said = self.c.out();
        let id = said.lines().find_map(|line| line.strip_prefix("Review ")?.split_once(':'));
        id.unwrap_or_else(|| panic!("it has no id: {said}")).0.to_owned()
    }

    /// Whether git still has to take the verdict of that review. The file of a check stays after that.
    fn waits(&self, id: &str) -> bool {
        let file = self.c.text(format!("home/.config/heel/state/reviews/{id}.json"));
        serde_json::from_str::<Value>(&file).is_ok_and(|review| review["said"].is_string())
    }

    /// The topic's branch is only on GitHub, as dependabot's or a colleague's. A fetch knows it too.
    fn is_elsewhere(&self) {
        self.c.passes("git push -q origin feat/x");
        self.c.passes(["git", "worktree", "remove", &self.tree.to_string_lossy()]);
        self.c.passes("git branch -q -D feat/x");
    }
}

/// The user wrote to that one, and the coordinator hasn't since.
const WROTE: &str = r#"{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}"#;

fn agent(c: &Check, name: Option<&str>, folder: &Path) {
    let one = json!({"workspace_id": "w1", "pane_id": "w1", "name": name, "agent_status": "idle", "cwd": folder});
    c.write("fake/agents", format!("{one}\n"));
}

#[test]
fn it_is_asked_with_a_branch_and_a_commit() {
    let c = Check::new();
    let t = ready(&c);
    c.passes([MAY_MERGE, "feat/x", &t.head()[..8]]);
    let yes = format!("yes  pull request #7, with --match-head-commit {}", t.head());
    assert_eq!(c.out().lines().skip(1).collect::<Vec<_>>(), [yes]);
    let first = c.out().lines().next().unwrap().to_owned();
    assert_eq!(c.asks("skills/heel-settings/settings.sh line"), first);
    c.exits(2, [MAY_MERGE]);
    c.exits(2, [MAY_MERGE, "feat/x"]);
    c.exits(1, [MAY_MERGE, "feat/x", "1234567"]);
    c.has("is no commit here");
}

// --- The reviews ---

/// Set back on GitHub, and first not here: the review was of something else, which can have reverted this very commit.
#[test]
fn one_that_was_set_back_is_reviewed_again() {
    let c = Check::new();
    let t = ready(&c);
    let head = t.head();
    t.commits("taken back");
    let later = t.head.replace(head.clone());
    t.marks("feat/x", "coordReviewed", &later);
    let why = format!("the review of feat/x was of {}, a later commit that it was set back from: ", short(&later));
    t.may_not("feat/x", &why);
    c.has(&format!("git reset --keep {0}. Then have {0} reviewed", short(&head)));
    t.git(&format!("reset -q --keep {head}"));
    t.may_not("feat/x", &format!("{why}have {} reviewed", short(&head)));
    c.lacks("git reset");
}

/// Stacked: a review of the upper one says nothing about the lower one.
#[test]
fn a_review_of_the_one_on_top_isnt_its_own() {
    let c = Check::new();
    let t = ready(&c);
    t.unmarks("coordReviewed");
    let above = c.at("worktrees/feat-y");
    c.passes(["git", "worktree", "add", "-q", "-b", "feat/y", &above, "feat/x"]);
    c.passes(["git", "-C", &above, "commit", "-q", "--allow-empty", "-m", "on top"]);
    t.marks("feat/y", "coordReviewed", &c.commit("feat/y"));
    t.may_not("feat/x", "no review of feat/x is known: ");
    // Nor if the lower one isn't here under its name, so that the upper one is asked.
    t.git("checkout -q --detach");
    c.passes("git branch -q -D feat/x");
    t.may_not("feat/x", "no review of feat/x is known, only one of");
}

/// Under the name that the branch has here now.
#[test]
fn a_verdict_that_waits_goes_along_with_a_new_name() {
    let c = Check::new();
    let t = ready(&c);
    c.passes("git branch -m feat/x feat/y");
    let review = json!({"kind": "check", "repo": c.repo.join(".git"), "branch": "feat/y", "commit": t.head(), "pane": "", "by": "", "at": 14000, "said": "fix"});
    c.write("home/.config/heel/state/reviews/1-1.json", review.to_string());
    c.write(c.repo.join(".git/config.lock"), "");
    t.may_not("feat/x", "a review of feat/x has ended, and git can't write its verdict down");
}

/// With the scripts themselves: git couldn't take the ok, and then it could take the no of the next check.
#[test]
fn an_ok_that_waited_doesnt_undo_a_later_no() {
    let c = Check::new();
    let t = ready(&c);
    c.passes("git push -q origin feat/x");
    t.unmarks("coordChecked");
    let (first, lock) = (t.is_read(), c.repo.join(".git/config.lock"));
    c.write(&lock, "");
    c.exits(1, [REVIEW, "done", &first, "ok"]);
    c.has("the verdict isn't kept yet");
    c.remove(&lock.to_string_lossy());
    assert!(t.waits(&first));
    let next = t.is_read();
    c.passes([REVIEW, "done", &next, "fix"]);
    assert!(!t.waits(&first), "the first still waits");
    t.may_not("feat/x", &format!("no final check has passed {}: ", short(&t.head())));
    assert_eq!(t.mark("coordSentBack"), t.head());
}

/// git as it is, but at that setting: `killed`, the program is, as it writes it. `unread`: it can't be read, or only not at that look.
const CUT_OFF: &str = r#"#!/usr/bin/env bash
if [[ "$*" == *" $AT" || "$*" == *" $AT "* ]]; then
  if [[ "$*" == *" --get "* ]]; then
    echo >>"$READ"
    [[ $HOW != unread && $HOW != "unread $(wc -l <"$READ" | tr -d " ")" ]] || exit 128
  elif [[ $HOW == killed ]]; then kill -9 $PPID; exit 9
  fi
fi
exec "$GIT" "$@"
"#;

/// Its process is killed, or git fails, at any of the settings that it reads or writes. The next one that looks ends it.
#[track_caller]
fn is_cut_off(said: &str) {
    let c = Check::new();
    let t = ready(&c);
    let head = t.head();
    c.passes("git push -q origin feat/x");
    c.set("GIT", c.asks(["bash", "-c", "command -v git"]));
    c.set("READ", c.at("looks"));
    let path = format!("{}:{}", c.at("cut"), c.is_set("PATH"));
    c.passes(["mkdir", &c.at("cut")]);
    c.script("../cut/git", CUT_OFF);
    let cut = |name: &str, how: &str, words: &[&str]| {
        c.write("looks", "");
        let sets = [format!("PATH={path}"), format!("AT=branch.feat/x.{name}"), format!("HOW={how}")];
        c.starts(&[&sets.each_ref().map(String::as_str), words].concat()[..]).ends()
    };
    assert_eq!(cut("coordSentBack", "unread", &[MAY_MERGE, "feat/x", &head]), 1);
    c.has(&format!("no   no final check has passed {}: ", short(&head)));
    c.lacks("yes ");
    // Git has the other one, of long ago.
    let (before, other) = if said == "fix" { ("coordChecked", "ok") } else { ("coordSentBack", "fix") };
    for how in ["killed", "unread", "unread 2"] {
        for name in ["coordChecked", "coordSentBack", "coordVerdict"] {
            t.unmarks("coordChecked");
            t.unmarks("coordSentBack");
            t.marks("feat/x", before, &head);
            t.marks("feat/x", "coordVerdict", &format!("{head} {other} 5000"));
            let id = t.is_read();
            cut(name, how, &[REVIEW, "done", &id, said]);
            c.exits_any([MAY_MERGE, "feat/x", &head]);
            if said == "fix" {
                c.lacks("yes ");
                assert_eq!([t.mark("coordSentBack"), t.mark("coordChecked")], [head.as_str(), ""], "{how} at {name}");
            } else {
                assert!(c.out().contains("yes  pull"), "{how} at {name}: {}", c.out());
            }
            assert!(!t.waits(&id), "{how} at {name}: it still waits");
        }
    }
}

#[test]
fn a_no_that_was_cut_off_still_counts() {
    is_cut_off("fix");
}

#[test]
fn an_ok_that_was_cut_off_still_counts() {
    is_cut_off("ok");
}

/// While GitHub is asked, its final check ends with something else: before, between or after what this has read of it by then.
#[test]
fn no_if_a_reviewer_finds_something_while_it_looks() {
    let c = Check::new();
    let t = ready(&c);
    c.passes("git push -q origin feat/x");
    let (looks, review) = (c.at("looks"), c.at(&format!("heel/{REVIEW}")));
    let gh = c.made_up("gh");
    c.script("gh", &format!("#!/usr/bin/env bash\necho >>'{looks}'; (( $(wc -l <'{looks}') != LOOK )) || '{review}' done \"$ID\" fix >/dev/null 2>&1\nexec '{gh}' \"$@\"\n"));
    let none = format!("no   no final check has passed {}: ", short(&t.head()));
    let mut asked = 0;
    for look in 1..20 {
        t.unmarks("coordSentBack");
        t.is_checked();
        let id = t.is_read();
        c.write("looks", "");
        c.exits_any([&format!("LOOK={look}"), &format!("ID={id}"), MAY_MERGE, "feat/x", &t.head()]);
        if c.text("looks").lines().count() < look {
            break;
        }
        c.lacks("yes ");
        c.has(&none);
        assert!(!t.lets_through(), "{look}: a merge still gets through");
        asked = look;
    }
    c.has("yes ");
    assert!(t.lets_through(), "no merge gets through");
    assert!((2..19).contains(&asked), "it asked GitHub {asked} times");
}

// --- The user's words to a lead ---

#[test]
fn a_word_to_a_lead_counts_wherever_it_works() {
    let c = Check::new();
    let t = ready(&c);
    t.notes("feat-x", WROTE);
    let wrote = "the user wrote to it at ";
    t.git("checkout -q --detach"); // as in a rebase
    t.may_not("feat/x", wrote);
    // Its name is that of its branch, whatever its worktree has now, and the user's word is about the branch to merge.
    t.git("checkout -q -b feat/part-two");
    t.may_not("feat/x", wrote);
    t.says("feat/x", "merge", "merge it");
    t.may("feat/x");
    t.unmarks("coordMergeWhen");
    t.git("checkout -q feat/x");
    c.passes("git branch -m feat/x feat/new");
    t.pulls("feat/new", 7);
    t.may_not("feat/new", wrote);
    t.git("checkout -q --detach");
    t.may_not("feat/new", wrote);
    t.says("feat/new", "merge", "merge it");
    t.may("feat/new");
}

/// It's back on its first one, and pushed both.
#[test]
fn a_word_to_a_lead_is_about_all_the_branches_it_had() {
    let c = Check::new();
    let t = ready(&c);
    t.git("checkout -q -b feat/part-two");
    t.git("checkout -q feat/x");
    t.marks("feat/part-two", "coordReviewed", &t.head());
    t.marks("feat/part-two", "coordChecked", &t.head());
    t.pulls("feat/part-two", 8);
    for (notes, why) in [(WROTE, "the user wrote to "), (r#"{"version": 1, "ro"#, "nobody knows whether the user wrote to ")] {
        t.notes("feat-x", notes);
        t.may_not("feat/part-two", why);
    }
}

/// One that is only on GitHub is in the branches on top of it, whose leads have nothing to do with it.
#[test]
fn a_word_to_the_lead_on_top_is_an_if() {
    let c = Check::new();
    let t = ready(&c);
    c.passes(["git", "worktree", "add", "-q", "-b", "feat/y", &c.at("worktrees/feat-y"), "feat/x"]);
    t.git("checkout -q --detach");
    c.passes("git branch -q -D feat/x");
    t.notes("feat-y", WROTE);
    c.exits_any([MAY_MERGE, "feat/x", &t.head()]);
    c.has("if   that isn't about this topic: feat-y has feat/y, and the user wrote to it at ");
    c.lacks("no   the user wrote");
    // Its own lead still counts, though nothing here has that branch any more.
    t.notes("feat-x", "{");
    t.may_not("feat/x", "nobody knows whether the user wrote to feat-x");
}

/// git can't say which branches that worktree has had: it can be this one.
#[test]
fn no_if_nobody_knows_what_a_lead_is_about() {
    let c = Check::new();
    c.worktree("fix/y");
    let t = ready(&c);
    t.notes("fix-y", WROTE);
    t.may("feat/x");
    c.has("if   that isn't about this topic: fix-y has fix/y, and the user wrote to it at ");
    c.write(c.repo.join(".git/worktrees/fix-y/HEAD"), "odd\n");
    t.may_not("feat/x", "the user wrote to it at ");
    // Nor if this one is only on GitHub.
    t.is_elsewhere();
    t.is_checked();
    t.may_not("feat/x", "the user wrote to it at ");
    c.has("it's no topic of yours");
}

/// By hand, without git worktree remove.
#[test]
fn a_worktree_folder_that_is_gone_is_no_error() {
    let c = Check::new();
    let t = ready(&c);
    t.notes("feat-x", WROTE);
    std::fs::remove_dir_all(&t.tree).unwrap();
    t.may_not("feat/x", "the user wrote to it at ");
    c.lacks("No such file");
}

/// Its hook couldn't write something down, just as this looks: whatever it has read by then, it never says yes.
#[test]
fn no_if_that_becomes_unknown_while_it_looks() {
    let c = Check::new();
    let t = ready(&c);
    t.notes("feat-x", WROTE);
    // The mark comes with the first command of git's that it runs, or the second and so on: those are between its looks at that file.
    let mark = format!("{}.unknown.a", t.file("feat-x").display());
    let (looks, git) = (c.at("looks"), c.asks(["bash", "-c", "command -v git"]));
    c.script("git", &format!("#!/usr/bin/env bash\necho >>'{looks}'; (( $(wc -l <'{looks}') != ${{LOOK:-0}} )) || : >'{mark}'\nexec '{git}' \"$@\"\n"));
    let mut commands = 0;
    for look in 1..100 {
        c.write("looks", "");
        c.exits(1, [&format!("LOOK={look}"), MAY_MERGE, "feat/x", &t.head()]);
        c.lacks("yes ");
        // The first is run before the program is, so that one sees the mark for sure.
        let whys = ["nobody knows whether the user wrote to feat-x", "the user wrote to it at "];
        let whys = if look == 1 { &whys[..1] } else { &whys };
        assert!(whys.iter().any(|why| c.out().contains(why)), "{look}: {}", c.out());
        if !c.has_file(&mark) {
            break;
        }
        c.remove(&mark);
        commands = look;
    }
    assert!((10..99).contains(&commands), "it ran git {commands} times");
}

// --- Leads without the hook ---

#[test]
fn a_lead_without_that_hook_is_an_if() {
    let c = Check::new();
    let t = ready(&c);
    c.workspace("w1", &t.tree, "feat-x");
    agent(&c, Some("feat-x"), &t.tree);
    let has = |branch: &str, whom: &str| {
        t.may(branch);
        c.has(&format!("if   the user hasn't written to {whom} since you did"));
    };
    has("feat/x", "feat-x");
    c.has("wait-agent.sh feat-x --now");
    // Wherever its shell is, even if nothing says which worktree is its own.
    c.passes(["git", "init", "-q", &c.at("other")]);
    agent(&c, Some("feat-x"), &c.t.join("other"));
    has("feat/x", "feat-x");
    let spaces = c.text("fake/workspaces");
    c.remove("fake/workspaces");
    has("feat/x", "feat-x");
    c.write("fake/workspaces", spaces);
    // Whatever its branch is called now. Not one that has nothing to do with this.
    let another = c.worktree("feat/y");
    c.workspace("w2", &another, "feat-y");
    c.adds(
        "fake/agents",
        &json!({"workspace_id": "w2", "pane_id": "w2", "name": "feat-y", "agent_status": "idle", "cwd": another}).to_string(),
    );
    c.passes("git branch -m feat/x feat/new");
    t.pulls("feat/new", 7);
    has("feat/new", "feat-x");
    c.lacks("feat-y");
    // Nor whatever it is called itself, or if it has no name. Only its workspace says where it belongs.
    agent(&c, Some("other"), &c.repo);
    has("feat/new", "other");
    agent(&c, None, &c.repo);
    has("feat/new", "the agent in pane w1");
    // With the lead's own hook there, another agent in its worktree is none.
    let pid = process::id();
    t.notes("feat-x", &json!({"version": 1, "role": "lead", "pid": pid}).to_string());
    t.may("feat/new");
    c.lacks("if   the user hasn't written");
    // Its number is another process's after a reboot, and herdr brought it back without the hook.
    t.notes("feat-x", &json!({"version": 1, "role": "lead", "pid": pid, "pid_began": "earlier"}).to_string());
    has("feat/new", "the agent in pane w1");
    // Without an answer of herdr, nobody knows.
    c.script("herdr", "#!/bin/sh\nexit 1\n");
    has("feat/new", "the lead of this topic");
}

/// As feat/in-general: only the general session itself is never the lead of something.
#[test]
fn a_lead_with_general_in_its_name_is_one_too() {
    let c = Check::new();
    let t = ready(&c);
    c.passes("git branch -m feat/x feat/in-general");
    t.pulls("feat/in-general", 7);
    c.workspace("w1", &t.tree, "feat-in-general");
    agent(&c, Some("feat-in-general"), &t.tree);
    t.may("feat/in-general");
    c.has("if   the user hasn't written to feat-in-general since you did");
}

// --- The names of its branch ---

#[test]
fn a_branch_that_is_only_on_github_can_be_merged() {
    let c = Check::new();
    let t = ready(&c);
    t.is_elsewhere();
    c.passes("skills/heel-settings/settings.sh set Merge you");
    for is_fetched in [true, false] {
        if !is_fetched {
            c.passes("git config --remove-section branch.feat/x");
            c.passes("git update-ref -d refs/remotes/origin/feat/x");
        }
        t.is_checked();
        t.may_not("feat/x", "the project's Merge setting is you");
        t.says("feat/x", "merge", "merge it");
        t.may("feat/x");
        c.has("not only that they like it: \"merge it\"");
        c.has("if   it's no topic of yours");
    }
}

/// git moves what the user said along with the new name, and the pull request keeps the old one.
#[test]
fn a_topic_renamed_here_is_pointed_out() {
    let c = Check::new();
    let t = ready(&c);
    t.may("feat/x");
    c.lacks("another name");
    t.says("feat/x", "review", "I want to read it");
    t.may_not("feat/x", "the user reviews it, as they said: \"I want to read it\"");
    c.passes("git push -q origin feat/x");
    c.passes("git branch -m feat/x feat/y");
    t.may_not("feat/x", "no final check has passed");
    c.lacks("no review of");
    t.marks("feat/x", "coordChecked", &t.head()); // as review.sh check feat/x does, of what is on GitHub
    t.may("feat/x");
    c.has("if   it's no topic of yours that has another name here");
    c.has("feat/y");
    c.passes([TOPIC, "feat/y"]);
    c.has("I want to read it");
}

/// From one to the other, with topic.sh itself, and the real time.
#[test]
fn their_word_ends_what_they_said_before() {
    let c = Check::new();
    let t = ready(&c);
    t.says("feat/x", "review", "I want to read it first");
    t.may_not("feat/x", "the user reviews it, as they said: \"I want to read it first\"");
    t.says("feat/x", "merge", "go");
    t.may("feat/x");
    t.notes("feat-x", &json!({"version": 1, "role": "lead", "user_wrote": now() - 50, "ordered": now() - 90}).to_string());
    t.says("feat/x", "merge", "blue it is, merge it");
    t.may("feat/x");
    t.notes("feat-x", &json!({"version": 1, "role": "lead", "user_wrote": now() + 50, "ordered": now() - 90}).to_string());
    t.may_not("feat/x", "the user wrote to it at ");
    t.says("feat/x", "hold", "until Friday");
    t.may_not("feat/x", "on hold: until Friday");
}
