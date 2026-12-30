//! The reviews that run, a file for each: `<process>-<number>.json`, with the process of the agent that has it done, or 0. The type is
//! in shared/review.rs.

use super::git::At;
use super::{lock, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::review::Review;
use crate::system::{load, save};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::{fs, io};

fn folder() -> PathBuf {
    crate::state().join("reviews")
}

fn file(id: &str) -> PathBuf {
    folder().join(format!("{id}.json"))
}

fn failed(error: io::Error) -> Failed {
    Failed::new(folder().to_string_lossy(), Why::Broken(error.to_string()))
}

/// The ids of all that run.
pub fn all() -> Vec<String> {
    let files = fs::read_dir(folder()).into_iter().flatten().flatten();
    let mut all: Vec<_> = files.filter_map(|file| file.file_name().to_str()?.strip_suffix(".json").map(str::to_owned)).collect();
    all.sort_unstable();
    all
}

/// The ids of those that the agent with that process has done.
pub fn of(process: i64) -> Vec<String> {
    let begin = format!("{process}-");
    all().into_iter().filter(|id| id.starts_with(&begin)).collect()
}

/// None if there is none, or it can't be read.
pub fn read(id: &str) -> Option<Review> {
    Review::read(&load(&file(id)))
}

/// What is in such a file by now is changed only under this, and the file goes only under this. Else a verdict that has just come could go
/// with the one before it, or have an older one written over it. Nothing that takes long belongs in here.
pub fn alone<T>(work: impl FnOnce() -> T) -> Result<T> {
    lock::locked("review-file", work)
}

pub fn write(id: &str, review: &Review) -> Result<()> {
    save(&file(id), &review.written()).map_err(failed)
}

/// Writes down a new one. Its id is what its reviewer, and then the agent's hook, know it by.
pub fn begin(process: Option<i64>, review: &Review) -> Result<String> {
    fs::create_dir_all(folder()).map_err(failed)?;
    let id = format!("{}-{}", process.unwrap_or_default(), RandomState::new().hash_one(()) % 1_000_000_000);
    write(&id, review)?;
    Ok(id)
}

/// Its file goes, if that is so of what is in it by now. Else that is left, and told.
pub fn end(id: &str, is_over: impl Fn(&Review) -> bool) -> Result<Option<Review>> {
    alone(|| {
        let left = read(id).filter(|review| !is_over(review));
        if left.is_none() {
            remove(id);
        }
        left
    })
}

/// To be called under `alone`.
pub fn remove(id: &str) {
    let _ = fs::remove_file(file(id));
}

/// Those of agents that were killed go. Of one whose process isn't known, nobody can tell. And one with a verdict waits until git has
/// that: it can be a no to a commit that passed before. But not for a repository that is gone.
pub fn clear() {
    let is_gone = |id: &str| {
        let process = id.split('-').next().and_then(|process| process.parse::<libc::pid_t>().ok()).unwrap_or(-1);
        // SAFETY: signal 0 only asks whether there is such a process, and only one is asked for.
        process != 0 && (process < 0 || unsafe { libc::kill(process, 0) } != 0)
    };
    let waits = |id: &str| read(id).is_some_and(|review| review.said.is_some() && !At(review.repo()).is_gone());
    let _ = alone(|| all().iter().filter(|id| is_gone(id) && !waits(id)).for_each(|id| remove(id)));
}
