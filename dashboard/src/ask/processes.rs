//! The processes on this computer: which one has started which.

use super::{herdr, run, set};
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
