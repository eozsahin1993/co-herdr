//! What it asks, and what it writes down: the brief, the queue, the worktree and its setup.

use super::logic::{is_full, keep, Full, Topic};
use crate::ask::{self, git, herdr, lock, queue, turns, Result, Why};
use crate::queue::data::{starting, tidy_up};
use crate::queue::logic::who_is_busy;
use crate::repo::Repo;
use crate::shared::queue::Entry;
use crate::time::now;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// The text in that file, as a shell reads it: without the line ends after it. A lead can only be given UTF-8.
pub fn brief(file: &str) -> io::Result<String> {
    let text = String::from_utf8(fs::read(file)?).map_err(|error| {
        let at = error.as_bytes()[..error.utf8_error().valid_up_to()].iter().filter(|c| **c == b'\n').count() + 1;
        io::Error::new(io::ErrorKind::InvalidData, format!("line {at} isn't UTF-8"))
    })?;
    Ok(text.replace('\0', "").trim_end_matches('\n').to_owned())
}

/// What the queue has kept of it.
pub fn queued(branch: &str) -> Result<Option<Entry>> {
    Ok(queue::read()?.into_iter().find(|entry| entry.is(branch)))
}

pub fn is_there(path: &str) -> bool {
    Path::new(path).exists()
}

pub fn is_folder(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// Whether both are the same folder, however they are written.
pub fn is_same(one: &str, other: &str) -> bool {
    fs::canonicalize(one).ok().zip(fs::canonicalize(other).ok()).is_some_and(|(one, other)| one == other)
}

/// Which conversation was that lead's, as its hooks wrote it down.
pub fn talk(name: &str, path: &str) -> Option<String> {
    turns::session(&turns::file(name, path))
}

/// What becomes of a topic that is to start.
#[derive(Debug, PartialEq)]
pub enum Place {
    /// It has one, and the queue has it as being started by this process.
    Taken,
    /// There is none for it, and it's queued.
    Queued(Full),
    /// The same, but it can't be queued either: a commit on its branch is what tells one that runs already.
    HasBranch(Full),
    /// Another process has come first.
    Starting,
    IsThere,
}

pub struct Wants<'a> {
    pub branch: &'a str,
    pub path: &'a str,
    pub topic: &'a Topic,
    /// How many may be busy at once.
    pub max: Option<usize>,
    /// Whether it was queued before.
    pub was_queued: bool,
    /// The worktree that this runs in. A coordinator's own doesn't count.
    pub here: &'a str,
    /// This process, as the lock knows it. The queue names it as the one that starts the topic, and that is how it's found again.
    pub me: &'a str,
}

/// Takes a place for it, if there is one that no other is queued for longer. Of several starts at once, only as many find one as there
/// are.
pub fn take_place(repo: &Repo, wants: &Wants) -> Result<Place> {
    queue::change_or_begin(|all| {
        tidy_up(repo, all);
        // Another start of the same topic can have come first since it was looked for.
        match all.iter().find(|entry| entry.is(wants.branch)) {
            Some(entry) if entry.by.as_deref().is_some_and(lock::runs) => return Ok(Place::Starting),
            None if is_there(wants.path) => return Ok(Place::IsThere),
            _ => {}
        }
        let full = wants.max.map(|max| full(repo, all, wants, max)).transpose()?.flatten();
        Ok(match full {
            Some(full) if !wants.was_queued && git::has(wants.branch) => Place::HasBranch(full),
            full => {
                let by = full.is_none().then(|| wants.me.to_owned());
                keep(all, wants.branch, wants.topic, by, now());
                full.map_or(Place::Taken, Place::Queued)
            }
        })
    })?
}

fn full(repo: &Repo, all: &[Entry], wants: &Wants, max: usize) -> Result<Option<Full>> {
    let mut spaces = herdr::spaces()?;
    spaces.retain(|space| space.path.as_deref() != Some(wants.here));
    let (agents, starting) = (repo.of_its(&spaces, herdr::agents()?), starting(all));
    Ok(is_full(all, wants.branch, &who_is_busy(&agents, &starting), max))
}

/// Whether that is the entry of this very start, and not another one's by now.
fn is_ours(entry: &Entry, branch: &str, me: &str) -> bool {
    entry.is(branch) && entry.by.as_deref() == Some(me)
}

/// Notes that its lead was given the brief.
pub fn note_sent(branch: &str, me: &str) -> Result<()> {
    queue::change(|all| all.iter_mut().filter(|entry| is_ours(entry, branch, me)).for_each(|entry| entry.sent = true))
}

/// It waits for nothing any more.
pub fn leave_queue(branch: &str, me: &str) -> Result<()> {
    queue::change(|all| all.retain(|entry| !is_ours(entry, branch, me)))
}

/// Has the project's own command run in a new worktree. What it prints can be thousands of lines, so that goes to a file, which is gone
/// again if it works. If it fails, that file, and the last of it, or why it didn't even begin.
pub fn set_up(repo: &Repo, name: &str, path: &str, command: &str) -> std::result::Result<(), (PathBuf, String)> {
    let state = crate::state();
    let log = state.join(format!("{}.{name}.setup.log", repo.name));
    let _ = fs::create_dir_all(state);
    match ask::printed_to(&log, path, "bash", &["-c", command]) {
        Ok(()) => {
            let _ = fs::remove_file(&log);
            Ok(())
        }
        Err(failed) => {
            let text = fs::read(&log).unwrap_or_default();
            let text = String::from_utf8_lossy(&text);
            let lines: Vec<&str> = text.lines().collect();
            let last = lines[lines.len().saturating_sub(15)..].join("\n");
            Err((log, if matches!(failed.why, Why::Ended(..)) { last } else { failed.to_string() }))
        }
    }
}

/// How long to wait until a lead is at work, in milliseconds.
pub fn patience(name: &str, usual: &str) -> String {
    env::var(name).ok().filter(|set| !set.is_empty()).unwrap_or_else(|| usual.to_owned())
}
