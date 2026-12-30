//! `heel quiet`: the leads of the repository it's run in, each to read or to wait for. What it's for and what it prints is at the
//! top of the heel-watch skill's quiet.sh, which runs it.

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
