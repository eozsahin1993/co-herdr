//! `heel order`, for the heel-kickoff skill's order.sh.
//!
//! Put a project's workspaces in order in herdr's sidebar: general first, then the
//! coordinator, then the topics, as they were among themselves.
//!
//!     order.sh <workspace id>   any workspace of that project
//!
//! herdr lists new worktrees last, and only its socket can move them. Only general
//! and the coordinator move, to where the project's first worktree is, so other
//! projects keep their place. It's only looks: if it can't be done, as with an older
//! herdr, nothing is said and it still exits 0, because a start must go on.

mod data;
mod logic;
mod view;

use std::process::exit;

/// It's only looks: if it can't be done, as with an older herdr, nothing is said and it's no failure, because a start must go on.
pub fn run(words: &[&str]) -> ! {
    let [space] = words else {
        eprintln!("{}", view::USAGE);
        exit(2)
    };
    in_order(space);
    exit(0)
}

pub fn in_order(space: &str) {
    if let Some(moves) = data::spaces().and_then(|spaces| logic::moves(&spaces, space)) {
        data::tell(&moves);
    }
}

#[cfg(test)]
pub mod tests;
