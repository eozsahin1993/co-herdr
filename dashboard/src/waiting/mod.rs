//! `heel waiting`, for the heel-watch skill's waiting.sh.
//!
//! The topics that stand still on purpose, and what of them can go on now: those that wait until another topic is
//! merged (topic.sh <branch> waits <other>), and those queued because of the limit Busy at once (the heel-kickoff
//! skill's queue.sh). Each line: what to do, the topic, and why.
//!     go     what it waited for is merged: have its lead go on
//!     ask    what it waits for won't be merged any more, as it was closed or is gone: ask the user
//!     start  a queued one that there's a place for: start its lead
//!     still, queue   nothing to do yet. Only with --all
//! It asks GitHub, git and herdr each time, so nobody has to remember that a wait is over.
//!
//!     waiting.sh              what can go on; nothing if nothing can
//!     waiting.sh --all        the others too
//!     waiting.sh --facts      for the report: a line for each that waits, "<branch> <other> <state>", with tabs. Changes nothing
//!     waiting.sh --of <branch>   the state of one that a topic is to wait for
//!
//! The states: open, merged, closed (its pull request was, without a merge), gone (so is its branch), unknown (GitHub can't
//! be read), and over: it's merged, and the one that waited has that commit. --of also knows default: that branch is never merged.
//!
//! What waits for what is in git's config, as branch.<branch>.coordWaits (the other's name), coordWaitsAt (since when) and,
//! once that is known, coordWaitsDone (the commit that has the other's work). Only topic.sh and this write it. The other has
//! its own name as branch.<other>.coordName: git takes that along when the branch is renamed. All goes with the branch.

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
