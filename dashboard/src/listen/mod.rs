//! `heel listen`, for the heel-watch skill's listen.sh.
//!
//! For a coordinator: wait for whatever comes first of all leads of the repo, say what it is, and end. So one of these in
//! the background is enough, however many leads there are, also those that start while it runs. Run it from
//! inside the repo, and again as soon as it has ended.
//!
//!     listen.sh [<branch>...]
//!
//! With branches, also until every CI run of the head commit of one of them has finished, as after a merge. It goes on
//! waiting for them the next time, without their names, until it has told that. Names go to one that runs already, too.
//!
//! What it tells, in the words of wait-agent.sh, with the lead's name first:
//!     feat-x blocked                    and all other words of that one, with what the lead handed over or said
//!     feat-x: the user wrote to it      once until you write to it again. What they write after that comes with the end of its turn
//!     feat-x: it hasn't read what it was told
//!     feat-x idle                       it has never begun a turn
//!     main <sha> success <run id>       as watch-ci.sh has it, or "no CI run for main"
//! After the end of a turn also the settings in force, and what else can go on or start now: see waiting.sh.
//!
//! It goes by how all stands and by what it told before, which is in heel-listen.json in the repo's git folder. So what happens while
//! none runs is told by the next one, and nothing twice. Only what it told last is told again if the session
//! ended before it ran this once more, as nobody knows then whether it was read. What isn't certain, such as that a lead is gone,
//! has to look the same for half a minute. If it can't write that file, it ends with an error: each new one would tell the same, so don't
//! start it again until that is fixed.
//!
//! There is one per repo: a second one says so and ends. If the session ends that started it, it ends too, and tells nothing.

mod data;
mod logic;
mod view;

use crate::ask::{pause, Failed, Result, Why};
use crate::shared::ci::is_a_try;
use crate::time::now;
use crate::{print, settings, tell_agent, wait_agent, waiting, watch_ci};
use data::{Place, Runs};
use logic::Looks;
use std::process::exit;

pub fn run(branches: &[&str]) -> ! {
    if branches.iter().any(|branch| branch.is_empty() || branch.starts_with('-')) {
        eprintln!("{}", view::USAGE);
        exit(2)
    }
    if let Some(tried) = branches.iter().find(|branch| is_a_try(branch)) {
        print(&watch_ci::view::tried(tried));
        exit(1)
    }
    if tell_agent::is_a_lead() {
        eprintln!("listen.sh: {}", view::NOT_FOR_A_LEAD);
        exit(1)
    }
    if let Err(failed) = listens(branches, &mut print) {
        eprintln!("listen.sh: {failed}");
        exit(failed.status())
    }
    exit(0)
}

/// How often herdr may give no answer, one look after the other.
const MISSES: u32 = 12;

fn listens(branches: &[&str], say: &mut dyn FnMut(&str)) -> Result<()> {
    let place = Place::find()?;
    // First of all, so that one that runs has them at its next look.
    kept(place.change(|heard| branches.iter().for_each(|branch| heard.is_asked(branch, now()))))?;
    let _lock = match kept(place.alone())? {
        Ok(lock) => lock,
        Err((_, true)) => {
            say(&view::listens_already(branches));
            return Ok(());
        }
        Err((session, false)) => return Err(Failed::new(view::others(&session), Why::Broken(view::ONLY_ONE.to_owned()))),
    };
    if let Some(last) = place.lost() {
        say(&view::again(&logic::told_at(&last, now())));
        last.lines.iter().for_each(|line| say(line));
        return kept(place.is_told(&[], &[], last.lines));
    }
    kept(place.change(|heard| heard.last = None))?;
    let (mut before, mut misses) = (Before::default(), 0);
    while place.is_heard() {
        let mut has_said = false;
        let done = look(&place, &mut before, &mut |line| {
            has_said = true;
            say(line);
        });
        match done {
            Ok(true) => break,
            Ok(false) => misses = 0,
            Err(failed) => {
                misses += 1;
                // What was said and can't be written down would only be said again.
                if has_said || misses >= MISSES {
                    return Err(failed);
                }
            }
        }
        pause(data::rest());
    }
    Ok(())
}

/// It can't go on if it can't write that down. The role has the coordinator start it again right after it has ended, so this has to say
/// that it mustn't. Not of what passes by itself, such as a lock that another process has: the next one may well do it.
fn kept<T>(done: Result<T>) -> Result<T> {
    done.map_err(|failed| match failed.why {
        Why::Broken(_) => Failed::new(failed.to_string(), Why::Broken(view::NOT_KEPT.to_owned())),
        _ => failed,
    })
}

/// What it has from the looks before.
#[derive(Default)]
struct Before {
    looks: Looks,
    runs: Runs,
}

/// Whether there was anything to tell.
fn look(place: &Place, before: &mut Before, say: &mut dyn FnMut(&str)) -> Result<bool> {
    let mut heard = place.heard();
    let leads = place.look(&heard)?;
    let all: Vec<_> = leads.iter().map(|lead| (lead.name.as_str(), lead.tree.as_str(), lead.status.is_some())).collect();
    let known = heard.leads.clone();
    heard.knows(&all);
    if heard.leads != known {
        kept(place.change(|heard| heard.knows(&all)))?;
    }
    let news = before.looks.after(leads, &heard, now(), data::hold());
    let ended = before.runs.look(&heard.branches);
    if news.is_empty() && ended.is_empty() || !place.is_heard() {
        return Ok(false);
    }
    let its = news.iter().map(|(lead, news)| view::news(lead, news, now())).chain(ended.iter().map(view::ended));
    let lines = its.collect::<Vec<_>>().join(&String::new());
    // Only what was printed counts as told. If this is killed in between, it's told twice, and that is the better one of the two.
    lines.iter().for_each(|line| say(line));
    kept(place.is_told(&news, &ended, lines))?;
    if news.iter().any(|(_, news)| news.what.frees()) {
        say("");
        say(settings::line().as_deref().unwrap_or(wait_agent::view::NO_SETTINGS));
        if waiting::waiting(false, say).is_err() {
            say(wait_agent::view::NOT_KNOWN);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
