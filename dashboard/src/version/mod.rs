//! Which version of Heel a clone is at, and which one is the latest. A clone follows one of two things, and which one shows in what it
//! has checked out:
//!
//!     the releases   a version's tag, such as v0.1.0, with no branch
//!     main           the branch main, for work on Heel itself
//!
//! `heel --version` and `heel update` still go by bin/version.sh, which says the same: tests/test-version.sh holds both to it.

pub mod data;
pub mod logic;
pub mod view;

/// What `heel --version` says of that clone.
pub fn of(clone: &str) -> String {
    data::look(clone).map_or_else(|| view::unknown(clone), |at| view::version(&at))
}

#[cfg(test)]
mod tests;
