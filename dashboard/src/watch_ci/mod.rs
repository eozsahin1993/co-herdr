//! `heel watch-ci <branch>...`: waits until CI has finished on one of them. What it's for and what it prints is at the top of the
//! heel-watch skill's watch-ci.sh, which runs it.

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
