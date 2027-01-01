//! topic.sh in a made-up world. What the real git makes of it is in dashboard/tests/real/topic.rs.

use super::logic::{call, has_words, kept, Call};
use super::topic;
use super::view::{told, USAGE};
use crate::shared::topic::Branch;
use crate::start::Stop;
use crate::starter::is_at_the_top;
use crate::world::{World, MAIN};

/// With the branch feat/x. `merge`: who merges, as the settings have it. "": they say nothing of it.
fn world(merge: &str) -> World {
    let w = World::new();
    w.new_branch("feat/x");
    if !merge.is_empty() {
        w.settings(&format!("- Merge: {merge}"));
    }
    w
}

/// What it prints for feat/x.
#[track_caller]
fn says(words: &[&str]) -> String {
    topic(&[&["feat/x"], words].concat()).unwrap_or_else(|Stop(why, _)| panic!("it's refused: {why}")).join("\n")
}

/// Why it does nothing, and with which status.
#[track_caller]
fn refuses(words: &[&str]) -> (String, i32) {
    let Err(Stop(why, status)) = topic(words) else { panic!("it's taken: {words:?}") };
    (why, status)
}

/// What is kept with feat/x, each by its name without "coord".
#[track_caller]
fn keeps(w: &World, wanted: &[(&str, &str)]) {
    let names = ["Hold", "HoldWhy", "MergeAt", "MergeWhen", "MergeWords", "Review", "ReviewWords"];
    let all = names.iter().filter_map(|name| Some((*name, w.marked("feat/x", &format!("coord{name}"))?)));
    assert_eq!(all.collect::<Vec<_>>(), wanted.iter().map(|(name, value)| (*name, (*value).to_owned())).collect::<Vec<_>>());
}

/// A coordinator that merges once handed a topic to a user who had never asked for it.
#[test]
fn where_the_coordinator_merges_a_review_needs_the_users_words() {
    let w = world("me");
    for words in [&["feat/x", "review"] as &[&str], &["feat/x", "review", " "], &["feat/x", "review", "<their words>"]] {
        let (why, status) = refuses(words);
        assert!(why.contains("Merge is me in this project") && why.contains("topic.sh feat/x review '<their words>'"), "{why}");
        assert_eq!(status, 1);
    }
    keeps(&w, &[]);
    says(&["review", "I'll read that one myself"]);
    keeps(&w, &[("Review", "you"), ("ReviewWords", "I'll read that one myself")]);
    assert_eq!(says(&[]), "the user reviews it: I'll read that one myself");
}

#[test]
fn where_the_user_merges_it_needs_none() {
    for merge in ["you", ""] {
        let w = world(merge);
        says(&["review"]);
        keeps(&w, &[("Review", "you")]);
        assert_eq!(says(&[]), "the user reviews it: nobody wrote down where they asked for that");
    }
}

#[test]
fn their_word_to_merge_and_their_review_end_each_other() {
    let w = world("me");
    says(&["review", "let me look first"]);
    assert!(refuses(&["feat/x", "merge"]).0.contains("give the words"));
    keeps(&w, &[("Review", "you"), ("ReviewWords", "let me look first")]);
    says(&["merge", "fine, merge it"]);
    let when = w.state().now.to_string();
    keeps(&w, &[("MergeAt", MAIN), ("MergeWhen", &when), ("MergeWords", "fine, merge it")]);
    assert_eq!(says(&[]), "the user says it can be merged: fine, merge it");
    says(&["review", "wait, let me read it again"]);
    keeps(&w, &[("Review", "you"), ("ReviewWords", "wait, let me read it again")]);
}

/// As it was pushed, if it was: dashboard/tests/real/topic.rs has one that went on since.
#[test]
fn their_word_is_about_its_last_commit() {
    let w = world("me");
    for (commit, is_pushed) in [("feat/x@1", false), ("feat/x@2", true)] {
        w.commit("feat/x");
        if is_pushed {
            w.push("feat/x");
        }
        says(&["merge", "merge it"]);
        assert_eq!(w.marked("feat/x", "coordMergeAt").as_deref(), Some(commit));
    }
}

#[test]
fn only_a_review_nobody_asked_for_can_be_taken_off() {
    let w = world("me");
    w.mark("feat/x", "coordReview", "you");
    says(&["unreview"]);
    keeps(&w, &[]);
    says(&["review", "I want to read it"]);
    let (why, status) = refuses(&["feat/x", "unreview"]);
    assert!(why.contains("I want to read it") && status == 1, "{why}");
    keeps(&w, &[("Review", "you"), ("ReviewWords", "I want to read it")]);
}

#[test]
fn a_hold_goes_on_and_off() {
    let w = world("you");
    says(&["hold"]);
    keeps(&w, &[("Hold", "true")]);
    assert_eq!(says(&[]), "on hold: the user talks with its lead");
    says(&["hold", "until the demo on Friday"]);
    // A lead that holds it for a talk, and doesn't know of the other one.
    assert!(says(&["hold"]).contains("is on hold: until the demo on Friday"));
    keeps(&w, &[("Hold", "true"), ("HoldWhy", "until the demo on Friday")]);
    assert!(says(&["release"]).contains("It was: until the demo on Friday"));
    keeps(&w, &[]);
    says(&["release"]);
    assert_eq!(says(&[]), "nothing: the project's Merge setting decides");
}

/// git takes any name without a word, and then nothing is held.
#[test]
fn a_branch_that_isnt_there_is_refused() {
    let _w = world("you");
    assert_eq!(refuses(&["feat/typo", "hold"]), ("there is no branch feat/typo, here or on GitHub".to_owned(), 1));
    for words in [&[] as &[&str], &["--help"], &["feat/x", "approve"], &["feat/x", "release", "now"]] {
        assert_eq!(refuses(words), (USAGE.to_owned(), 2), "{words:?}");
    }
}

#[test]
fn each_takes_so_many_words() {
    let all = ["", "review", "merge", "unreview", "hold", "release", "waits", "go"];
    let taken = |many: usize| all.into_iter().filter(|what| call(what, many).is_some()).collect::<Vec<_>>();
    assert_eq!(taken(1), ["", "review", "merge", "hold"]);
    assert_eq!(taken(2), ["review", "merge", "unreview", "hold", "release", "go"]);
    assert_eq!(taken(3), ["review", "merge", "hold", "waits"]);
    assert_eq!((call("merge", 3), call("merged", 3)), (Some(Call::Merge), None));
}

#[test]
fn words_are_kept_on_one_line_and_cut_between_two_characters() {
    assert_eq!(kept("yes,\nmerge\tit\r"), "yes, merge it ");
    let fits = "a".repeat(600);
    assert_eq!(kept(&fits), fits);
    assert_eq!(kept(&(fits.clone() + "b")), fits + "...");
    // 598 bytes, and then one that takes four, or three, or two.
    let start = "a".repeat(598);
    assert_eq!(kept(&format!("{start}👍 yes")), format!("{start}..."));
    assert_eq!(kept(&format!("{start}よい")), format!("{start}..."));
    assert_eq!(kept(&format!("{start}üü")), format!("{start}ü..."));
}

#[test]
fn a_thumbs_up_is_an_answer_and_a_dash_is_none() {
    for words in ["ok", "👍", "はい", "да", "1", "<b>yes</b> do", "yes, <3"] {
        assert!(has_words(words), "{words}");
    }
    for none in ["", "  ", "-", "...", "?!", "<their words>", " \u{b}\u{c} "] {
        assert!(!has_words(none), "{none:?}");
    }
}

#[test]
fn it_tells_all_that_is_written_down() {
    let mut topic = Branch { name: "feat/x".into(), ..Branch::default() };
    assert_eq!(told(&topic), ["nothing: the project's Merge setting decides"]);
    (topic.reviewer, topic.hold, topic.waits) = ("you".into(), "true".into(), "feat/a".into());
    assert_eq!(
        told(&topic),
        [
            "the user reviews it: nobody wrote down where they asked for that",
            "on hold: the user talks with its lead",
            "it waits until feat/a is merged"
        ]
    );
    (topic.review_words, topic.hold_why) = ("I want to see it".into(), "they try it out".into());
    assert_eq!(told(&topic)[..2], ["the user reviews it: I want to see it", "on hold: they try it out"]);
}

#[test]
fn the_usage_is_written_at_the_top() {
    assert!(is_at_the_top(USAGE, include_str!("../mod.rs")));
}
