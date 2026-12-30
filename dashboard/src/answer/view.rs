//! What the agent is told, and what answer.sh says to the coordinator.

use super::logic::No;

pub const USAGE: &str = "usage: answer.sh <agent> '<answer>'";

/// Its hook goes by how that begins.
pub fn prompt(answer: &str, was_closed: bool) -> String {
    let note = if was_closed { " I closed it only to get this to you; they didn't decline it." } else { "" };
    format!("From the coordinator: the user answered your question through me.{note} Their answer: {answer}")
}

pub fn done(agent: &str) -> String {
    format!("{agent} has the answer")
}

pub fn why_not(agent: &str, no: &No) -> String {
    let look = format!("look with herdr agent read {agent}");
    let why = match no {
        No::Gone => format!("no live agent named {agent}"),
        No::Approval => format!("{agent} waits on an approval, not a question: the user has to answer that in its pane"),
        No::WentOn(state) => format!("{agent} isn't waiting on an answer (it's {state}): the user may have answered in its pane"),
        No::Another => format!("{agent} no longer shows that question, so nothing was sent: {look}"),
        No::StaysOpen => format!("the question of {agent} didn't close: {look}"),
        No::Failed(why) => format!("{why}. {agent} may not have the answer: {look}"),
    };
    format!("answer: {why}")
}
