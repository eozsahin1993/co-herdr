//! A pull request.

use super::ci::Checks;

/// A pull request, as gh lists it. Without GitHub, what git knows of a merge.
#[derive(Clone)]
pub struct Pull {
    pub number: Option<i64>,
    /// Its page, as GitHub gives it.
    pub url: String,
    pub title: String,
    pub branch: String,
    /// From a fork, whose branches can have the same names.
    pub fork: bool,
    pub draft: bool,
    pub review: String,
    /// When, as GitHub or git writes it.
    pub merged_at: String,
    /// The same of its end, merged or not. "" if it's open.
    pub closed_at: String,
    /// The commit that it was merged as, or "".
    pub merged_as: String,
    /// The branch that it goes into.
    pub into: String,
    /// Its last commit.
    pub head: String,
    pub checks: Checks,
}

/// What it says, for whoever reviews it.
pub struct Words {
    pub number: i64,
    pub title: String,
    pub body: String,
    pub is_draft: bool,
}

/// One of its checks, as people read them.
pub struct Outcome {
    pub name: String,
    /// As GitHub has it, or "" if it isn't finished.
    pub end: String,
}

impl Pull {
    /// The one of that branch.
    pub fn of<'a>(branch: &str, pulls: &'a [Pull]) -> Option<&'a Pull> {
        pulls.iter().find(|pull| !branch.is_empty() && pull.branch == branch && !pull.fork)
    }
}
