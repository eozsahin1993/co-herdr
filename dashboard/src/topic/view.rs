//! What topic.sh says.

use crate::shared::topic::Branch;

/// As at the top of topic.sh.
pub const USAGE: &str = "  topic.sh <branch>                     what is written down about it
  topic.sh <branch> review '<words>'    the user wants to review it: the words they asked for that in
  topic.sh <branch> merge '<words>'     they say it can be merged: the words they said it in. Ends their review
  topic.sh <branch> unreview            it's marked for their review, but they never asked for that
  topic.sh <branch> hold ['<why>']      they are talking with its lead, or it's to be kept: no merge, no cleanup. Keeps an earlier why
  topic.sh <branch> release             that is over
  topic.sh <branch> waits <other>       it's to go on only once that other branch is merged. The coordinator says so
  topic.sh <branch> go                  it waits for no other any more. Its merge ends that by itself: see waiting.sh";

fn or<'a>(words: &'a str, none: &'a str) -> &'a str {
    if words.is_empty() {
        none
    } else {
        words
    }
}

/// The start, and what follows it if there is anything.
fn with(start: String, between: &str, words: &str) -> String {
    if words.is_empty() {
        start
    } else {
        start + between + words
    }
}

pub fn told(topic: &Branch) -> Vec<String> {
    let mut all = vec![];
    if topic.reviewer == "you" {
        all.push(format!("the user reviews it: {}", or(&topic.review_words, "nobody wrote down where they asked for that")));
    }
    if !topic.merge_words.is_empty() {
        all.push(format!("the user says it can be merged: {}", topic.merge_words));
    }
    if topic.hold == "true" {
        all.push(format!("on hold: {}", or(&topic.hold_why, "the user talks with its lead")));
    }
    if !topic.waits.is_empty() {
        all.push(format!("it waits until {} is merged", topic.waits));
    }
    if all.is_empty() {
        all.push("nothing: the project's Merge setting decides".to_owned());
    }
    all
}

pub fn no_branch(branch: &str) -> String {
    format!("there is no branch {branch}, here or on GitHub")
}

pub const NO_SETTINGS: &str = "can't read the project's settings, so nothing was written down";

pub fn needs_words(branch: &str) -> String {
    format!(
        "Merge is me in this project: the coordinator merges, and doesn't wait for the user. Only they can take a topic out of that. If \
         they did, give the words they asked to review it in: topic.sh {branch} review '<their words>'. To show them a design or a text \
         isn't that, unless they or a rule want to see it before it goes in: show it, and go on"
    )
}

pub fn is_reviewed(branch: &str, words: &str) -> String {
    with(format!("{branch} waits for the user's review"), ": ", words)
}

pub fn give_words(branch: &str) -> String {
    format!("give the words the user said it can be merged in: topic.sh {branch} merge '<their words>'")
}

pub fn can_be_merged(branch: &str, words: &str) -> String {
    format!("{branch} can be merged, says the user: {words}")
}

pub fn they_asked(branch: &str, words: &str) -> String {
    format!("the user asked for it: {words}. Wait for their word, then: topic.sh {branch} merge '<their words>'")
}

pub fn isnt_reviewed(branch: &str) -> String {
    format!("{branch} isn't marked for the user's review")
}

pub fn is_on_hold(branch: &str, why: &str) -> String {
    with(format!("{branch} is on hold"), ": ", why)
}

pub fn isnt_on_hold(branch: &str, why: &str) -> String {
    with(format!("{branch} isn't on hold any more"), ". It was: ", why)
}

// --- What it waits for ---

pub fn isnt_here(branch: &str) -> String {
    format!("there is no branch {branch} here, so nothing of it can wait")
}

pub fn is_default(branch: &str, other: &str) -> String {
    format!("{other} is the default branch, which is never merged. Name the topic's branch that {branch} is to wait for")
}

pub fn is_merged(other: &str) -> String {
    format!(
        "{other} is merged already, so there is nothing to wait for. If its lead goes on with more, wait for it once that is committed"
    )
}

pub fn is_closed(branch: &str, other: &str) -> String {
    format!(
        "the pull request of {other} was closed without a merge, so {branch} would wait for good: ask the user what to do with it. If \
         {other} goes on, wait for it once its pull request is open again, or more is committed"
    )
}

pub fn waits_itself(branch: &str, other: &str, its: &str) -> String {
    format!("{other} itself waits for {its}, and only one can wait for another: see to {branch} once {other} goes on")
}

pub fn is_awaited(branch: &str, by: &str) -> String {
    format!("{by} waits for {branch}, and only one can wait for another: see to {by} once {branch} goes on")
}

pub fn waits(branch: &str, other: &str) -> String {
    format!("{branch} waits until {other} is merged")
}

pub fn goes_on(branch: &str, other: &str) -> String {
    with(format!("{branch} waits for no other branch"), " any more. It was: ", other)
}
