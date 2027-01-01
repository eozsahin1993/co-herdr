//! `heel watch-ci`, for the heel-watch skill's watch-ci.sh.
//!
//! Wait until every CI run of the head commit of any of the given branches has finished, and
//! print one line for each such branch: "<branch> <sha> <conclusion> <run id>". It's success only if
//! no run went wrong. Else it's the conclusion and the id of one that did, a failure before a run that
//! was cancelled or never got a runner, with the name of its workflow at the end.
//! It goes through `gh run list`, which works with tokens that can't read
//! `gh pr checks`. If none of them gets a run at all, it says "no CI run" and exits
//! 1 after WAIT_LOOKS looks, rather than wait for ever. Run it from inside the repo, in the background.
//!
//!     watch-ci.sh <branch>...
//!
//! On a branch called try/... each run ends as a success, whatever failed in it: it says so, and exits 1.

pub mod data;
pub mod logic;
pub mod view;

use crate::ask::Result;
use crate::print;
use crate::shared::ci::is_a_try;
use logic::Next;
use std::process::exit;

pub fn run(branches: &[&str]) -> ! {
    if branches.is_empty() {
        eprintln!("usage: watch-ci.sh <branch>...");
        exit(2)
    }
    if let Some(tried) = branches.iter().find(|branch| is_a_try(branch)) {
        print(&view::tried(tried));
        exit(1)
    }
    match waited(branches) {
        Ok(Next::Ended(ends)) => ends.iter().for_each(|end| print(&view::line(end))),
        Ok(_) => {
            print(&view::none(branches));
            exit(1)
        }
        Err(failed) => {
            eprintln!("watch-ci.sh: {failed}");
            exit(failed.status())
        }
    }
    exit(0)
}

fn waited(branches: &[&str]) -> Result<Next> {
    let mut wait = data::Wait::begins(branches)?;
    loop {
        wait.rests();
        let next = wait.looks();
        if next != Next::Again {
            // Such as no login: then it isn't known whether there is a run.
            wait.failed.iter().filter(|_| next == Next::GivesUp).for_each(|failed| eprintln!("watch-ci.sh: {failed}"));
            return Ok(next);
        }
    }
}

#[cfg(test)]
mod tests;
