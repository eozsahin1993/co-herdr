//! A line for each topic, for the coordinator to read.

use super::logic::{Row, Todo, Why};

/// As at the top of queue.sh.
pub const USAGE: &str = "  queue.sh                   each of them: whether it can start now, or what it waits for
  queue.sh --next            only those that can start now
  queue.sh brief <branch>    its brief
  queue.sh first <branch>    it goes before the others: the user wants it first
  queue.sh drop <branch>     the user doesn't want it any more";

pub fn line(row: &Row) -> String {
    let todo = match row.todo {
        Todo::Start => "start",
        Todo::Queue => "queue",
    };
    let branch = &row.branch;
    let why = match &row.why {
        Why::Starting => "it's being started now".to_owned(),
        Why::Blocked => format!(
            "its lead waits for an answer, and doesn't have its brief yet: once that is answered, start-lead.sh {branch} sends it"
        ),
        Why::Working => format!(
            "its lead works on something else, and doesn't have its brief yet: once that turn is over, start-lead.sh {branch} sends it"
        ),
        Why::Limit { max, has_brief: true } => format!("limited by Busy at once ({max})"),
        Why::Limit { max, has_brief: false } => {
            format!("limited by Busy at once ({max}), and its brief isn't kept yet: start-lead.sh {branch} --brief <file>")
        }
        Why::CutOff => format!(
            "its start was cut off before it had its brief: start-lead.sh {branch} goes on with it. If its lead has all it needs by now: queue.sh drop {branch}"
        ),
        Why::Place { has_brief: true } => format!("there's a place for it now: start-lead.sh {branch}, which has its brief"),
        Why::Place { has_brief: false } => format!(
            "there's a place for it now, but its brief was never kept: write it, or ask the user again, then start-lead.sh {branch} --brief <file>"
        ),
    };
    format!("{todo:<5} {branch:<32} {why}")
}

pub fn isnt_queued(branch: &str) -> String {
    format!("{branch} isn't queued")
}

pub fn has_no_brief(branch: &str) -> String {
    format!("{branch} is queued without a brief")
}

pub fn goes_first(branch: &str) -> String {
    format!("{branch} goes first")
}

pub fn is_dropped(branch: &str) -> String {
    format!("{branch} isn't queued any more")
}
