//! `heel waiting`: the topics that wait for another one or for a place, and what of them can go on. What the states mean and what is
//! kept of them is at the top of the heel-watch skill's waiting.sh, which runs it.

mod data;
pub mod logic;
pub mod view;

use crate::ask::Result;
use crate::print;
use crate::queue;
use crate::repo::Repo;
use crate::time::now;
use logic::{Call, Stands, Wait};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    let done = match logic::call(words) {
        None => {
            eprintln!("{}", view::USAGE);
            exit(2)
        }
        Some(Call::Next) => waiting(false, &mut print),
        Some(Call::All) => waiting(true, &mut print),
        Some(Call::Facts) => facts().map(|all| all.iter().for_each(|wait| print(&view::fact(wait)))).map_err(said),
        Some(Call::Of(branch)) => {
            print(stands(branch).as_ref().map_or(view::DEFAULT, view::word));
            Ok(())
        }
    };
    let Err(why) = done else { exit(0) };
    eprintln!("{why}");
    exit(1)
}

fn said(failed: impl std::fmt::Display) -> String {
    format!("waiting.sh: {failed}")
}

/// Each topic that waits for another one, and how that stands. Changes nothing.
pub fn facts() -> Result<Vec<Wait>> {
    data::Repo::default().waits()
}

/// How a branch stands that a topic is to wait for. None: it's the default one, which is never merged.
pub fn stands(branch: &str) -> Option<Stands> {
    let repo = data::Repo::default();
    (repo.default_branch() != Some(branch)).then(|| repo.stands(branch, branch, now()))
}

/// The same as `facts`, and git keeps what is new of them.
pub fn keep() -> Result<Vec<Wait>> {
    let all = facts()?;
    all.iter().try_for_each(data::keep)?;
    Ok(all)
}

/// Says what can go on or start, or with `all` also what can't. Why not all of it, if it fails.
pub fn waiting(all: bool, say: &mut dyn FnMut(&str)) -> std::result::Result<(), String> {
    keep().map_err(said)?.iter().filter_map(|wait| view::line(wait, all)).for_each(|line| say(&line));
    let queued = Repo::here().map_err(|failed| failed.to_string()).and_then(|repo| queue::list(&repo, !all));
    queued.map_err(|why| format!("queue.sh: {why}"))?.iter().for_each(|line| say(line));
    Ok(())
}

#[cfg(test)]
mod tests;
