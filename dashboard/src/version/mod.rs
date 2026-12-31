//! Which version of Heel a clone is at, and which one is the latest. A clone follows one of two things, and which one shows in what it
//! has checked out:
//!
//!     the releases   a version's tag, such as v0.1.0, with no branch
//!     main           the branch main, for work on Heel itself
//!
//! `heel update` moves it to another one: see update/.

pub mod data;
pub mod logic;
pub mod view;

use std::process::exit;

/// `heel --version`
pub fn run(clone: &str, words: &[&str]) -> ! {
    if let Some(word) = words.first() {
        eprintln!("{}", view::wrong(word));
        exit(2)
    }
    crate::print(&of(clone));
    exit(0)
}

/// What `heel --version` says of that clone.
pub fn of(clone: &str) -> String {
    data::look(clone).map_or_else(|| view::unknown(clone), |at| view::version(&at))
}

/// Whether it's exactly at a version.
pub fn is_at_one(clone: &str) -> bool {
    data::look(clone).is_some_and(|look| look.at.is_ok())
}

#[cfg(test)]
mod tests;
