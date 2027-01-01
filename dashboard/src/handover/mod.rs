//! `heel handover`, for the heel-watch skill's handover.sh.
//!
//! What a lead tells the coordinator at the end of a turn that the coordinator began: in fixed fields, and
//! checked, as the coordinator goes by it. Not a message to the user: that is the lead's last message.
//!
//!     handover.sh ready      the topic is done, and its pull request can have the final check
//!     handover.sh answered   it asked something, or for something without a pull request: the last message has it
//!     handover.sh stuck      it can't go on by itself
//!
//! The fields go in as lines on stdin, each as long as it needs to be, but at most 800 characters:
//!
//!     handover.sh ready <<'END'
//!     user: what the user can see or do now, in plain words, as it's passed on to them
//!     tested: what you ran, with the results, and what you didn't run
//!     review: what the review found, and what you did about it
//!     open: what the user or the coordinator should decide or know, or: nothing
//!     END
//!
//! `ready` needs user, tested and review; `stuck` needs user, and open for what's in the way. It looks up
//! the pull request, the commit, CI and the reviewed commit itself. For `ready` they have to be
//! right: all is committed and pushed, CI is green, or there is none, and the branch was reviewed, unless
//! the project's Review setting is none. If not, it says what's missing, and nothing was handed over.

mod data;
mod logic;
mod view;

use crate::print;
use crate::shared::turn::State;
use data::Lead;
use logic::{weigh, Fields, No};
use std::io::{self, IsTerminal, Read};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    let state = match words {
        ["ready"] => State::Ready,
        ["answered"] => State::Answered,
        ["stuck"] => State::Stuck,
        _ => usage(),
    };
    if data::is_a_worker() {
        no(&view::why_not(&No::Worker))
    }
    let mut stdin = io::stdin();
    if stdin.is_terminal() {
        usage()
    }
    let mut told = vec![];
    let _ = stdin.read_to_end(&mut told);
    let lead = Lead::who_asks().map_err(|why| view::why_not(&why));
    match lead.and_then(|lead| hands_over(&lead, &state, &String::from_utf8_lossy(&told))) {
        Ok(said) => print(&said),
        Err(why) => no(&why),
    }
    exit(0)
}

/// Writes down what it told, if all is right. What to say to it then, or what is wrong.
fn hands_over(lead: &Lead, state: &State, told: &str) -> Result<String, String> {
    let no = |why| view::why_not(&why);
    let mut fields = Fields::read(told);
    let topic = lead.topic(state).map_err(no)?;
    let (wrong, facts) = weigh(state, &fields, topic.as_ref());
    if !wrong.is_empty() {
        return Err(view::wrong(&wrong));
    }
    if *state == State::Ready && topic.as_ref().is_some_and(|topic| topic.no_reviews) {
        fields.has_at_least("review", view::NO_REVIEW);
    }
    let facts: Vec<String> = facts.iter().map(view::fact).collect();
    lead.hands_over(state, fields, topic.as_ref(), &facts).map_err(no)?;
    Ok(view::done(state, &facts))
}

fn no(why: &str) -> ! {
    eprintln!("{why}");
    exit(1)
}

fn usage() -> ! {
    eprintln!("{}", view::USAGE);
    exit(2)
}

#[cfg(test)]
mod tests;
