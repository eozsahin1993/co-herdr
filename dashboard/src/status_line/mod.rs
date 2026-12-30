//! `heel status-line`: Claude Code's status line for coordinators, leads and workers. What it's for is at the top of
//! dashboard/status-line.sh, which runs it.

mod data;
mod logic;
mod view;

use crate::print;
use crate::system::json;
use crate::time::now;
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    if let ["--settings", folder @ ..] = words {
        print(&settings(folder.first().copied().unwrap_or_default()));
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
fn settings(folder: &str) -> String {
    let script = format!("{}/dashboard/status-line.sh", crate::data());
    let command = view::word(&script, &crate::home().to_string_lossy());
    logic::in_front(logic::own(data::settings(folder)), command).to_string()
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
