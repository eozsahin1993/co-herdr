//! What the status line reads, keeps and runs.

use crate::ask::{self, Failed};
use crate::shared::kept::One;
use crate::shared::limits::Limits;
use crate::system::{load, save};
use serde_json::Value;
use std::env;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Set for the user's own status line, so that it's known if that is this one again.
const WITHIN: &str = "HEEL_STATUS_LINE";

/// What Claude Code gives, with one end of line.
pub fn given() -> Vec<u8> {
    let mut given = Vec::new();
    let _ = io::stdin().read_to_end(&mut given); // what came until then counts
    given.truncate(given.iter().rposition(|&c| c != b'\n').map_or(0, |last| last + 1));
    given.push(b'\n');
    given
}

pub fn is_within_itself() -> bool {
    env::var_os(WITHIN).is_some_and(|set| !set.is_empty())
}

/// The settings that count for a session in that folder, or in this one if it's "", in Claude Code's order: the project's local
/// ones, its shared ones, the user's.
pub fn settings(folder: &str) -> impl Iterator<Item = Value> {
    let its = Path::new(if folder.is_empty() { "." } else { folder }).join(".claude");
    let all = [its.join("settings.local.json"), its.join("settings.json"), crate::home().join(".claude/settings.json")];
    all.into_iter().map(|file| load(&file))
}

fn file() -> PathBuf {
    crate::state().join("limits.json")
}

pub fn kept() -> Limits {
    Limits::read(&load(&file())).unwrap_or_default()
}

/// If that fails, the usage pane says how old its numbers are.
pub fn keep(limits: &Limits) {
    let _ = save(&file(), &limits.written());
}

/// Returns only if it can't be started.
pub fn go_on_as(command: &str, given: &[u8]) -> Failed {
    ask::go_on_with(given, (WITHIN, "1"), "/bin/sh", &["-c", command])
}
