//! A line for each lead, for the coordinator to read.

use super::logic::{Marks, Row, Todo, What};
use std::fmt::Write;

pub fn line(row: &Row) -> String {
    let todo = match row.todo {
        Todo::Read => "read",
        Todo::Wait => "wait",
    };
    let marks = marks(&row.marks);
    match &row.what {
        What::Lead { name, status, pull, gave, unknown } => {
            let pull = pull.map_or_else(String::new, |number| format!("#{number}"));
            let gave = gave.as_ref().map_or_else(String::new, |state| format!(" handed over: {}", state.word()));
            let unknown = unknown.as_ref().map_or_else(String::new, |kind| {
                format!(" runs on {kind}, which Heel doesn't know: see in its pane whether a job of its own still runs")
            });
            format!("{todo:<5} {name:<32} {status:<8} {pull}{gave}{unknown}{marks}")
        }
        What::Gone(branch) => format!("{todo:<5} {branch:<32} {:<8}{marks}", "gone"),
    }
}

/// What is so of its branch, each with a blank before it.
fn marks(marks: &Marks) -> String {
    let mut all = String::new();
    for wrote in &marks.wrote {
        let _ = write!(all, " {wrote}");
    }
    match marks.held.as_deref() {
        Some("") => all += " on hold: the user talks with its lead",
        Some(why) => all += &format!(" on hold: {why}"),
        None => {}
    }
    match marks.review.as_deref() {
        Some("") => all += " the user reviews it, but nobody wrote down where they asked for that",
        Some(words) => all += &format!(" the user reviews it, as they said: \"{words}\""),
        None => {}
    }
    if !marks.merge.is_empty() {
        let _ = write!(all, " the user says it can be merged: \"{}\"", marks.merge);
    }
    if !marks.waits.is_empty() {
        let _ = write!(all, " waits for {}: see below", marks.waits);
    }
    all
}
