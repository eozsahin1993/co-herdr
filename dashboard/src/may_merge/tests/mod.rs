//! What may-merge.sh goes by, and how it says it. What it finds in a repository, with the reviews and the CI runs, is in
//! found.rs, and with the real git in dashboard/tests/real/may_merge.rs.

mod found;

use super::logic::{
    by_answers, by_talks, by_their_word, by_unread, earlier_names, maybe_leads, not_green, told, works_at_push, If, No,
};
use super::view;
use crate::shared::agent::Agent;
use crate::shared::ci::{Check, Last, LastEnd, Run};
use crate::shared::topic::{Branch, Space};
use crate::shared::turn::Talk;

fn topic() -> Branch {
    Branch { name: "feat/x".into(), ..Branch::default() }
}

#[test]
fn what_the_user_said_decides_before_the_setting() {
    let one = topic();
    assert_eq!((by_their_word(&one, true), by_their_word(&one, false)), (vec![], vec![No::NotTold]));
    let said = Branch { merge_words: "yes, in".into(), ..topic() };
    assert_eq!(by_their_word(&said, false), []);
    let mut asked = Branch { reviewer: "you".into(), ..topic() };
    assert_eq!((by_their_word(&asked, true), by_their_word(&asked, false)), (vec![No::Marked], vec![No::Reviewed]));
    asked.review_words = "I want to see it".into();
    (asked.hold, asked.hold_why) = ("true".into(), "they try it out".into());
    for coordinator_merges in [true, false] {
        let all = [No::Asked("I want to see it".into()), No::Hold("they try it out".into())];
        assert_eq!(by_their_word(&asked, coordinator_merges), all);
    }
}

fn talk(lead: &str, branches: &[&str], when: f64) -> Talk {
    let branches = branches.iter().map(|&branch| branch.to_owned()).collect();
    Talk { agent: lead.into(), lead: lead.into(), branches, when, line: format!("the user wrote to {lead}") }
}

#[test]
fn a_word_to_a_lead_is_about_all_that_its_worktree_has_had() {
    let all = || {
        vec![talk("feat-x", &["feat/z"], 100.0), talk("feat-y", &["feat/y", "feat/x"], 100.0), talk("feat-z", &["feat/z"], 100.0)]
    };
    let no = |lead: &str| Err(No::Talk(format!("the user wrote to {lead}")));
    let other = || Ok(If::Other(talk("feat-z", &["feat/z"], 100.0)));
    assert_eq!(by_talks(all(), &topic()), [no("feat-x"), no("feat-y"), other()]);
    // What they answered is no more than an if, and only about this one.
    let answered = |lead: &str| If::Answered(format!("the user wrote to {lead}"));
    assert_eq!(by_answers(all(), &topic()), [answered("feat-x"), answered("feat-y")]);
    // Nor is what the lead hasn't read, also if the user said since then that this can be merged.
    let unread = |lead: &str| If::Unread(lead.into(), format!("the user wrote to {lead}"));
    let merge = Branch { merge_when: "200".into(), ..topic() };
    assert_eq!(by_unread(all(), &merge), [unread("feat-x"), unread("feat-y")]);
}

#[test]
fn their_word_to_merge_ends_what_they_wrote_before_it() {
    let at = |when: &str| Branch { merge_when: when.into(), ..topic() };
    for (when, is_open) in [("99", true), ("100", false), ("101", false), ("", true), ("soon", true)] {
        let all = || vec![talk("feat-x", &[], 100.0)];
        assert_eq!(!by_talks(all(), &at(when)).is_empty(), is_open, "{when}");
        assert_eq!(!by_answers(all(), &at(when)).is_empty(), is_open, "{when}");
    }
}

#[test]
fn their_word_covers_the_commit_that_it_was_about() {
    assert_eq!(told(&topic(), "c1"), None);
    let said = Branch { merge_words: "yes".into(), merge_at: "c1".into(), ..topic() };
    assert_eq!(told(&said, "c1"), Some(If::Told { words: "yes".into(), since: None }));
    let later = If::Told { words: "yes".into(), since: Some(("c1".into(), "c2".into())) };
    assert_eq!(told(&said, "c2"), Some(later));
}

#[test]
fn any_agent_of_the_repository_but_a_coordinator_can_be_a_lead() {
    let agent = |name: &str, space: &str| Agent {
        name: Some(name.to_owned()).filter(|name| !name.is_empty()),
        space: Some(space.into()),
        cwd: "/shell".into(),
        ..Agent::default()
    };
    let space = |id: &str, repo: Option<&str>, path: Option<&str>| Space {
        id: Some(id.into()),
        repo: repo.map(str::to_owned),
        path: path.map(str::to_owned),
        ..Space::default()
    };
    let spaces = [
        space("w1", Some("/app/.git"), Some("/trees/feat-x")),
        space("w2", Some("/b/.git"), Some("/b")),
        space("w3", None, None),
    ];
    let agents = [
        agent("feat-x", "w1"),
        agent("", "w1"),
        agent("app-coord", "w1"),
        agent("app-general", "w1"),
        agent("else", "w2"),
        agent("odd", "w3"),
        agent("lost", "w9"),
    ];
    let leads = |lead: &str| {
        let all = maybe_leads(&agents, &spaces, "/app/.git", lead);
        all.iter().map(|one| format!("{} {}", one.agent.name.as_deref().unwrap_or("-"), one.tree)).collect::<Vec<_>>()
    };
    let all = ["feat-x /trees/feat-x", "- /trees/feat-x", "odd /shell", "lost /shell"];
    assert_eq!(leads("feat-x"), all);
    // A topic can be called so too.
    assert_eq!(leads("app-general")[2], "app-general /trees/feat-x");
}

fn last(branch: &str, end: LastEnd) -> Last {
    Last { end, workflow: "checks".into(), of: "5".into(), branch: branch.into() }
}

#[test]
fn runs_can_be_under_an_earlier_name() {
    let on = |all: &[&str]| earlier_names(&all.iter().map(|on| last(on, LastEnd::Passed)).collect::<Vec<_>>(), "feat/x");
    assert_eq!((on(&[]), on(&["feat/x", "feat/x"]), on(&["", "feat/x"])), (None, None, None));
    assert_eq!(on(&["feat/old", "", "feat/a", "feat/old"]).unwrap(), ["feat/a", "feat/old"]);
    for (end, how) in [(LastEnd::Runs("queued".into()), "queued"), (LastEnd::Wrong("failure".into()), "failure")] {
        let no = |on: Option<&str>| Some(No::NotGreen { workflow: "checks".into(), how: how.into(), on: on.map(str::to_owned) });
        assert_eq!(not_green(&last("feat/x", end.clone()), false), no(None));
        assert_eq!(not_green(&last("feat/old", end.clone()), true), no(Some("feat/old")));
        assert_eq!(not_green(&last("", end), true), no(None));
    }
    for fine in [LastEnd::Passed, LastEnd::Nothing, LastEnd::Unchecked] {
        assert_eq!(not_green(&last("feat/x", fine), false), None);
    }
}

#[test]
fn a_workflow_works_at_the_push_if_one_lately_did() {
    let run = |&(branch, commit, event): &(&str, &str, &str)| Run {
        check: Check::default(),
        of: "5".into(),
        status: "completed".into(),
        event: event.into(),
        branch: Some(branch.to_owned()).filter(|branch| !branch.is_empty()),
        commit: commit.into(),
        made: None,
    };
    let works = |all: &[(&str, &str, &str)]| works_at_push(&all.iter().map(run).collect::<Vec<_>>(), "main");
    assert!(works(&[("feat/y", "c1", "push"), ("feat/y", "c1", "pull_request")]));
    assert!(works(&[("feat/y", "c1", "pull_request_target"), ("feat/y", "c2", "push"), ("feat/y", "c1", "push")]));
    assert!(works(&[("", "c1", "push"), ("", "c1", "pull_request")]));
    assert!(!works(&[("feat/y", "c1", "push"), ("feat/y", "c2", "pull_request")]));
    assert!(!works(&[("feat/y", "c1", "push"), ("feat/z", "c1", "pull_request")]));
    // One into the default branch is no topic's.
    assert!(!works(&[("main", "c1", "push"), ("main", "c1", "pull_request")]));
    assert!(!works(&[("v1", "c1", "push")]) && !works(&[]));
}

/// The rest of what it says is in found.rs.
#[test]
fn it_says_what_to_do() {
    let head = "0123456789abcdef";
    assert_eq!(
        view::no(&No::Unkept, "feat/x"),
        "no   a review of feat/x has ended, and git can't write its verdict down, as something else has its settings locked. Try again in a \
         moment"
    );
    let tried = view::no(&No::OnlyTried(head.into()), "feat/x");
    assert!(tried.starts_with("no   CI hasn't run on feat/x at 0123456, only on a try of it, "), "{tried}");
    assert!(tried.ends_with("Wait for its own with watch-ci.sh feat/x in the background. If none comes, its lead adds a commit, without [skip ci], and pushes that"), "{tried}");
    let is_one = view::no(&No::OnlyTried(head.into()), "try/x");
    assert!(
        is_one.starts_with("no   CI says nothing on a branch called try/...") && is_one.ends_with("and push that"),
        "{is_one}"
    );
    let same = |all: &[&str]| view::only_if(&If::NotHere(all.iter().map(|&one| one.to_owned()).collect()), "feat/x");
    assert!(same(&[]).ends_with("goes along with a new name"));
    assert!(same(&["feat/new", "feat/y"]).ends_with("goes along with a new name. With that commit: feat/new,feat/y"));
    assert_eq!(view::yes(7, head), format!("yes  pull request #7, with --match-head-commit {head}"));
}
