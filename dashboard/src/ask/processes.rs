//! The processes on this computer: which one has started which.

use super::{herdr, run, set};
use crate::time::now;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// That of the agent that has this program run. Claude Code names it. For any other, it's the one right below its pane's shell.
pub fn agent() -> Option<i64> {
    claude().or_else(|| below(herdr::front(&herdr::pane()?)?["shell_pid"].as_i64()?, std::process::id().into()))
}

/// The Claude Code that has this program run.
pub fn claude() -> Option<i64> {
    set("CLAUDE_PID")?.parse().ok().filter(|process| *process > 0)
}

/// Of that process and those that it was started by, the one that the shell has started.
fn below(shell: i64, process: i64) -> Option<i64> {
    let all = parents()?;
    let above = |of: &i64| all.iter().find(|(process, _)| process == of).map(|(_, parent)| *parent).filter(|above| *above > 1);
    // As many steps as there are processes: the list isn't made in one moment, so it could lead round in a circle.
    std::iter::successors(Some(process), above).take(all.len()).find(|one| above(one) == Some(shell))
}

/// What each process on this computer was started with, a line for each. None if that can't be told.
pub fn commands() -> Option<String> {
    run("ps", &["-axww", "-o", "command="]).ok().filter(|all| !all.trim().is_empty())
}

/// Each process and its parent. Linux has them in files, and a small one has no ps.
pub fn parents() -> Option<Vec<(i64, i64)>> {
    let files = proc();
    if fs::read(files.join("self/status")).is_err() {
        let list = run("ps", &["-axo", "pid=,ppid="]).ok()?;
        return Some(list.lines().filter_map(|line| pair(line.split_whitespace())).collect());
    }
    let is_process = |name: &str| name.starts_with(|c: char| c.is_ascii_digit());
    let its = |entry: fs::DirEntry| {
        // One can end while this reads.
        let status = entry
            .file_name()
            .to_str()
            .filter(|name| is_process(name))
            .and_then(|_| fs::read(entry.path().join("status")).ok())?;
        let status = String::from_utf8_lossy(&status);
        let value = |name: &str| status.lines().find_map(|line| line.strip_prefix(name)).map(str::trim);
        pair([value("Pid:")?, value("PPid:")?].into_iter())
    };
    Some(fs::read_dir(files).ok()?.flatten().filter_map(its).collect())
}

fn pair<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<(i64, i64)> {
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

/// The shell's tests have one of their own.
fn proc() -> PathBuf {
    #[cfg(test)]
    if let Some(home) = crate::world::home() {
        return home.join("proc");
    }
    std::env::var_os("HEEL_PROC").filter(|folder| !folder.is_empty()).map_or_else(|| "/proc".into(), PathBuf::from)
}

/// What each of them was started with, in the order of letters. None if that can't be told, also of only one of them.
pub fn words_of(processes: &BTreeSet<i64>) -> Option<Vec<String>> {
    if processes.is_empty() {
        return Some(vec![]);
    }
    let which: Vec<String> = processes.iter().map(i64::to_string).collect();
    let list = run("ps", &["-ww", "-o", "args=", "-p", &which.join(",")]).ok()?;
    let mut all: Vec<String> = list.lines().map(|line| line.trim_end().to_owned()).collect();
    all.sort();
    (all.len() == processes.len()).then_some(all)
}

/// The process group of this program: it's in front in the pane where someone has typed the command that this is.
pub fn group() -> i64 {
    #[cfg(test)]
    if let Some(group) = crate::world::group() {
        return group;
    }
    // SAFETY: it only asks for a number, and never fails.
    unsafe { libc::getpgrp() }.into()
}

/// Whether that process has started within the last minute. None if that can't be told.
pub fn is_new(process: i64) -> Option<bool> {
    Some(age(process)? < 60)
}

/// Whether the one started within a minute after the other one. None if that can't be told.
pub fn came_with(one: i64, other: i64) -> Option<bool> {
    Some(age(other)?.saturating_sub(age(one)?) < 60)
}

/// When that process began. None if that can't be told.
pub fn began(process: i64) -> Option<f64> {
    Some(now() - age(process)? as f64)
}

/// Those processes, all that they have started, what those have started, and so on. Only themselves if that can't be told.
pub fn with_all_below(mut its: BTreeSet<i64>) -> BTreeSet<i64> {
    let all = parents().unwrap_or_default();
    loop {
        let is_new = |(one, parent): &&(i64, i64)| its.contains(parent) && !its.contains(one);
        let new: Vec<i64> = all.iter().filter(is_new).map(|(one, _)| *one).collect();
        if new.is_empty() {
            return its;
        }
        its.extend(new);
    }
}

/// For how many seconds that process has run.
fn age(process: i64) -> Option<u64> {
    seconds(&run("ps", &["-o", "etime=", "-p", &process.to_string()]).ok()?)
}

/// By what ps says, such as 00:42, 05:12 or 2-00:05:12.
fn seconds(age: &str) -> Option<u64> {
    let (days, time) = age.trim().rsplit_once('-').unwrap_or(("0", age.trim()));
    let time = time.split(':').try_fold(0, |sum: u64, part| Some(sum * 60 + part.parse::<u64>().ok()?))?;
    Some(days.parse::<u64>().ok()? * 86400 + time)
}

/// Whether that process is there, and one that this program may end.
pub fn is_there(process: i64) -> bool {
    tell(process, 0)
}

/// Asks that process to end, as closing its terminal does. False if it's gone, or can't be told.
pub fn end(process: i64) -> bool {
    tell(process, libc::SIGTERM)
}

fn tell(process: i64, signal: libc::c_int) -> bool {
    // 0 and all below it are whole groups, and 1 has started all others.
    let Some(process) = libc::pid_t::try_from(process).ok().filter(|process| *process > 1) else { return false };
    #[cfg(test)]
    if let Some(heard) = crate::world::hears(process, signal) {
        return heard;
    }
    // SAFETY: a signal to one process. 0 only asks whether it's there.
    unsafe { libc::kill(process, signal) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// With the real ps.
    #[test]
    fn what_each_was_started_with_is_known_as_long_as_all_are_there() {
        let mut all = ["61", "60", "61"].map(|seconds| Command::new("sleep").arg(seconds).spawn().unwrap());
        let which: BTreeSet<i64> = all.iter().map(|one| one.id().into()).collect();
        let words = words_of(&which);
        all.iter_mut().for_each(|one| one.kill().unwrap());
        all[0].wait().unwrap();
        let then = words_of(&which);
        all.iter_mut().for_each(|one| assert!(one.wait().is_ok()));
        assert_eq!(words, Some(["sleep 60", "sleep 61", "sleep 61"].map(str::to_owned).to_vec()));
        assert_eq!((then, words_of(&BTreeSet::new())), (None, Some(vec![])));
    }

    /// With the real ps.
    #[test]
    fn a_process_that_has_just_started_is_new() {
        let mut one = Command::new("sleep").arg("60").spawn().unwrap();
        assert_eq!(is_new(one.id().into()), Some(true));
        one.kill().unwrap();
        one.wait().unwrap();
        assert_eq!(is_new(one.id().into()), None);
        for (age, its) in [
            ("   00:00\n", Some(0)),
            ("00:59", Some(59)),
            ("01:00", Some(60)),
            ("90:00", Some(5400)),
            ("02:00:01", Some(7201)),
            ("3-00:01:01", Some(259_261)),
            ("", None),
            ("ELAPSED", None),
        ] {
            assert_eq!(seconds(age), its, "{age}");
        }
    }

    /// With the real ps.
    #[test]
    fn what_came_with_another_one_is_known() {
        let mut one = Command::new("sleep").arg("60").spawn().unwrap();
        let (new, me) = (i64::from(one.id()), i64::from(std::process::id()));
        assert_eq!(came_with(new, new), Some(true));
        one.kill().unwrap();
        one.wait().unwrap();
        assert_eq!((came_with(new, me), came_with(me, new)), (None, None));
    }
}
