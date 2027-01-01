//! `heel queue`, for the heel-kickoff skill's queue.sh.
//!
//! The topics that wait for a place, as the project's limit on leads and workers at once (Busy at once) is reached:
//! the whole brief of each and how to start it, in the order they came. start-lead.sh puts them here by itself, and
//! takes one off once its lead has the brief. The report shows them as queued.
//!
//!     queue.sh                   each of them: whether it can start now, or what it waits for
//!     queue.sh --next            only those that can start now
//!     queue.sh brief <branch>    its brief
//!     queue.sh first <branch>    it goes before the others: the user wants it first
//!     queue.sh drop <branch>     the user doesn't want it any more
//!
//! They are in one file per repository, on this computer alone: two that share their settings would start a topic twice.
//! Which file it is, the repository says itself, as coord.queue in its git config: another one can be in a folder of the
//! same name, and a folder can be renamed.

pub mod data;
pub mod logic;
mod view;

use crate::ask::queue;
use crate::print;
use crate::repo::Repo;
use crate::shared::queue::Entry;
use logic::Todo;
use std::process::exit;

/// Why not is said in one line.
type Said<T> = Result<T, String>;

pub fn run(words: &[&str]) -> ! {
    let repo = Repo::here().unwrap_or_else(|failed| {
        eprintln!("queue.sh: {failed}");
        exit(failed.status())
    });
    // Once one goes first or is gone, another one can have the place.
    let changed = |line: Said<String>| {
        print(&line?);
        list(&repo, true)
    };
    let done = match words {
        [] => list(&repo, false),
        ["--next"] => list(&repo, true),
        ["brief", branch] => brief(branch).map(|brief| vec![brief]),
        ["first", branch] => changed(first(branch)),
        ["drop", branch] => changed(drop(branch)),
        _ => {
            eprintln!("{}", view::USAGE);
            exit(2)
        }
    };
    let lines = done.unwrap_or_else(|failed| {
        eprintln!("queue.sh: {failed}");
        exit(1)
    });
    lines.iter().for_each(|line| print(line));
    exit(0)
}

/// Each with whether it can start now, or what it waits for. With `next`, only those that can.
pub fn list(repo: &Repo, next: bool) -> Said<Vec<String>> {
    if !data::is_there() {
        return Ok(vec![]);
    }
    if let Err(failed) = data::tidy(repo) {
        eprintln!("queue.sh: {failed}"); // it's shown all the same
    }
    let seen = data::look(repo)?;
    let rows =
        logic::rows(&seen, |entry| repo.has_worktree(&entry.name())).into_iter().filter(|row| !next || row.todo == Todo::Start);
    Ok(rows.map(|row| view::line(&row)).collect())
}

/// The one of that branch.
fn found(branch: &str) -> Said<Entry> {
    let all = queue::read().map_err(|failed| failed.to_string())?;
    all.into_iter().find(|entry| entry.is(branch)).ok_or_else(|| view::isnt_queued(branch))
}

pub fn brief(branch: &str) -> Said<String> {
    found(branch)?.brief().map(str::to_owned).ok_or_else(|| view::has_no_brief(branch))
}

fn first(branch: &str) -> Said<String> {
    found(branch)?;
    queue::change(|all| all.sort_by_key(|entry| !entry.is(branch))).map_err(|failed| failed.to_string())?;
    Ok(view::goes_first(branch))
}

fn drop(branch: &str) -> Said<String> {
    found(branch)?;
    queue::change(|all| all.retain(|entry| !entry.is(branch))).map_err(|failed| failed.to_string())?;
    Ok(view::is_dropped(branch))
}

#[cfg(test)]
mod tests;
