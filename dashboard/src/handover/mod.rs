//! `heel handover <state>`: a lead hands over to the coordinator. What it's for and what it needs is at the top of the heel-watch
//! skill's handover.sh, which runs it.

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
