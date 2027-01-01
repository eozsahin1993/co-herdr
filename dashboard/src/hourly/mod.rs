//! `heel sweep-loop.sh`, for the heel-cleanup skill's script of that name. It's the whole name, as those that look for a loop go by its
//! command line.
//!
//! Every hour, remove the worktrees that sweep.sh calls "done", while the Claude
//! session that started it lives. It costs no tokens.
//!
//!     sweep-loop.sh     starts it, and returns at once
//!
//! Run it from inside the repo with the Bash tool, in the foreground. The loop
//! detaches itself rather than being one of Claude Code's own background commands:
//! on some accounts those wake the model when they stay silent. It ends by itself
//! when the session does, and starting it again is harmless: one runs per session,
//! and only one per repo sweeps. The others stand by, and one of them takes over
//! when that session ends. What it did is in ~/.config/heel/state/<project>.sweep.log.
//!
//! In seconds: SWEEP_EVERY (3600) between rounds, SWEEP_TICK (15) between looks
//! at whether the session still lives, SWEEP_LIMIT (900) for one round.

pub mod data;
pub mod logic;
mod view;

use crate::ask::beside::{Beside, Ends};
use crate::ask::pause;
use crate::print;
use crate::start::Stop;
use crate::time::{now, stamp};
use data::Place;
use logic::{Holder, Times, Who};
use std::process::{exit, id};
use std::time::Duration;

pub fn run(words: &[&str]) -> ! {
    let done = match *words {
        [] => start(),
        ["--run", pid, began] => goes(pid, began),
        _ => Err(Stop(view::USAGE.to_owned(), 2)),
    };
    let Err(Stop(why, status)) = done else { exit(0) };
    eprintln!("{}{why}", if why == view::USAGE { "" } else { "sweep-loop: " });
    exit(status)
}

fn start() -> Result<(), Stop> {
    let place = Place::here()?;
    let session = data::session().ok_or_else(|| view::NO_SESSION.to_owned())?;
    if data::has_loop(&session) {
        print(&view::runs_already(&place.project));
        return Ok(());
    }
    let (log, mut its_loop) = (place.log.to_string_lossy(), place.starts_loop(&session)?);
    for _ in 0..10 {
        if place.is_held() && !its_loop.is_over() {
            print(&view::runs(&place.project, &log));
            return Ok(());
        }
        pause(Duration::from_millis(500));
    }
    Err(view::did_not_start(&log).into())
}

/// The loop itself.
fn goes(pid: &str, began: &str) -> Result<(), Stop> {
    let session = Who { pid: pid.parse().map_err(|_| view::USAGE.to_owned())?, began: began.to_owned() };
    let its_loop = data::who(id() as i32).ok_or_else(|| "ps doesn't say when it started".to_owned())?;
    let ends = Ends::listen()?;
    let its = Loop { place: Place::here()?, me: Holder { its_loop, session }, times: data::times(), ends };
    let mut round = None;
    // It never ends by itself, but with its session, or when it's told to.
    let _over: Option<()> = its.sweeps(&mut round);
    if let Some(round) = &mut round {
        round.stop();
    }
    its.place.leave(&its.me);
    Ok(())
}

struct Loop {
    place: Place,
    me: Holder,
    times: Times,
    ends: Ends,
}

/// Each gives None once the loop is to end.
impl Loop {
    fn sweeps(&self, round: &mut Option<Beside>) -> Option<()> {
        loop {
            let mut begin = now();
            // Taking the lock restarts the hour: two loops may both have cleared an old one, and the one that lost it then sees so here
            // before it sweeps.
            begin = self.holds_lock()?.unwrap_or(begin);
            while now() - begin < self.times.every {
                self.waits()?;
                begin = self.holds_lock()?.unwrap_or(begin);
            }
            match data::round() {
                Ok(started) => self.looks_after(round.insert(started))?,
                Err(failed) => note(&failed.to_string()),
            }
            *round = None;
            let _ = self.place.shorten_log();
        }
    }

    /// Returns once this loop has the lock, and if it had to take it, since when.
    fn holds_lock(&self) -> Option<Option<f64>> {
        let mut since = None;
        self.lives()?;
        while !self.place.is_held_by(&self.me) {
            since = Some(now());
            if self.place.is_held() {
                self.waits()?;
            } else {
                self.place.take(&self.me);
                // As in a git folder that nobody can write to by now.
                if !self.place.is_held_by(&self.me) {
                    self.waits()?;
                }
            }
        }
        Some(since)
    }

    fn looks_after(&self, round: &mut Beside) -> Option<()> {
        let begin = now();
        while !round.is_over() {
            self.waits()?;
            if !self.place.is_held_by(&self.me) {
                return None;
            }
            if now() - begin >= self.times.limit {
                note(&view::too_long(self.times.limit));
                round.stop();
            }
        }
        // No network, or gh logged out: the next round tries again.
        if !round.did_well() {
            note(view::FAILED);
        }
        Some(())
    }

    fn waits(&self) -> Option<()> {
        (!self.ends.within(self.times.tick)).then_some(())?;
        self.lives()
    }

    fn lives(&self) -> Option<()> {
        data::lives(&self.me.session).then_some(())
    }
}

fn note(what: &str) {
    print(&view::note(&stamp(now()), what));
}

#[cfg(test)]
mod tests;
