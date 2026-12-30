//! What topic.sh takes for the user's words. What it keeps with a branch is in tests/test-topic.sh and tests/test-waiting.sh, with the
//! real git.

use super::logic::{call, has_words, kept, Call};
use super::view::{told, USAGE};
use crate::shared::topic::Branch;
use std::fs;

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
fn the_usage_is_at_the_top_of_the_script() {
    let script = fs::read_to_string(crate::clone().join("skills/heel-watch/topic.sh")).unwrap();
    let there: Vec<&str> =
        script.lines().filter_map(|line| line.strip_prefix("# ")).filter(|line| line.starts_with("  topic.sh")).collect();
    assert_eq!(there.join("\n"), USAGE);
}
