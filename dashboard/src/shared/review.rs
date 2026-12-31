//! A review that runs, as it is in a file of its own: ask/reviews.rs reads and writes those. What stays of it is in git's settings.

use super::kept::{object, words};

words! {
    pub enum Kind {
        /// By a lead's reviewer, of what is here.
        Diff = "diff",
        /// The coordinator's final check, of what is pushed.
        Check = "check",
    }
}

words! {
    pub enum Verdict {
        Ok = "ok",
        Fix = "fix",
    }
}

object! {
    pub struct Review {
        pub kind: Option<Kind>,
        /// The repository's git folder.
        pub repo: Option<String>,
        pub branch: Option<String>,
        pub commit: Option<String>,
        /// The lead's pane, which has the label, or "".
        pub pane: Option<String>,
        /// The pane of whoever began it, or "".
        pub by: Option<String>,
        /// When that was, in milliseconds since 1970.
        pub at: Option<f64>,
        /// It's over without a verdict, but its reviewer may still go on and give one.
        pub ended: bool,
        /// Its reviewer was asked for a verdict and gave none, and whoever began it has yet to be told that.
        pub unsaid: bool,
        /// Its verdict, until git has it.
        pub said: Option<Verdict>,
        /// When it gave that, as `at`.
        pub said_at: Option<f64>,
        /// Git has had its verdict. Its reviewer can still take that back with a no, for which they needn't read the change again.
        pub told: bool,
    }
}

impl Review {
    /// Whether the other one is of the same commit, and of the same kind.
    pub fn is_like(&self, other: &Review) -> bool {
        let about = |of: &Self| (of.kind.clone(), of.repo.clone(), of.branch.clone(), of.commit.clone());
        about(self) == about(other)
    }

    /// The git folder that it's about, or "".
    pub fn repo(&self) -> &str {
        self.repo.as_deref().unwrap_or_default()
    }

    /// Whether a worker does it, in that pane. A lead or a coordinator is never the reviewer itself.
    pub fn is_by_worker(&self, pane: Option<&str>) -> bool {
        let by = self.by.as_deref().filter(|by| !by.is_empty() && Some(*by) != self.pane.as_deref());
        self.kind == Some(Kind::Diff) && by.is_some() && by == pane
    }
}
