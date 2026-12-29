//! The topics that wait for a place, from the file of the heel-kickoff skill's queue.sh.

use crate::system::{load, run};
use serde_json::Value;
use std::fs;

pub struct Entry {
    pub branch: Option<String>,
    /// Whether it was sent its brief.
    pub sent: bool,
    /// Since when it waits.
    pub at: Option<f64>,
}

/// All that are in it, in its order. Without any such file, nothing is asked.
pub fn entries() -> Vec<Entry> {
    let state = crate::state();
    let is_queue = |name: &str| name.starts_with("queue.") && name.ends_with(".json");
    let some = fs::read_dir(&state).is_ok_and(|files| files.flatten().any(|file| is_queue(&file.file_name().to_string_lossy())));
    if !some {
        return vec![];
    }
    // Which one is this repository's, it says itself: another one can have a folder of the same name.
    let Some(id) = run("git", &["config", "--local", "--get", "coord.queue"]) else { return vec![] };
    let entry = |entry: &Value| Entry {
        branch: entry["branch"].as_str().map(str::to_owned),
        sent: entry["sent"] == true,
        at: entry["at"].as_f64(),
    };
    load(&state.join(format!("queue.{}.json", id.trim()))).as_array().into_iter().flatten().map(entry).collect()
}
