//! `heel topic`, for the heel-watch skill's topic.sh.
//!
//! What the user said about a topic that decides whether it may be merged, kept with its branch in
//! their own words. For coordinators and leads, from inside the repo.
//!
//!     topic.sh <branch>                     what is written down about it
//!     topic.sh <branch> review '<words>'    the user wants to review it: the words they asked for that in
//!     topic.sh <branch> merge '<words>'     they say it can be merged: the words they said it in. Ends their review
//!     topic.sh <branch> unreview            it's marked for their review, but they never asked for that
//!     topic.sh <branch> hold ['<why>']      they are talking with its lead, or it's to be kept: no merge, no cleanup. Keeps an earlier why
//!     topic.sh <branch> release             that is over
//!     topic.sh <branch> waits <other>       it's to go on only once that other branch is merged. The coordinator says so
//!     topic.sh <branch> go                  it waits for no other any more. Its merge ends that by itself: see waiting.sh
//!
//! may-merge.sh, quiet.sh, the report and the cleanup read it. It's in git's config, as
//! branch.<branch>.coordReview (you), coordReviewWords, coordMergeWords, coordMergeAt (the commit
//! it was at then), coordMergeWhen (the time, in seconds since 1970), coordHold (true) and coordHoldWhy, and goes when the branch
//! is deleted. What waits for what is there too: see waiting.sh. The branch
//! can also be one that is only on GitHub, such as a colleague's: then it stays.

mod data;
mod logic;
mod view;

use crate::print;
use crate::repo::Repo;
use crate::settings::logic::catalog::Key;
use crate::start::Stop;
use crate::waiting;
use crate::waiting::logic::Stands;
use data::No;
use logic::{has_words, Call};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    match topic(words) {
        Ok(lines) => lines.iter().for_each(|line| print(line)),
        Err(Stop(why, status)) => {
            eprintln!("{}{why}", if why == view::USAGE { "" } else { "topic.sh: " });
            exit(status)
        }
    }
    exit(0)
}

/// What it says, and why not, if it can't be done.
pub fn topic(words: &[&str]) -> Result<Vec<String>, Stop> {
    let usage = || Stop(view::USAGE.to_owned(), 2);
    let (branch, what, told) = match *words {
        [branch] => (branch, "", ""),
        [branch, what] => (branch, what, ""),
        [branch, what, told] => (branch, what, told),
        _ => return Err(usage()),
    };
    if branch.is_empty() || branch.starts_with('-') {
        return Err(usage());
    }
    let words_told = logic::kept(told);
    let told = words_told.as_str();
    let place = data::look(branch).ok_or_else(|| view::no_branch(branch))?;
    let call = logic::call(what, words.len()).ok_or_else(usage)?;
    let topic = || data::topic(branch);
    let keep = |marks: &[(&str, Option<&str>)]| data::keep(branch, marks);
    let line = match call {
        Call::Told => return Ok(view::told(&topic()?)),
        Call::Review => {
            let merge = Repo::here()?.setting(Key::Merge).map_err(|_| view::NO_SETTINGS.to_owned())?;
            let told = Some(told).filter(|told| has_words(told));
            if told.is_none() && merge == "me" {
                return Err(view::needs_words(branch).into());
            }
            keep(&[("coordMergeWords", None), ("coordMergeAt", None), ("coordMergeWhen", None)])?;
            keep(&[("coordReviewWords", told), ("coordReview", Some("you"))])?;
            view::is_reviewed(branch, told.unwrap_or_default())
        }
        Call::Merge => {
            if !has_words(told) {
                return Err(view::give_words(branch).into());
            }
            // As pushed: what its lead has only here, they can't have seen.
            let at = place.pushed.or(place.here);
            keep(&[
                ("coordMergeWords", Some(told)),
                ("coordMergeAt", at.as_deref()),
                ("coordMergeWhen", Some(&data::seconds())),
            ])?;
            keep(&[("coordReview", None), ("coordReviewWords", None)])?;
            view::can_be_merged(branch, told)
        }
        Call::Unreview => {
            let words = topic()?.review_words;
            if !words.is_empty() {
                return Err(view::they_asked(branch, &words).into());
            }
            keep(&[("coordReview", None)])?;
            view::isnt_reviewed(branch)
        }
        Call::Hold => {
            let topic = topic()?;
            // One that is there for another reason isn't only about a talk: that stays.
            let why = match told {
                told if has_words(told) => told,
                _ if topic.hold == "true" => &topic.hold_why,
                _ => "",
            };
            keep(&[("coordHoldWhy", Some(why).filter(|why| !why.is_empty())), ("coordHold", Some("true"))])?;
            view::is_on_hold(branch, why)
        }
        Call::Release => {
            let why = topic()?.hold_why;
            keep(&[("coordHold", None), ("coordHoldWhy", None)])?;
            view::isnt_on_hold(branch, &why)
        }
        Call::Waits => {
            if told.is_empty() || told == branch {
                return Err(usage());
            }
            if place.here.is_none() {
                return Err(view::isnt_here(branch).into());
            }
            wait_for(branch, told)?;
            view::waits(branch, told)
        }
        Call::Go => {
            let other = topic()?.waits;
            keep(&[("coordWaits", None), ("coordWaitsAt", None), ("coordWaitsDone", None)])?;
            view::goes_on(branch, &other)
        }
    };
    Ok(vec![line])
}

fn wait_for(branch: &str, other: &str) -> Result<(), Stop> {
    // Before the lock, as GitHub takes a moment.
    match waiting::stands(other) {
        None => return Err(view::is_default(branch, other).into()),
        Some(Stands::Gone) => return Err(view::no_branch(other).into()),
        Some(Stands::Merged(_)) => return Err(view::is_merged(other).into()),
        Some(Stands::Closed) => return Err(view::is_closed(branch, other).into()),
        Some(Stands::Open | Stands::Unknown | Stands::Over) => {}
    }
    data::wait_for(branch, other)?.map_err(|no| {
        let why = match no {
            No::Waits(its) => view::waits_itself(branch, other, &its),
            No::Awaited(by) => view::is_awaited(branch, &by),
        };
        why.into()
    })
}

#[cfg(test)]
mod tests;
