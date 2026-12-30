//! What sweep-loop.sh says, and what the loop puts into its log.

pub const USAGE: &str = "usage: sweep-loop.sh";
pub const NO_SESSION: &str = "run this from a Claude Code session: CLAUDE_PID names no live process";
pub const FAILED: &str = "that round failed; the next one tries again";

pub fn runs_already(project: &str) -> String {
    format!("the hourly cleanup of {project} already runs")
}

pub fn runs(project: &str, log: &str) -> String {
    format!("the hourly cleanup of {project} runs until this session ends; its log: {log}")
}

pub fn did_not_start(log: &str) -> String {
    format!("it didn't start; see {log}")
}

pub fn too_long(limit: f64) -> String {
    format!("the round took over {limit} seconds, stopped")
}

/// A line of the log.
pub fn note(when: &str, what: &str) -> String {
    format!("{when} {what}")
}
