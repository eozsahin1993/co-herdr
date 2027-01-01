//! `heel quiet`, for the heel-watch skill's quiet.sh.
//!
//! List the leads of the repo you run it in, for when a wait on one may have
//! been lost: at a start, a restart or a compaction. Each line: what to do, the
//! lead, its herdr status, its open pull request, if any, and whether it's held or
//! the user reviews it, in their words (topic.sh), or wrote to its lead since the coordinator did. Such a topic is listed
//! even when its lead is gone.
//! One that has handed over (handover.sh) says as what.
//!     read  its turn is over, or it's blocked, or herdr can't tell: read it, with wait-agent.sh <lead> --now
//!     wait  it's working, or a background job of its own is: wait for it again
//! Below them, what waits for another topic or for a place, and what of that can go on: see waiting.sh.
//! Coordinators and the general session are left out, and so are a lead's workers:
//! they are its own to watch. Without a live lead, all in its worktree are listed.
//!
//!     quiet.sh

pub mod data;
mod logic;
mod view;

use crate::ask::Result;
use crate::{print, waiting};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    if !words.is_empty() {
        eprintln!("usage: quiet.sh");
        exit(2)
    }
    let failed = match lines() {
        Ok(lines) => {
            lines.iter().for_each(|line| print(line));
            // What waits for another topic or for a place comes below them.
            waiting::run(&["--all"])
        }
        Err(failed) => failed,
    };
    eprintln!("quiet.sh: {failed}");
    exit(failed.status())
}

pub fn lines() -> Result<Vec<String>> {
    let seen = data::look()?;
    Ok(logic::rows(&seen).iter().map(view::line).collect())
}

#[cfg(test)]
mod tests;
