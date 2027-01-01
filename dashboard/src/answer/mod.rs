//! `heel answer`, for the heel-watch skill's answer.sh.
//!
//! Pass the user's answer on to a lead that asked something, for when they ask
//! you to, for example from the phone.
//!
//!     answer.sh <agent> '<the user's answer, in their words>'
//!
//! herdr refuses a prompt to a blocked agent. So this closes the question (in
//! Claude Code with Esc), which ends that turn, and sends the answer as a prompt. It won't close
//! anything but a question: Esc on an approval would deny it.

mod data;
mod logic;
mod view;

use crate::print;
use crate::tell_agent::{logic::Told, tells};
use data::Its;
use logic::{does, Does, No};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    let [agent, answer] = *words else { usage() };
    if agent.is_empty() || answer.is_empty() {
        usage()
    }
    match answers(agent, answer) {
        Ok(told) => print(&view::done(agent, told)),
        Err(no) => {
            eprintln!("{}", view::why_not(agent, &no));
            exit(1)
        }
    }
    exit(0)
}

fn usage() -> ! {
    eprintln!("{}", view::USAGE);
    exit(2)
}

fn answers(agent: &str, answer: &str) -> Result<Told, No> {
    let (its, state) = Its::find(agent)?;
    let was_closed = match does(&state) {
        Does::Closes => closes(&its).map(|()| true)?,
        Does::Tells => false,
        Does::Nothing => return Err(No::WentOn(state)),
    };
    tells(agent, &view::prompt(answer, was_closed)).map_err(|why| No::Untold { why, was_closed })
}

/// With vim keys on, the first key only leaves the text field. So it looks again before each: by then it may show something else.
fn closes(its: &Its) -> Result<(), No> {
    let asked = its.question().ok_or(No::Approval)?;
    for _ in 0..2 {
        if its.asks().as_ref() != Some(&asked) {
            return Err(No::Another);
        }
        if its.closes()? {
            return Ok(());
        }
    }
    Err(No::StaysOpen)
}

#[cfg(test)]
mod tests;
