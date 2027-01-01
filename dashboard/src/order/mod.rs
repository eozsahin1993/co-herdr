//! `heel order <workspace id>`: puts the workspaces of its project in order in herdr's sidebar. What that is, is at the top of the
//! heel-kickoff skill's order.sh, which runs it.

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
