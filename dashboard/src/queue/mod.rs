//! `heel queue`: the topics that wait for a place. What it does with which words is at the top of the heel-kickoff skill's queue.sh,
//! which runs it.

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
