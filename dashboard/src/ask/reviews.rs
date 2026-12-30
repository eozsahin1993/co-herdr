//! The reviews that run, a file for each: `<process>-<number>.json`, with the process of the agent that has it done, or 0. The type is
//! in shared/review.rs.

use super::git::At;
use super::{lock, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::review::{Kind, Review};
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

/// The review of a session that ends. A verdict that has just come stays, for the next look.
pub fn end(id: &str) {
    let _ = alone(|| {
        if read(id).is_none_or(|review| review.said.is_none()) {
            remove(id)
        }
    });
}

fn remove(id: &str) {
    let _ = fs::remove_file(file(id));
}

/// Its verdict is no matter any more, as git has it or another one counts. Of a final check the file stays for a later no, as long as its
/// commit is the one that git has. To be called under `alone`.
pub fn put_away(id: &str, review: &Review) {
    let told = Review { ended: true, told: true, said: None, said_at: None, ..review.clone() };
    if review.kind != Some(Kind::Check) || At(review.repo()).is_gone() || write(id, &told).is_err() {
        remove(id);
    }
}

/// Those of agents that were killed go. Of one whose process isn't known, nobody can tell. And one with a verdict waits until git has
/// that: it can be a no to a commit that passed before. But not for a repository that is gone.
/// Nor does one that is told, once its commit is no matter to git any more.
pub fn clear() {
    let is_gone = |id: &str| {
        let process = id.split('-').next().and_then(|process| process.parse::<libc::pid_t>().ok()).unwrap_or(-1);
        // SAFETY: signal 0 only asks whether there is such a process, and only one is asked for.
        process != 0 && (process < 0 || unsafe { libc::kill(process, 0) } != 0)
    };
    let waits = |id: &str| read(id).is_some_and(|review| review.said.is_some() && !At(review.repo()).is_gone());
    let is_other = |review: &Review, name| {
        let mark = At(review.repo()).surely_mark(review.branch.as_deref().unwrap_or_default(), name);
        mark.is_ok_and(|mark| mark != review.commit)
    };
    let is_old = |id: &str| {
        let told = read(id).filter(|review| review.told);
        told.is_some_and(|review| ["coordChecked", "coordSentBack"].iter().all(|name| is_other(&review, name)))
    };
    let over: Vec<_> = all().into_iter().filter(|id| is_gone(id) || is_old(id)).collect();
    let _ = alone(|| over.iter().filter(|id| !waits(id)).for_each(|id| remove(id)));
}
