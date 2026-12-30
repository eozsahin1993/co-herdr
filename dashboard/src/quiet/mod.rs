//! `heel quiet`: the leads of the repository it's run in, each to read or to wait for. What it's for and what it prints is at the
//! top of the heel-watch skill's quiet.sh, which runs it.

mod data;
mod logic;
mod view;

use crate::ask::{self, Result};
use crate::{clone, fail, print};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    if !words.is_empty() {
        eprintln!("usage: quiet.sh");
        exit(2)
    }
    match lines() {
        Ok(lines) => lines.iter().for_each(|line| print(line)),
        Err(failed) => fail(&format!("quiet.sh: {failed}")),
    }
    // What waits for another topic or for a place comes below them.
    let waiting = clone().join("skills/heel-watch/waiting.sh");
    fail(&format!("quiet.sh: {}", ask::go_on_as(&waiting.to_string_lossy(), &["--all"])))
}

pub fn lines() -> Result<Vec<String>> {
    let seen = data::look()?;
    Ok(logic::rows(&seen).iter().map(view::line).collect())
}

#[cfg(test)]
mod tests;
