//! What the agent is told, and what answer.sh says to the coordinator.

use super::logic::No;
use crate::tell_agent::logic::Told;
use crate::tell_agent::view::told;

pub const USAGE: &str = "usage: answer.sh <agent> '<answer>'";

/// Its hook goes by how that begins.
pub fn prompt(answer: &str, was_closed: bool) -> String {
    let note = if was_closed { " I closed it only to get this to you; they didn't decline it." } else { "" };
    format!("From the coordinator: the user answered your question through me.{note} Their answer: {answer}")
}

pub fn done(agent: &str, how: Told) -> String {
    match how {
        Told::Read | Told::Typed => format!("{agent} has the answer"),
        Told::Queued | Told::Kept => told(agent, how),
    }
}

pub fn why_not(agent: &str, no: &No) -> String {
    let look = format!("look with herdr agent read {agent}");
    let why = match no {
        No::Gone => format!("no live agent named {agent}"),
        No::Approval => format!("{agent} waits on an approval, not a question: the user has to answer that in its pane"),
        No::WentOn(state) => format!("{agent} isn't waiting on an answer (it's {state}): the user may have answered in its pane"),
        No::Another => format!("{agent} no longer shows that question, so nothing was sent: {look}"),
        No::StaysOpen => format!("the question of {agent} didn't close: {look}"),
        No::Failed(why) => format!("{why}. {agent} doesn't have the answer: {look}"),
        No::Untold { why: why @ crate::tell_agent::logic::No::Unread, .. } => crate::tell_agent::view::why_not(agent, why),
        No::Untold { why, was_closed } => {
            let closed = if *was_closed {
                "Its question is closed now, but it doesn't have the answer"
            } else {
                "It doesn't have the answer"
            };
            format!("{}. {closed}: run answer.sh again", crate::tell_agent::view::why_not(agent, why))
        }
    };
    format!("answer: {why}")
}
