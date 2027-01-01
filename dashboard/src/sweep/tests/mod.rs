//! What sweep.sh goes by, and how it says it. What it finds in a repository, and what it removes, is in the files beside this one, with
//! the real git.

mod beside;
pub mod git;
mod goes;
mod temp;
mod verdicts;

use super::logic::{
    call, find, is_free, status_without, turn_of, Call, How, Judged, Lost, More, Only, Reason, There, Tree, Unknown, Use, Verdict,
};
use super::logic::{Cleared, Did, Did::Removed, Stays, Strange};
use super::view;
use crate::shared::agent::Agent;
use crate::shared::turn::since;
use crate::world::World;
use serde_json::{json, Value};

fn agents(all: &[Value]) -> Vec<Agent> {
    let w = World::new();
    w.list("agents").extend(all.iter().cloned());
    crate::ask::herdr::agents().unwrap()
}

fn agent(space: &str, pane: &str, status: &str) -> Value {
    json!({"workspace_id": space, "pane_id": pane, "agent_status": status})
}

fn tree(space: &str, label: &str) -> Tree {
    Tree { space: space.into(), label: label.into(), path: format!("/worktrees/{label}"), status: "idle".into() }
}

#[test]
fn it_does_only_what_it_was_told() {
    for (words, told) in [
        (&[] as &[&str], Some(Call::List)),
        (&["", "x"], Some(Call::List)),
        (&["--remove", "a", "b"], Some(Call::Remove(vec!["a", "b"]))),
        (&["--remove"], None),
        (&["--remove-done"], Some(Call::RemoveDone)),
        (&["--remove-done", "a"], None),
        (&["--check", "a"], Some(Call::Check("a", None))),
        (&["--check", "a", "--but", "p1"], Some(Call::Check("a", Some("p1")))),
        (&["--check", "a", "--but", ""], Some(Call::Check("a", None))),
        (&["--check", "a", "--but"], None),
        (&["--drop", "a", "123"], Some(Call::Drop("a", "123"))),
        (&["--drop", "a", ""], None),
        (&["--drop", "a"], None),
        (&["--force"], None),
    ] {
        assert_eq!(call(words), told, "{words:?}");
    }
}

/// A name that is somebody else's too is never a safe guess.
#[test]
fn a_name_finds_one_topic_or_none() {
    let trees = [tree("w1", "feat-x"), tree("w2", "feat-y"), tree("w3", "feat-y"), tree("w4", "w1")];
    let branch = |tree: &Tree| (tree.space == "w1").then(|| "fix/x".to_owned());
    let found = |name: &str| find(&trees, name, branch).map(|tree| tree.space.as_str());
    assert_eq!(found("feat-x"), Some("w1"));
    assert_eq!(found("feat/x"), Some("w1"));
    assert_eq!(found("fix/x"), Some("w1"));
    assert_eq!(found("fix-x"), Some("w1"));
    assert_eq!(found("w1"), Some("w1")); // and not the one that is called so
    assert_eq!(found("w3"), Some("w3"));
    for none in ["feat-y", "feat/y", "", "feat", "w", "/"] {
        assert_eq!(found(none), None, "{none}");
    }
}

/// Only one of all of these goes by itself.
#[test]
fn what_is_open_decides() {
    let but = |more: More| Reason::Merged(How::AllIn, vec![more]);
    assert_eq!(Reason::Merged(How::AllIn, vec![]).verdict(), Verdict::Done);
    assert_eq!(Reason::Merged(How::Pull(7), vec![]).verdict(), Verdict::Done);
    for keep in [
        Reason::InUse(Use::Working { others: false }),
        Reason::InUse(Use::Base(8)),
        Reason::Uncommitted,
        Reason::Hold,
        Reason::Open(7),
        Reason::Detached,
        Reason::NothingYet,
        but(More::Unread("/turns/feat-x-tests.json".into())),
        but(More::Pull(8, "feat/y".into())),
    ] {
        assert_eq!(keep.verdict(), Verdict::Keep, "{keep:?}");
    }
    let only = Only { repo: "/tmp/copy".into(), what: "?? new".into(), state: "1".into() };
    for ask in [
        Reason::MoreOnGitHub,
        Reason::NotMerged,
        but(More::Unknown(Unknown::Asked("no answer".into()))),
        but(More::Only(vec![only])),
    ] {
        assert_eq!(ask.verdict(), Verdict::Ask, "{ask:?}");
    }
    for read in [More::Branch("feat/y".into()), More::Linked(8, "feat/y".into()), More::Left("it was cut off".into())] {
        assert_eq!(but(read).verdict(), Verdict::Read);
    }
}

/// Whatever comes first: a pull request that was only named, or a branch, must not stand in front of what the user wrote.
#[test]
fn the_strictest_of_all_that_is_open_wins() {
    let linked = || More::Linked(8, "feat/y".into());
    let left = || More::Left("the user wrote to it".into());
    let branch = || More::Branch("feat/z".into());
    let unknown = || More::Unknown(Unknown::Asked("no answer".into()));
    for (one, other, verdict) in [
        (linked(), left(), Verdict::Keep),
        (linked(), branch(), Verdict::Read),
        (branch(), left(), Verdict::Read),
        (unknown(), linked(), Verdict::Ask),
        (unknown(), left(), Verdict::Ask),
        (More::Pull(9, "feat/z".into()), left(), Verdict::Keep),
    ] {
        let mut all = vec![one, other];
        for _ in 0..2 {
            let reason = Reason::Merged(How::AllIn, all);
            assert_eq!(reason.verdict(), verdict, "{reason:?}");
            let Reason::Merged(_, mut more) = reason else { unreachable!() };
            more.reverse();
            all = more;
        }
    }
    assert_eq!(Reason::Merged(How::AllIn, vec![linked(), branch(), left()]).verdict(), Verdict::Keep);
    assert_eq!(Reason::Merged(How::AllIn, vec![unknown(), linked(), left()]).verdict(), Verdict::Ask);
}

#[test]
fn the_others_status_is_that_of_the_busiest() {
    for (others, status) in [
        (&["idle", "done"] as &[&str], "idle"),
        (&[], "idle"),
        (&["idle", "unknown"], "unknown"),
        (&["unknown", "blocked"], "blocked"),
        (&["blocked", "working", "idle"], "working"),
    ] {
        let others = others.iter().enumerate().map(|(n, status)| agent("w1", &format!("p{n}"), status));
        let all: Vec<_> = others.chain([agent("w1", "me", "working"), agent("w2", "p9", "working")]).collect();
        assert_eq!(status_without(&agents(&all), "w1", "me"), status);
    }
}

/// The hourly round knows nothing of a topic, so it leaves one alone in which herdr can't tell what an agent does.
#[test]
fn a_topic_is_free_once_nobody_there_is_busy() {
    for (status, named, by_itself) in [
        ("idle", true, true),
        ("done", true, true),
        ("unknown", true, false),
        ("working", false, false),
        ("blocked", false, false),
    ] {
        let all = agents(&[agent("w1", "p1", "idle"), agent("w1", "p2", status), agent("w2", "p3", "working")]);
        assert_eq!((is_free(&all, "w1", true), is_free(&all, "w1", false)), (named, by_itself), "{status}");
    }
    assert!(is_free(&[], "w1", false));
    let odd = agents(&[json!({"workspace_id": "w1", "pane_id": "p1"})]);
    assert!(is_free(&odd, "w1", true) && !is_free(&odd, "w1", false));
}

#[test]
fn another_turn_has_another_number() {
    let mut its = agent("w1", "p1", "idle");
    assert_eq!(turn_of(&agents(&[its.clone()]), "p1"), "p1 none");
    its["completion_seq"] = json!(5);
    assert_eq!(turn_of(&agents(&[its.clone()]), "p1"), "p1 5");
    assert_eq!(turn_of(&agents(&[its]), "p2"), "p2 gone");
}

#[test]
fn only_a_time_settles_what_the_user_wrote() {
    assert_eq!(since(Some("1772409600")), 1_772_409_600.0);
    for none in [None, Some(""), Some("soon"), Some("-5"), Some("1e9")] {
        assert_eq!(since(none), 0.0, "{none:?}");
    }
}

#[test]
fn each_topic_has_a_line() {
    let line = |reason: Reason, branch: Option<&str>| {
        view::line(&tree("w1", "feat-x"), Some(&Judged { branch: branch.map(str::to_owned), reason }), "main")
    };
    let columns = |verdict: &str, branch: &str, why: &str| format!("{verdict:<5} w1     {:<36} {branch:<40} {why}", "feat-x");
    assert_eq!(line(Reason::Merged(How::AllIn, vec![]), Some("feat/x")), columns("done", "feat/x", "all in main"));
    assert_eq!(
        line(Reason::InUse(Use::Dark("w1-2".into())), Some("feat/x")),
        columns(
            "keep",
            "feat/x",
            "nobody can tell whether its lead or a worker has a background job running, as the pane w1-2 shows nothing or can't be read. \
             Look at it, and close it if nothing runs there"
        )
    );
    assert_eq!(line(Reason::Detached, None), columns("keep", "(detached)", "detached HEAD: look at it yourself"));
    assert_eq!(view::line(&tree("w1", "feat-x"), None, "main"), columns("keep", "?", "can't tell what's open in it"));
    let unknown = More::Unknown(Unknown::Lead("feat-x".into(), "/turns/feat-x.json".into()));
    let more = vec![unknown, More::Branch("feat/y".into()), More::Left("it was cut off".into())];
    assert_eq!(
        line(Reason::Merged(How::Pull(7), more), Some("feat/x")),
        columns(
            "ask",
            "feat/x",
            "pull request #7 is merged, but nobody can tell whether its lead has another pull request open: what the hook of \
             feat-x had to write down is missing or can't be read: /turns/feat-x.json. Also, its lead has feat/y too, with commits in no merged pull request. Also, it was cut off"
        )
    );
}

/// The files first, only so many of each, and nothing that a terminal would take for more than text.
#[test]
fn it_says_all_that_would_be_lost() {
    let many = |what: &str, n: usize| (1..=n).map(|n| format!("{what}{n}")).collect::<Vec<_>>();
    let mut ignored = vec!["built/".to_owned()];
    ignored.extend(many("i", 41));
    let lost = Lost {
        files: many("?? f", 21),
        ignored,
        commits: vec!["abc one\u{1b}[31m".into()],
        only: vec![Only { repo: "/tmp/copy".into(), what: "?? new\u{1b}[31m".into(), state: "1".into() }],
        pull: Some(7),
        hold: true,
        talks: vec!["the user wrote to it".into()],
    };
    let said = view::would_lose(&lost, "main", "0123456789ab");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[..3], ["dropping it would lose:", "uncommitted files, 21:", "  ?? f1"]);
    assert_eq!(lines[22..24], ["files and folders that git ignores, 42:", "  i1"]);
    assert!(!said.contains("f21") && !said.contains("i41") && !said.contains("built/") && !said.contains('\u{1b}'));
    let end = [
        "commits and changed files that are only in the temporary folders of its sessions, 1:",
        "  /tmp/copy: ?? new[31m",
        "pull request #7: GitHub closes it, as its branch goes",
        "it's on hold: the user is talking with its lead, or wants it kept",
        "the user wrote to it",
        "state: 0123456789ab",
    ];
    assert_eq!(lines[lines.len() - end.len()..], end);
    assert_eq!(view::would_lose(&Lost::default(), "main", "0"), "dropping it would lose:\nnothing\nstate: 0");
}

#[test]
fn it_says_what_became_of_the_temporary_folders() {
    let sizes = [
        (0, "0 kB"),
        (1_499, "1 kB"),
        (999_499, "999 kB"),
        (999_500, "1 MB"),
        (640_400_000, "640 MB"),
        (999_500_000, "1.0 GB"),
        (3_249_000_000, "3.2 GB"),
        (110_000_000_000, "110.0 GB"),
    ];
    for (bytes, size) in sizes {
        assert_eq!(
            view::freed("feat-x", bytes, true),
            format!("feat-x: the temporary folders of its sessions are deleted, which freed {size}")
        );
    }
    let only = |n: u32| Only { repo: "/tmp/copy".into(), what: format!("?? f{n}\u{1b}"), state: "1".into() };
    let stays = [Stays::Runs, Stays::Open, Stays::Only((1..=12).map(only).collect()), Stays::Unsure("no\u{1b} answer".into())];
    let stays = Vec::from(stays.map(|why| ("/tmp/a\u{1b}".to_owned(), why)));
    assert_eq!(
        view::stay("feat-x", &Cleared { freed: None, stays }),
        [
            "feat-x: /tmp/a stays: its session still runs".to_owned(),
            "feat-x: /tmp/a stays: a process uses it".to_owned(),
            "feat-x: /tmp/a stays: this is only in a temporary folder of its sessions: /tmp/copy: ?? f1, and 11 more".to_owned(),
            "feat-x: /tmp/a stays: no answer".to_owned(),
        ]
    );
    let strange = Removed {
        here: false,
        there: There::Not,
        own: vec![],
        talks: vec![],
        strange: vec![("/tmp/a".into(), Strange::Unknown), ("/tmp/b".into(), Strange::Elsewhere)],
    };
    let why = "stays: a session had it that began there, and no agent of Heel's is known to have had that one";
    assert_eq!(
        view::did(&tree("w1", "feat-x"), &strange, "main"),
        format!("w1 feat-x: removed\nw1 feat-x: /tmp/a {why}\nw1 feat-x: /tmp/b doesn't go with it: its session began elsewhere")
    );
}

#[test]
fn it_says_what_became_of_it() {
    let said = |did: Did| view::did(&tree("w1", "feat-x"), &did, "main");
    let own: Vec<String> = (1..=12).map(|n| format!("n{n}")).collect();
    assert_eq!(
        said(Removed { here: true, there: There::Newer, own, talks: vec![], strange: vec![] }),
        "w1 feat-x: removed, local branch deleted, remote branch kept: it got new commits meanwhile, ignored files that only it had: \
         n1, n2, n3, n4, n5, n6, n7, n8, n9, n10 and 2 more"
    );
    let talks = |talks: &[&str]| {
        let talks = talks.iter().map(|line| line.to_string()).collect();
        said(Removed { here: false, there: There::Not, own: vec![], talks, strange: vec![] })
    };
    assert_eq!(talks(&[]), "w1 feat-x: removed");
    assert_eq!(
        talks(&["the user wrote to it", "the user wrote to a worker"]),
        "w1 feat-x: removed\nw1 feat-x: this went with it, and nobody had dealt with it: the user wrote to it. Also, the user wrote to a worker"
    );
    let left = Judged { branch: Some("feat/x".into()), reason: Reason::Merged(How::AllIn, vec![More::Branch("feat/y".into())]) };
    assert_eq!(
        said(Did::Left(left)),
        "w1 feat-x: read (all in main, but its lead has feat/y too, with commits in no merged pull request), left alone"
    );
    assert_eq!(
        said(Did::New(vec!["the user wrote to it: \u{1b}[31mwait".into(), "the user wrote to a worker".into()])),
        "w1 feat-x: read (the user wrote to it: [31mwait. Also, the user wrote to a worker), left alone, as that came after the last \
         look at it. Once it's settled, it can go"
    );
}
