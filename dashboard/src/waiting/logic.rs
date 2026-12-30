//! Which topics wait for another one, and how that one stands by its pull requests.

use crate::shared::pull::Pull;
use crate::time::parse;

#[derive(Debug, PartialEq)]
pub enum Call<'a> {
    /// What can go on, or start.
    Next,
    /// The others too.
    All,
    /// For the report.
    Facts,
    /// How that branch stands, which a topic is to wait for.
    Of(&'a str),
}

pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    Some(match *words {
        [] | [""] => Call::Next,
        ["--all"] => Call::All,
        ["--facts"] => Call::Facts,
        ["--of", branch] => Call::Of(branch),
        _ => return None,
    })
}

/// How a branch stands that a topic waits for.
#[derive(Clone, Debug, PartialEq)]
pub enum Stands {
    Open,
    /// With the commit that has its work.
    Merged(String),
    /// Its pull request was closed without a merge.
    Closed,
    /// So is its branch.
    Gone,
    /// GitHub can't be read.
    Unknown,
    /// It's merged, and the one that waited has that commit.
    Over,
}

/// A topic that waits.
#[derive(Debug, PartialEq)]
pub struct Wait {
    pub branch: String,
    /// What the other one had been called when that began, and what it's called now.
    pub name: String,
    pub other: String,
    pub stands: Stands,
    /// Whether that it's merged is known from an earlier look.
    pub was_known: bool,
}

/// What the branch is called now that had that name when something began to wait for it. `named`: each branch that something waits or
/// waited for, with the name that it had then. git takes that along when the branch is renamed.
pub fn name_now<'a>(name: &'a str, named: &[(&'a str, &str)], is_here: impl Fn(&str) -> bool) -> &'a str {
    let its = || named.iter().filter(|(_, had)| *had == name).map(|(branch, _)| *branch);
    if its().any(|branch| branch == name) {
        return name;
    }
    its().filter(|branch| is_here(branch)).last().unwrap_or(name)
}

/// What the pull requests of a branch say of it.
#[derive(Debug, PartialEq)]
pub enum Said {
    Nothing,
    Open,
    Closed,
    Merged(Merge),
}

#[derive(Debug, PartialEq)]
pub struct Merge {
    pub commit: String,
    pub at: f64,
    /// The branch that it went into.
    pub into: String,
}

/// By all of that name. It can be used again: so one that ended before `since` counts only if it was about the branch as it is here,
/// which `is_same` knows by its last commit and when it ended. Then nothing more comes of that.
pub fn said(pulls: Vec<Pull>, since: f64, is_same: impl Fn(&str, f64) -> bool) -> Said {
    let pulls: Vec<Pull> = pulls.into_iter().filter(|pull| !pull.fork).collect();
    let counts = |pull: &Pull, end: &str| {
        let at = parse(end).unwrap_or_default();
        at >= since || is_same(&pull.head, at)
    };
    let merged = pulls.iter().filter(|pull| !pull.merged_at.is_empty() && counts(pull, &pull.merged_at));
    if let Some(last) = merged.max_by(|one, other| one.merged_at.cmp(&other.merged_at)) {
        let commit = if last.merged_as.is_empty() { &last.head } else { &last.merged_as };
        let at = parse(&last.merged_at).unwrap_or_default();
        return Said::Merged(Merge { commit: commit.clone(), at, into: last.into.clone() });
    }
    if pulls.iter().any(|pull| pull.merged_at.is_empty() && pull.closed_at.is_empty()) {
        return Said::Open;
    }
    if pulls.iter().any(|pull| pull.merged_at.is_empty() && counts(pull, &pull.closed_at)) {
        return Said::Closed;
    }
    Said::Nothing
}
