//! `heel hook`: Claude Code's hook for the turns of a lead or a worker. What it's for is at the top of the heel-watch skill's hook.sh,
//! which runs it. Nothing that goes wrong in here may keep the agent from going on.

mod data;
mod logic;
mod view;

use crate::ask::go_on_as;
use crate::system::whole;
use crate::{clone, print};
use logic::Then;
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    let begun = words.first() == Some(&"begun");
    let note = view::sent_back(&clone().join("skills/heel-watch/handover.sh").to_string_lossy());
    match whole(|| data::Hook::called(note).then(begun)).unwrap_or(Then::Nothing) {
        Then::Nothing => {}
        Then::Say(answer) => print(&answer.to_string()),
        Then::Wake => {
            eprintln!("{}", view::CUT_OFF);
            exit(2)
        }
        Then::Resume { name, pid } => {
            let failed = go_on_as(&clone().join("bin/heel").to_string_lossy(), &["resume", &name, "--settle", &pid]);
            eprintln!("hook.sh: {failed}");
            exit(failed.status())
        }
    }
    exit(0)
}

#[cfg(test)]
mod tests;
