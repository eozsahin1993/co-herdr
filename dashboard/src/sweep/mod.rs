//! `heel sweep`, for the heel-cleanup skill's sweep.sh.
//!
//! List the worktrees of the topics of the repo you run it in, each marked:
//!     done  nothing open: removable
//!     read  all of its branch is merged, but its lead has commits in another one that isn't, was cut off or
//!           waits for the coordinator, or the user wrote to it or a worker, or one of its conversations is about
//!           an open pull request from another branch: only the coordinator can say whether that is settled
//!     keep  an open pull request, or one based on its branch, a working or blocked
//!           agent or its background job, a pane that shows nothing or can't be read, uncommitted files,
//!           a hold, a branch with nothing committed yet, a pull request of its lead's from another branch, or a
//!           worker whose file can't be read. Or two of those under "read" at once: a pull request
//!           in a conversation, and a lead that isn't through or that the user wrote to, or to a worker
//!     ask   commits that are in no merged pull request and not in the default
//!           branch: only the user can say they're abandoned. Or nobody can tell whether its lead has another
//!           pull request open, as when Claude Code has deleted its conversation. Or a commit or a changed
//!           file is only in a temporary folder of its sessions
//! and remove the ones you name, each only if it is still "done" or "read" then.
//!
//!     sweep.sh                          list
//!     sweep.sh --remove <topic>...      remove: worktree, its agents, local and remote branch, and the
//!                                       temporary folders of its sessions that nothing uses any more.
//!                                       A topic is its workspace's id or label, or its branch.
//!                                       One stays that the user wrote to since the list or --check last
//!                                       told of it, which is branch.<branch>.coordTold in git's config
//!     sweep.sh --check <topic>          its verdict, and if it isn't "done", what would be lost
//!                                       without it, and the state that --drop takes. Fails then.
//!                                       With --but <pane>, that agent doesn't count as working:
//!                                       the lead that asks this about its own topic. What the user
//!                                       wrote to it doesn't count then, but what they wrote to its workers does
//!     sweep.sh --drop <topic> <state>   remove one that isn't "done", once the user has seen what
//!                                       --check says and agreed. Never one that is still in use, or
//!                                       has changed since: the state is then another. What the user
//!                                       writes there doesn't change it, so the result says that
//!     sweep.sh --remove-done            remove every "done" one whose agents are
//!                                       idle, done or gone; for sweep-loop.sh
//!
//! With HEEL_LEAD_TURN="<pane> <completion_seq>", from cleanup.sh, it leaves a topic alone if herdr
//! counts another turn of that agent by now.
//!
//! The main checkout, the worktree you run it from, any coordinator's (a
//! workspace labelled coordinator or <name>-coord) and the general session's
//! (labelled general) are never listed. Whether something still waits on the
//! user (a design to look at, a talk with its lead) is for you to judge before
//! naming a worktree to --remove. To keep one from --remove-done too, put a hold on
//! its branch, as leads do: topic.sh <branch> hold
//! After the list, and after --remove and --drop, it says what can go on or start now: see waiting.sh of heel-watch.

mod data;
pub mod logic;
mod view;

use crate::ask::{herdr, set, Result};
use crate::start::Stop;
use crate::time::now;
use crate::{print, waiting, warn};
use data::Place;
use logic::{Call, Did, Judged, Only, Tree, Verdict};
use std::process::exit;

/// It says each thing as soon as it's so: all of them can take a while, and what was removed is gone, whatever comes after it.
pub type Say<'a> = &'a mut dyn FnMut(&str);

pub fn run(words: &[&str]) -> ! {
    let Err(Stop(why, status)) = asked(words, &mut print) else { exit(0) };
    said(&why);
    exit(status)
}

/// By whoever runs the script. One that has to do with a turn of the lead says that around it.
fn asked(words: &[&str], say: Say) -> std::result::Result<(), Stop> {
    sweep(words, set("HEEL_LEAD_TURN").as_deref(), say)
}

/// What went wrong, if there is more to say than what was printed.
pub fn said(why: &str) {
    if !why.is_empty() {
        warn(&format!("{}{why}", if why == view::USAGE { "" } else { "sweep.sh: " }));
    }
}

/// What was found, or it says on the side what gave no answer.
fn told<T>(found: Result<T>) -> Option<T> {
    found.map_err(|failed| said(&failed.to_string())).ok()
}

/// `lead_turn`: that agent's last turn, as cleanup.sh saw it. If it had another one by now, its topic stays.
pub fn sweep(words: &[&str], lead_turn: Option<&str>, say: Say) -> std::result::Result<(), Stop> {
    let call = logic::call(words).ok_or_else(|| Stop(view::USAGE.to_owned(), 2))?;
    let place = Place::here(if let Call::Check(_, but) = call { but } else { None })?;
    let trees = place.trees()?;
    let find = |name: &str| logic::find(&trees, name, data::branch);
    match call {
        Call::List => {
            for tree in &trees {
                let began = now();
                let judged = told(place.judge(tree));
                say(&view::line(tree, judged.as_ref(), &place.into));
                judged.iter().for_each(|judged| is_told(&place, judged, began));
            }
            told(place.left_over()).iter().flatten().flat_map(|left| &left.said).for_each(|line| say(line));
        }
        Call::Check(name, _) => {
            let Some(tree) = find(name) else {
                say(&view::no_topic(name));
                return Err(Stop(String::new(), 1));
            };
            return if check(&place, tree, say)? { Ok(()) } else { Err(Stop(String::new(), 1)) };
        }
        Call::Remove(ref names) => {
            for name in names {
                name_goes(&place, find(name), name, Why::Named, lead_turn, say)?;
            }
            told(clear(&place, say));
        }
        Call::Drop(name, state) => {
            name_goes(&place, find(name), name, Why::Dropped(state), lead_turn, say)?;
            told(clear(&place, say));
        }
        Call::RemoveDone => {
            let mut all_well = true;
            for tree in &trees {
                // One that fails must not keep the others from being cleaned up.
                match remove(&place, tree, &Why::Done, lead_turn) {
                    // Those stay as they should.
                    Ok(Did::Left(_) | Did::Busy) => {}
                    Ok(did) => say(&view::did(tree, &did, &place.into)),
                    Err(failed) => {
                        said(&failed.to_string());
                        all_well = false;
                    }
                }
            }
            all_well &= told(clear(&place, say)).is_some();
            return if all_well { Ok(()) } else { Err(Stop(String::new(), 1)) };
        }
    }
    // What can go on or start now.
    if let Err(why) = waiting::waiting(false, say) {
        warn(&why); // no matter here
    }
    Ok(())
}

/// Whoever reads that a topic is `read`, and why, can then name it. Not what comes later.
fn is_told(place: &Place, judged: &Judged, by: f64) {
    if let (Some(branch), Verdict::Read) = (&judged.branch, judged.reason.verdict()) {
        told(place.is_told(branch, by)); // if that fails, it's told once more before the topic goes
    }
}

/// Whether it's done. If not, it says what would be lost without it.
fn check(place: &Place, tree: &Tree, say: Say) -> Result<bool> {
    let began = now();
    let Some(judged) = told(place.judge(tree)) else {
        say(&view::unknown(tree));
        return Ok(false);
    };
    let (verdict, why) = (judged.reason.verdict(), view::reason(&judged.reason, &place.into));
    // A lead that asks for itself has nobody to read it: the user decides, as with one that isn't finished.
    if verdict == Verdict::Done || verdict == Verdict::Read && place.but.is_none() {
        let own = told(place.own_ignored(tree));
        say(&own.as_ref().map_or_else(|| view::unknown(tree), |own| view::is_done(tree, &why, own)));
        if own.is_some() {
            is_told(place, &judged, began); // else it didn't say why
        }
        return Ok(own.is_some());
    }
    say(&view::isnt_done(tree, &why));
    let Some(branch) = can_be_dropped(place, tree, &judged)? else {
        say(view::NEVER);
        return Ok(false);
    };
    // The state first: what changes while the rest is listed then stops the drop.
    let found = state(place, tree, branch);
    match found.and_then(|(state, only)| Ok((state, told(place.lost(tree, branch, only)).ok_or(None)?))) {
        Ok((state, lost)) => say(&view::would_lose(&lost, &place.into, &state)),
        Err(file) => say(&view::cant_drop(file.as_deref(), &why)),
    }
    Ok(false)
}

/// What the user can agree to lose, with what of that is only in the temporary folders of its sessions. If nobody can tell that, it
/// fails, with the file of a worker if that is why.
fn state(place: &Place, tree: &Tree, branch: &str) -> std::result::Result<(String, Vec<Only>), Option<String>> {
    if let Some(file) = told(place.unread(tree)).ok_or(None)? {
        return Err(Some(file));
    }
    let only = told(place.only_there(tree)).ok_or(None)?;
    Ok((told(place.state(tree, branch, &only)).ok_or(None)?, only))
}

/// Its branch, if it can go with the user's yes.
fn can_be_dropped<'a>(place: &Place, tree: &Tree, judged: &'a Judged) -> Result<Option<&'a str>> {
    Ok(if place.in_use(tree, judged.branch.as_deref())?.is_some() { None } else { judged.branch.as_deref() })
}

/// Why a topic goes.
#[derive(PartialEq)]
enum Why<'a> {
    /// Somebody has named it, and with that has read what its lead waits for.
    Named,
    /// The hourly round found that nothing is open.
    Done,
    /// The user has agreed to lose all that it had in this state.
    Dropped(&'a str),
}

fn name_goes(place: &Place, tree: Option<&Tree>, name: &str, why: Why, lead_turn: Option<&str>, say: Say) -> Result<()> {
    let Some(tree) = tree else {
        say(&view::no_topic(name));
        return Ok(());
    };
    say(&view::did(tree, &remove(place, tree, &why, lead_turn)?, &place.into));
    Ok(())
}

/// Removes it with its branches if it's done, or as the user has seen it. All of that is looked at again now: the look that somebody
/// went by can be minutes old.
fn remove(place: &Place, tree: &Tree, why: &Why, lead_turn: Option<&str>) -> Result<Did> {
    // First of all: only these commits go, and not any that comes meanwhile.
    let Some((head, pushed)) = told(place.commits(tree)) else { return Ok(Did::CantRead) };
    let Some(judged) = told(place.judge(tree)) else { return Ok(Did::CantTell) };
    let verdict = judged.reason.verdict();
    let (mut all_the_same, mut agreed) = (false, vec![]);
    if let (Why::Dropped(seen), true) = (why, verdict != Verdict::Done) {
        let Some(branch) = told(can_be_dropped(place, tree, &judged)) else { return Ok(Did::CantTell) };
        if let Some(branch) = branch {
            match state(place, tree, branch) {
                Ok((now, only)) if now == *seen => (all_the_same, agreed) = (true, only),
                Ok(_) => return Ok(Did::Changed),
                Err(file) => return Ok(Did::CantDrop(file)),
            }
        }
    }
    let goes = all_the_same || verdict == Verdict::Done || verdict == Verdict::Read && *why == Why::Named;
    let Some(own) = told(place.own_ignored(tree)) else { return Ok(Did::CantTell) };
    let agents = data::agents()?;
    if lead_turn.is_some_and(|turn| logic::turn_of(&agents, turn.split(' ').next().unwrap_or_default()) != turn) {
        return Ok(Did::Turned);
    }
    if !goes {
        return Ok(Did::Left(judged));
    }
    if !logic::is_free(&agents, &tree.space, *why != Why::Done) {
        return Ok(Did::Busy);
    }
    let Some(branch) = judged.branch else { return Ok(Did::Left(judged)) };
    if *why == Why::Named && verdict == Verdict::Read {
        let began = now();
        let Some(mut new) = told(place.untold(tree, &branch)) else { return Ok(Did::CantTell) };
        // A lead that was told to clean up its own topic has said all but that when it looked, and what they wrote to it was just that.
        new.retain(|talk| lead_turn.is_none() || talk.agent != talk.lead);
        if !new.is_empty() {
            // After a lead's own cleanup nobody reads this but the user.
            if lead_turn.is_none() {
                told(place.is_told(&branch, began));
            }
            return Ok(Did::New(new.into_iter().map(|talk| talk.line).collect()));
        }
    }
    // Those that wait for it keep that it's merged: its branch, which tells that, goes now.
    let _ = waiting::keep();
    // The user may have written there since they saw what would be lost: the state doesn't tell. Not for a lead that dropped its own topic,
    // as their yes went to that one.
    let talks = if all_the_same && lead_turn.is_none() { told(place.open_talks(tree, &branch)) } else { Some(vec![]) };
    let Some(talks) = talks else { return Ok(Did::CantTell) };
    // Only as long as it's there can anybody tell which these are.
    let waiting = told(place.left_over()).unwrap_or_default();
    let (mut left, strange) = place.goes_with(tree, &branch, &agreed, &waiting)?;
    // A full disk must not keep a topic from being removed: once it's gone there is room, and it's written down then.
    told(place.keep(&left));
    herdr::remove_worktree(&tree.space, all_the_same)?;
    left.gone = Some(now());
    told(place.keep(&left));
    let here = place.delete(&branch, &head);
    let talks = talks.into_iter().map(|talk| talk.line).collect();
    Ok(Did::Removed { here, there: place.delete_there(&branch, pushed.as_deref()), own, talks, strange })
}

/// Deletes the temporary folders of the sessions of all topics that are gone, as far as they may go by now. It says how much that freed,
/// and which ones stay, but not again and again. Only after all topics that go now: their sessions need a moment to end.
fn clear(place: &Place, say: Say) -> Result<()> {
    for mut left in place.left_over()? {
        let cleared = place.clear(&mut left);
        let label = left.label.clone().unwrap_or_default();
        if let Some(bytes) = cleared.freed {
            say(&view::freed(&label, bytes, cleared.stays.is_empty()));
        }
        let stay = view::stay(&label, &cleared);
        stay.iter().filter(|line| !left.said.contains(line)).for_each(|line| say(line));
        if stay.is_empty() {
            left.talks.clear();
        }
        left.said = stay;
        place.keep(&left)?;
    }
    Ok(())
}

#[cfg(test)]
pub mod tests;
