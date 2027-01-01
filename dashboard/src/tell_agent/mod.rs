//! `heel tell-agent`, for the heel-watch skill's tell-agent.sh.
//!
//! Tell a lead something, or as a lead one of your workers, and hear whether it has read it.
//!
//!     tell-agent.sh <agent> '<text>'
//!     tell-agent.sh <agent> - <<'END'      a longer one, from stdin
//!
//! It puts "From the coordinator:" before it, or "From your lead:" if a lead runs it, and types it into the
//! agent's pane. It says what came of that:
//!     has read it        its hook has seen it
//!     is working         it reads it between two steps, or right after this turn
//!     is blocked         herdr can't type there now. It's kept, and the agent gets it with the user's answer to its question,
//!                        which stays open until then, or at the end of its turn
//! It fails if the agent isn't there, if herdr can't do it, or if an idle agent hasn't read it after 10 seconds.
//! Until it's read, wait-agent.sh waits for that too, and says so if it doesn't come.

mod data;
pub mod logic;
pub mod view;

use crate::print;
pub use data::is_a_lead;
use data::Its;
use logic::{No, Told};
use std::io::{stdin, Read};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    let [agent, text] = *words else { usage() };
    let mut input = vec![];
    if text == "-" {
        let _ = stdin().read_to_end(&mut input);
    }
    let text = if text == "-" { String::from_utf8_lossy(&input) } else { text.into() };
    if agent.is_empty() || agent.starts_with('-') || text.trim().is_empty() {
        usage()
    }
    match tells(agent, &logic::from(is_a_lead(), &text)) {
        Ok(told) => print(&view::told(agent, told)),
        Err(no) => {
            eprintln!("tell-agent: {}", view::why_not(agent, &no));
            exit(1)
        }
    }
    exit(0)
}

fn usage() -> ! {
    eprintln!("{}", view::USAGE);
    exit(2)
}

/// Tells it that, given who it's from. It's written down first: from then on it's known whether that was read, and whatever keeps it from
/// being typed, its hook has it. Never both: whoever gives it says so first, under the lock of that file.
pub fn tells(agent: &str, text: &str) -> Result<Told, No> {
    let its = Its::find(agent)?;
    // One after the other, as its hook goes by that: if a later one came, an earlier one is lost.
    match its.alone(|| sends(&its, text))? {
        Err(No::Unread) if its.reads(text) => Ok(Told::Read),
        told => told,
    }
}

/// It's unread if it was typed just now, and can be read any moment.
fn sends(its: &Its, text: &str) -> Result<Told, No> {
    if !its.has_hooks() {
        return its.types(text).map(|()| Told::Typed);
    }
    let n = its.writes(text)?;
    // Only now: once it isn't blocked any more, its hook looks there.
    let state = match its.state() {
        Ok(state) => state,
        Err(no) => return its.has_no(n, no),
    };
    if state == "blocked" {
        return Ok(Told::Kept);
    }
    if !its.unless_read(n, |order| order.kept = false)? {
        return Ok(Told::Read);
    }
    if let Err(no) = its.types(text) {
        // Something can have come up just now.
        its.unless_read(n, |order| order.kept = true)?;
        return if its.state().is_ok_and(|state| state == "blocked") { Ok(Told::Kept) } else { its.has_no(n, no) };
    }
    if state == "working" {
        Ok(Told::Queued)
    } else {
        Err(No::Unread)
    }
}

#[cfg(test)]
mod tests;
