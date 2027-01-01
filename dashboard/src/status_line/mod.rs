//! `heel status-line`, for dashboard/status-line.sh: Claude Code's status line for coordinators, leads and workers.
//!
//! Claude Code gives the plan limits to a status line only, so this saves them for the usage pane, in state/limits.json of Heel's folder:
//! one file, as limits are per account. Then it runs the user's own status line, if they have one, with the same input, and prints what
//! that prints. It costs no tokens.
//!
//!     status-line.sh                       Claude Code runs this, with JSON on stdin
//!     status-line.sh --settings <folder>   prints what to pass to `claude --settings` for a session started in that folder
//!
//! Sessions of Heel's get that without the second one: see `settings`.

mod data;
mod logic;
mod view;

use crate::print;
use crate::system::json;
use crate::time::now;
use serde_json::Value;
use std::process::exit;

/// What those sessions have as their status line, in the folder of Heel's settings.
pub const SCRIPT: &str = "dashboard/status-line.sh";

pub fn run(words: &[&str]) -> ! {
    if let ["--settings", folder @ ..] = words {
        print(&settings(folder.first().copied().unwrap_or_default()).to_string());
        exit(0)
    }
    let given = data::given();
    let own = line(&given);
    if data::is_within_itself() {
        exit(0)
    }
    let Some(command) = own else { exit(0) };
    let failed = data::go_on_as(&command, &given);
    eprintln!("status-line.sh: {failed}");
    exit(failed.status())
}

/// What a session that starts in that folder gets with its --settings.
pub fn settings(folder: &str) -> Value {
    let script = format!("{}/{SCRIPT}", crate::data());
    let command = view::word(&script, &crate::home().to_string_lossy());
    logic::in_front(logic::own(data::settings(folder)), command)
}

/// Keeps the limits that Claude Code gives with that, and says which command is the user's own status line.
fn line(given: &[u8]) -> Option<String> {
    let given = json(given).unwrap_or_default();
    if let Some(told) = logic::told(&given) {
        if let Some(new) = logic::newer(data::kept(), told, now()) {
            data::keep(&new);
        }
    }
    logic::command(&logic::own(data::settings(logic::folder(&given))))
}

#[cfg(test)]
mod tests;
