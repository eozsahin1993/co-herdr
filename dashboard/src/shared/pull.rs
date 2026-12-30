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
    pub review: String,
    /// When, as GitHub or git writes it.
    pub merged_at: String,
    /// Its last commit.
    pub head: String,
    pub checks: Checks,
}

impl Pull {
    /// The one of that branch.
    pub fn of<'a>(branch: &str, pulls: &'a [Pull]) -> Option<&'a Pull> {
        pulls.iter().find(|pull| !branch.is_empty() && pull.branch == branch && !pull.fork)
    }
}
