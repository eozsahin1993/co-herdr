//! `heel tell-agent <agent> <text>`: tells a lead or a worker something, and says whether it has read it. What it's for is at the top of the
//! heel-watch skill's tell-agent.sh, which runs it.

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
