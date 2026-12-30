//! The reviews that run, a file for each: `<process>-<number>.json`, with the process of the agent that has it done, or 0. The type is
//! in shared/review.rs. And `<process>.<number>.late`: what its hook was told while this program wasn't there. hook.sh keeps that.

use super::{Failed, Result, Why};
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
fn all() -> Vec<String> {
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

pub fn end(id: &str) {
    let _ = fs::remove_file(file(id));
}

/// What the hook of the agent with that process was told, as Claude Code gave it, while this program wasn't there.
pub struct Late {
    pub process: i64,
    number: u32,
    pub text: String,
}

/// All of those, of each agent the oldest first.
pub fn late() -> Vec<Late> {
    let read = |file: fs::DirEntry| {
        let name = file.file_name().to_str()?.strip_suffix(".late")?.to_owned();
        let (process, number) = name.split_once('.')?;
        let (process, number) = (process.parse().ok()?, number.parse().ok()?);
        Some(Late { process, number, text: String::from_utf8_lossy(&fs::read(file.path()).ok()?).into_owned() })
    };
    let mut all: Vec<_> = fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(read).collect();
    all.sort_unstable_by_key(|late| (late.process, late.number));
    all
}

/// It was taken. Two can take the same one: the second time it does nothing.
pub fn drop_late(late: &Late) {
    let _ = fs::remove_file(folder().join(format!("{}.{}.late", late.process, late.number)));
}

/// Those of agents that were killed go. Of one whose process isn't known, nobody can tell.
pub fn clear() {
    let is_gone = |id: &str| {
        let process = id.split('-').next().and_then(|process| process.parse::<libc::pid_t>().ok()).unwrap_or(-1);
        // SAFETY: signal 0 only asks whether there is such a process, and only one is asked for.
        process != 0 && (process < 0 || unsafe { libc::kill(process, 0) } != 0)
    };
    all().iter().filter(|id| is_gone(id)).for_each(|id| end(id));
}
