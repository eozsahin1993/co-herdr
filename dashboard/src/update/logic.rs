//! What an update goes to, and whether it may.

use serde_json::Value;

/// What a clone follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    Releases,
    Main,
}

/// The flag that says so, if there is one. It fails with what is wrong.
pub fn call<'a>(words: &[&'a str]) -> Result<Option<Follow>, Wrong<'a>> {
    let follow = match words.first() {
        None | Some(&"") => None,
        Some(&"--release") => Some(Follow::Releases),
        Some(&"--main") => Some(Follow::Main),
        Some(other) => return Err(Wrong::Word(other)),
    };
    match words.get(1) {
        Some(more) => Err(Wrong::More(more)),
        None => Ok(follow),
    }
}

#[derive(Debug, PartialEq)]
pub enum Wrong<'a> {
    Word(&'a str),
    More(&'a str),
}

/// What it follows by what it has checked out: a branch, or exactly a version. None for anything else.
pub fn follows(branch: Option<&str>, is_at_version: bool) -> Option<Follow> {
    match branch {
        Some("main") => Some(Follow::Main),
        None if is_at_version => Some(Follow::Releases),
        _ => None,
    }
}

/// How it went with the program of a version that the clone isn't at yet.
#[derive(Clone, Debug, PartialEq)]
pub enum Got {
    /// It's in the clone, or that version goes without.
    It,
    /// It isn't published yet. What was said of that.
    NotYet(String),
    /// It can't be had, for that reason.
    Cant(String),
}

/// What fetch.sh says by its status. A machine that never gets a ready-made one doesn't wait for it.
pub fn got(status: Option<i32>, said: &str) -> Got {
    match status {
        Some(0 | 3) => Got::It,
        Some(4) => Got::NotYet(of_missing(said)),
        _ => Got::Cant(of_missing(said)),
    }
}

/// The line with the reason, or all of it if there is none.
fn of_missing(said: &str) -> String {
    let lines: Vec<&str> = said.lines().filter(|line| line.starts_with("missing")).collect();
    if lines.is_empty() {
        said.trim_end().to_owned()
    } else {
        lines.join("\n")
    }
}

/// A commit of main, and what tells its program from others: with the same it has the same, or none either. None if that can't be told.
pub type Commit = (String, Option<String>);

/// The first of those that has its program, the newest first. In the minutes after a merge that is one before the last. `else_here`: the
/// commit to stay at if none has one, where it may. `gets` gets the program of a commit.
pub fn newest_ready(commits: &[Commit], else_here: Option<&str>, mut gets: impl FnMut(&str) -> Got) -> Result<String, Got> {
    let mut asked: Vec<&str> = vec![];
    let mut why = None;
    for (commit, sources) in commits {
        if let Some(sources) = sources {
            if asked.contains(&sources.as_str()) {
                continue;
            }
            asked.push(sources);
        }
        match gets(commit) {
            Got::It => return Ok(commit.clone()),
            Got::NotYet(said) => why = why.or(Some(said)),
            cant @ Got::Cant(_) => return Err(cant),
        }
    }
    else_here.map(str::to_owned).ok_or(Got::NotYet(why.unwrap_or_default()))
}

/// How it stands at GitHub with programs that aren't published yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Builds {
    /// It works at one.
    Runs,
    Failed,
    /// It does nothing.
    None,
}

/// That of those commits, by GitHub's list of what it ran. None if that isn't one.
pub fn builds(runs: &Value, commits: &[String]) -> Option<Builds> {
    let runs = runs["workflow_runs"].as_array()?;
    let is_ours = |run: &&Value| run["head_sha"].as_str().is_some_and(|its| commits.iter().any(|commit| commit == its));
    let ours: Vec<&Value> = runs.iter().filter(is_ours).collect();
    let failed = |run: &&Value| !matches!(run["conclusion"].as_str(), Some("success" | "skipped"));
    Some(if ours.iter().any(|run| run["status"] != "completed") {
        Builds::Runs
    } else if ours.iter().any(failed) {
        Builds::Failed
    } else {
        Builds::None
    })
}

/// Whether a line of install.sh is worth showing after an update: not what is right already.
pub fn is_news(line: &str) -> bool {
    !line.starts_with("ok  ")
}
