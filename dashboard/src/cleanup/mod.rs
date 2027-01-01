//! `heel cleanup`, for the heel skill's cleanup.sh. What counts as finished, and what goes, is all in ../sweep/.
//!
//! What /heel cleanup runs. It works out where it was typed, from this session's herdr workspace:
//!     in a topic          cleans up that one, if it's finished, once this session's turn is over:
//!                         its worktree, tabs and branches. Else it says what is still open
//!     in the coordinator  lists the topics, or checks the one named. Which of the finished ones to
//!                         remove is for the coordinator to judge: see the heel-cleanup skill
//!     anywhere else       says what to do instead
//!
//!     cleanup.sh [<topic>]
//!     cleanup.sh --drop <state>    in a topic: also one that isn't finished, after the user has seen what
//!                                  would be lost and agreed. <state> is what the first run printed
//!
//! A lead that runs this is working, and sweep.sh leaves a topic alone while an agent works. So
//! this only looks, and leaves the rest to a process of its own: that waits until this turn is
//! over, and then sweep.sh checks all of it again, this agent included. If this session gets
//! another turn first, also a short one during that check, nothing is removed. What it did is in ~/.config/heel/state/<project>.sweep.log.

mod data;
mod logic;
mod view;

use crate::ask::pause;
use crate::start::Stop;
use crate::sweep::{said, sweep, Say};
use crate::time::{now, stamp};
use crate::{print, warn};
use logic::{is_named, kind, Call, Kind, Then, Turn};
use std::process::exit;

/// How long a turn may go on, in seconds.
const LIMIT: f64 = 600.0;

pub fn run(words: &[&str]) -> ! {
    let say: Say = &mut |line| print(line);
    let done = match logic::call(words) {
        None => Err(Stop(view::USAGE.to_owned(), 2)),
        Some(Call::Later { space, pane, label, state }) => later(space, pane, label, state),
        Some(Call::Several) => nothing(view::SEVERAL, say),
        Some(Call::Typed { topic, state }) => typed(topic, state, say),
    };
    let Err(Stop(why, status)) = done else { exit(0) };
    if !why.is_empty() {
        warn(&format!("{}{why}", if why == view::USAGE { "" } else { "cleanup.sh: " }));
    }
    exit(status)
}

type Done = Result<(), Stop>;

/// It says why, to the lead that ran it, and fails.
fn nothing(why: &str, say: Say) -> Done {
    say(&view::nothing(why));
    Err(Stop(String::new(), 1))
}

fn typed(topic: &str, state: &str, say: Say) -> Done {
    let Some(id) = data::space_id() else { return nothing(&view::no_herdr(), say) };
    if data::is_workers() {
        return nothing(view::WORKERS_TAB, say);
    }
    let space = data::space(&id).unwrap_or_else(|failed| {
        warn(&format!("cleanup.sh: {failed}"));
        None
    });
    let Some(space) = space else { return nothing(view::NO_SUCH_SPACE, say) };
    match kind(&space) {
        Kind::Coordinator(path) => in_coordinator(path, topic, state, say),
        Kind::Topic(path) => in_topic(&id, path, &space.label, topic, state, say),
        other => nothing(&view::no_topic(&other), say),
    }
}

fn in_coordinator(path: &str, topic: &str, state: &str, say: Say) -> Done {
    data::goes_to(path)?;
    if !state.is_empty() {
        return nothing(view::NOT_FROM_HERE, say);
    }
    say(view::COORDINATOR);
    let words: &[&str] = if topic.is_empty() { &[] } else { &["--check", topic] };
    let mut is_empty = true;
    let done = sweep(words, None, &mut |line| {
        is_empty = false;
        say(line);
    });
    if let Err(Stop(why, status)) = done {
        said(&why);
        return Err(Stop(String::new(), status));
    }
    if is_empty {
        say(view::NO_TOPICS);
    }
    Ok(())
}

/// The lead that runs this is working, and no topic goes while an agent in it works. So this only looks, and leaves the rest to a
/// process of its own.
fn in_topic(id: &str, path: &str, label: &str, topic: &str, state: &str, say: Say) -> Done {
    data::goes_to(path)?;
    let branch = data::branch(path)?;
    if !topic.is_empty() && !is_named(topic, label, branch.as_deref()) {
        return nothing(&view::only_its_own(label, topic), say);
    }
    let repo = data::goes_to_main()?;
    let Some(pane) = data::pane() else { return nothing(view::NO_PANE, say) };
    let mut open: Vec<String> = vec![];
    let done = sweep(&["--check", id, "--but", &pane], None, &mut |line| open.push(line.to_owned()));
    let open = open.join("\n");
    let mut words = vec!["--later", id, &pane, label];
    if let Err(Stop(why, _)) = done {
        said(&why);
        if open.is_empty() {
            return nothing(view::CANT_LOOK, say);
        }
        if state.is_empty() || !open.ends_with(&format!("\nstate: {state}")) {
            say(&if state.is_empty() { view::NOTHING.to_owned() } else { view::nothing(view::IS_ANOTHER) });
            say(&open);
            return Err(Stop(String::new(), 1));
        }
        words.push(state);
    }
    data::goes_on(&repo, &words)?;
    say(open.lines().next().unwrap_or_default());
    say(view::LATER);
    Ok(())
}

/// Once the turn is over, all of it is looked at again. What it says goes to the log.
fn later(space: &str, pane: &str, label: &str, state: &str) -> Done {
    let done = is_over(pane).and_then(|turn| goes(space, state, &turn));
    match done {
        Ok(did) => {
            print(&view::did(&stamp(now()), &did));
            Ok(())
        }
        // Nobody reads this session any more, so herdr shows it.
        Err(why) => {
            print(&view::stays(&stamp(now()), label, &why));
            data::notify(&view::title(label), &why);
            Err(Stop(String::new(), 1))
        }
    }
}

/// Waits until the lead's turn is over, and says which that was. Or why the topic stays.
fn is_over(pane: &str) -> Result<String, String> {
    let (begin, tick, mut turn) = (now(), data::tick(), Turn::default());
    loop {
        if now() - begin >= LIMIT {
            return Err(view::WORKS_ON.to_owned());
        }
        pause(tick);
        match turn.look(data::agents().ok().as_deref(), pane) {
            Then::Again => {}
            Then::Over(last) => return Ok(last),
            Then::WentOn => return Err(view::WENT_ON.to_owned()),
        }
    }
}

/// What was removed, or why it wasn't.
fn goes(space: &str, state: &str, turn: &str) -> Result<String, String> {
    let words: &[&str] = if state.is_empty() { &["--remove", space] } else { &["--drop", space, state] };
    let mut did: Vec<String> = vec![];
    let done = sweep(words, Some(turn), &mut |line| did.push(line.to_owned()));
    did.extend(done.err().map(|Stop(why, _)| why).filter(|why| !why.is_empty()));
    let is_gone = did.iter().any(|line| line.contains(": removed"));
    let did = did.join("\n");
    if is_gone {
        Ok(did)
    } else {
        Err(if did.is_empty() { view::FAILED.to_owned() } else { did })
    }
}

#[cfg(test)]
mod tests;
