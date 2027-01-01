//! `heel review`, for the heel-review skill's review.sh. `heel review-hook` is Claude Code's hook that ends one: see hook.sh there.
//!
//! What a reviewer of a topic reads, all in one go. As every reviewer needs it, it's also what makes the
//! user's report say `reviewing`, and in the end what keeps the commit as reviewed: nobody has to say so.
//!
//!     review.sh diff [<branch>]     for a lead's reviewer: the commits and the diff, as they are here
//!     review.sh check <branch>      for the coordinator's final check: the same as pushed, with the pull request
//!     review.sh done <id> <verdict> ends it with ok or fix, or with none if there was no answer. In Claude
//!                                   Code hook.sh does that. Elsewhere the reviewer: `diff` and `check` say so
//!
//! After its verdict, the reviewer of a check can still say fix, as when it finds a mistake while it's asked something. An ok counts only
//! for what it has read since.
//!
//! While it runs, the lead's pane has a label in herdr, with the reviewer's process: the report believes
//! it only as long as that one lives, and herdr drops it after two hours. Each has a label of its own.
//!
//! What stays is in git's config, and goes with the branch. Each is the full id of a commit, so it's no
//! longer true once there is a new one. The report, may-merge.sh and others read them, only this writes them:
//!     branch.<branch>.coordReviewed   a lead's reviewer has reviewed it, whatever it found
//!     branch.<branch>.coordChecked    it passed the final check
//!     branch.<branch>.coordSentBack   its final check found something to fix
//! Only this reads the next one, for a verdict that git can't take at once, and that another one can follow meanwhile:
//!     branch.<branch>.coordVerdict    of the final check that counted last: its commit, ok or fix, and since when that counts
//! And one that is the folder of a worktree, without the path to it:
//!     branch.<branch>.coordLead       whose lead had it reviewed, if it isn't checked out there: so sweep.sh knows whose it is

mod data;
mod logic;
mod view;

use crate::ask::{git, github, reviews, set};
use crate::shared::review::{Kind, Review, Verdict};
use crate::start::Stop;
use crate::{clone, may_merge, print, text};
use logic::{Call, Event};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::process::exit;

type Done = Result<(), Stop>;
/// It says each thing as soon as it's so: GitHub can take a while.
type Say<'a> = &'a mut dyn FnMut(&[u8]);

pub fn run(words: &[&str]) -> ! {
    let mut say = |text: &[u8]| drop(io::stdout().write_all(text)); // to a pipe that is gone: nobody reads it
    if let Err(Stop(why, status)) = review(words, &mut say) {
        eprintln!("{}{why}", if why == view::USAGE { "" } else { "review.sh: " });
        exit(status)
    }
    exit(0)
}

pub fn review(words: &[&str], say: Say) -> Done {
    let usage = || Stop(view::USAGE.to_owned(), 2);
    match logic::call(words).ok_or_else(usage)? {
        Call::Done(id, said) => Ok(done(id, said)?),
        Call::Read(kind, branch) => {
            let here = if branch.is_none() { data::branch_here()? } else { None };
            read(&kind, branch.or(here.as_deref()).ok_or_else(usage)?, say)
        }
    }
}

// --- What a reviewer reads ---

fn read(kind: &Kind, branch: &str, say: Say) -> Done {
    if !git::is_name(branch) {
        return Err(view::no_name(branch).into());
    }
    let change = data::look(branch)?;
    let is_check = *kind == Kind::Check;
    // The final check is of what would be merged: without a remote, or before a push, that is what is here.
    let (first, second) = if is_check { (&change.pushed, &change.here) } else { (&change.here, &change.pushed) };
    let commit = first.as_ref().or(second.as_ref()).ok_or_else(|| view::no_branch(branch))?;
    let base = change.base.as_deref().ok_or_else(|| view::no_default(&change.into))?;
    let tree = change.tree.as_deref();
    if !is_check {
        data::note_lead(branch, tree);
    }
    let pane = data::pane_of(branch, tree);
    if is_check && pane.is_some() && pane == crate::ask::herdr::pane() {
        return Err(view::is_coordinators(branch).into());
    }
    let label = |agent| view::label(agent, kind, commit);
    let (id, shows) = data::begin(kind, branch, commit, change.repo.clone(), pane, label)?;
    let mut line = |text: &str| say(format!("{text}\n").as_bytes());
    if !shows {
        line(view::NO_LABEL);
    }
    let script = clone().join("skills/heel-review/review.sh");
    let done = set("HEEL_REVIEW_HOOK").is_none().then(|| script.to_string_lossy());
    line(&view::head(&id, branch, commit, &change.into, done.as_deref()));
    if data::goes_elsewhere() {
        eprintln!("{}", view::goes_elsewhere(&id, branch));
    }
    if is_check {
        if let Some(here) = change.here.as_ref().filter(|here| *here != commit) {
            line(&view::is_elsewhere(here));
        }
        line(&view::was_reviewed(git::At(&change.repo).mark(branch, "coordReviewed").as_deref()));
        line(&view::title("The pull request"));
        line(&view::pull(github::words_of(branch).ok().as_ref()));
        line(&view::title("Its checks"));
        line(&view::checks(github::outcomes_of(branch).ok().as_deref(), commit));
    } else if let Some(tree) = tree.filter(|tree| data::has_more(tree)) {
        line(&view::has_more(tree));
    }
    line(&view::title("Commits"));
    say(&git::commits(base, commit)?);
    say(format!("{}\n", view::title("Files")).as_bytes());
    say(&git::changes(base, commit, &["--stat"])?);
    let diff = git::changes(base, commit, &[])?;
    let lines = diff.iter().filter(|c| **c == b'\n').count();
    if lines > view::LONG {
        say(format!("{}\n", view::is_long(lines, base, commit)).as_bytes());
    } else {
        say(format!("{}\n", view::title("Diff")).as_bytes());
        say(&diff);
    }
    Ok(())
}

// --- How it ends ---

fn done(id: &str, said: Option<Verdict>) -> Result<(), String> {
    ends(id, said, false)
}

/// `unsaid`: without a verdict, although its reviewer was asked for one.
fn ends(id: &str, said: Option<Verdict>, unsaid: bool) -> Result<(), String> {
    let is_verdict = said.is_some();
    let changed = reviews::alone(|| {
        let is_no = said == Some(Verdict::Fix);
        let review = reviews::read(id).filter(|review| !review.told || is_no)?;
        // As when a reviewer without the hook runs its command once more, since that failed.
        let again = review.said == said;
        let review = match said {
            // Its reviewer may still go on and give a verdict: then that counts. The file goes with its process.
            None => Review { ended: true, unsaid, ..review },
            said => Review { said, said_at: Some(data::clock()), ..review },
        };
        let written = reviews::write(id, &review);
        if is_no && review.kind == Some(Kind::Check) {
            // A yes for that commit would let a merge through for some more minutes.
            let _ = may_merge::takes_back(review.commit.as_deref().unwrap_or_default());
        }
        if is_no && written.is_ok() {
            data::end_oks(&review);
        }
        Some((review, again, written))
    });
    let (review, again, written) = changed.map_err(|failed| failed.to_string())?.ok_or_else(|| view::runs_not(id))?;
    if is_verdict {
        // It's in the file until git has it. If git takes it at once, it's no matter whether it could be written there.
        return settle(id, &review, again);
    }
    data::unlabel(id, &review);
    written.map_err(|failed| failed.to_string())
}

/// `again`: what is in its file by now, as git couldn't take it before.
fn settle(id: &str, review: &Review, again: bool) -> Result<(), String> {
    let done = data::settle(id, (!again).then_some(review));
    // Last: herdr can take longer than Claude Code gives the hook.
    data::unlabel(id, review);
    done.map_err(|_| view::ISNT_KEPT.to_owned())
}

/// Whether git has the verdict of each review of that branch that has ended with one. One that it couldn't take before, it gets now.
pub fn is_all_kept(repo: &str, branch: &str) -> bool {
    let its = |review: &Review| review.repo.as_deref() == Some(repo) && review.branch.as_deref() == Some(branch);
    let waits = |id| reviews::read(id).filter(its).filter(|review| review.said.is_some());
    reviews::all().iter().all(|id| waits(id).is_none_or(|review| settle(id, &review, true).is_ok()))
}

/// For sessions that began before review.sh was there, and still run reviewing.sh around a review.
pub fn around(words: &[&str]) -> ! {
    let review = clone().join("skills/heel-review/review.sh");
    print(&view::does_nothing(words.first() == Some(&"end"), &review.to_string_lossy()));
    exit(0)
}

/// In doubt it does nothing. A session that is killed runs no hook: then the label ends with it.
pub fn hook() -> ! {
    let mut input = vec![];
    let _ = io::stdin().read_to_end(&mut input);
    let input = text::json(&String::from_utf8_lossy(&input)).unwrap_or_default();
    if let Some(answer) = logic::in_one(ended(&Event(&input))) {
        print(&answer.to_string());
    }
    exit(0)
}

type Open = (String, Review);

/// For how long a review is new, in milliseconds.
const NEW: f64 = 60_000.0;

/// What Claude Code is told, after a turn or a subagent has ended, or the user has answered something.
fn ended(event: &Event) -> Vec<Value> {
    let open = data::open();
    if event.name() == "SubagentStop" {
        let Some(its) = latest(&open, event.subagents_transcript()) else { return vec![] };
        // Its verdict comes first, as Claude Code ends this after some seconds.
        let answer = answered(its, event);
        // It has the change once more, as when it didn't see all of it at first: that one gets the verdict, and of this one nobody has to
        // be told any more.
        let is_open = |review: &Review| !review.ended || review.unsaid;
        let same = |review: &Review| (review.repo(), &review.branch) == (its.1.repo(), &its.1.branch);
        let is_older =
            |(id, review): &&Open| *id != its.0 && same(review) && is_open(review) && !review.told && review.said.is_none();
        for (id, _) in open.iter().filter(is_older).filter(|(id, _)| data::is_in(id, event.subagents_transcript())) {
            let _ = done(id, None);
        }
        return answer.into_iter().collect();
    }
    let mut told = vec![];
    for one in &open {
        let (id, review) = one;
        if review.said.is_some() {
            told.extend(or_later(id, settle(id, review, true))); // git couldn't take it before
            continue;
        }
        if review.told {
            if event.name() == "SessionEnd" {
                reviews::end(id);
            }
            continue;
        }
        let is_of = |agent: &str| data::is_in(id, &event.transcript_of(agent));
        match event.name() {
            "PostToolUse" if is_of(event.stopped()) => told.extend(finish(id, None)),
            "Stop" if review.is_by_worker(crate::ask::herdr::pane().as_deref()) && data::is_in(id, event.transcript()) => {
                if latest(&open, event.transcript()).is_some_and(|(latest, _)| latest == id) {
                    told.extend(answered(one, event));
                }
            }
            // It's over already, or it can't be told what still runs.
            "Stop" | "StopFailure" | "Interrupt" => {
                // One that has just begun may be about to read its first line.
                let is_new = review.at.is_some_and(|at| data::clock() - at < NEW);
                let is_over = |running: Vec<&str>| (running.is_empty() || !is_new) && !running.into_iter().any(is_of);
                let tells = event.name() == "Stop";
                if event.running().is_some_and(is_over) && (!review.ended || review.unsaid && tells) {
                    let answer = finish(id, None);
                    // Whoever ran it alone has read it, and that counts for nothing. Another one can have given a verdict. If it can't be
                    // written down that it's over, this isn't said, as it would be at the end of each turn.
                    let has_none = || !data::is_in(id, event.transcript()) && !data::has_verdict(review);
                    if answer.is_none() && tells && has_none() {
                        let why = if review.unsaid { view::gave_none(review) } else { view::nobody_said(id, review) };
                        told.push(json!({"decision": "block", "reason": why}));
                    }
                    told.extend(answer);
                }
            }
            "SessionEnd" => {
                told.extend(finish(id, None));
                reviews::end(id);
            }
            _ => {}
        }
    }
    told
}

/// The review that was begun last in that transcript. Of a reviewer that began another one, the older is over.
fn latest<'a>(open: &'a [Open], transcript: &str) -> Option<&'a Open> {
    let at = |one: &&Open| one.1.at.unwrap_or_default();
    let mut newest: Vec<_> = open.iter().collect();
    newest.sort_by(|one, other| at(other).total_cmp(&at(one)));
    newest.into_iter().find(|(id, _)| data::is_in(id, transcript))
}

/// Ends it with that verdict, or asks for one, once. Without one it has no reviewer any more, but a later answer of the same one still
/// counts.
fn answered((id, review): &Open, event: &Event) -> Option<Value> {
    let said = event.verdict();
    if review.told && said != Some(Verdict::Fix) {
        return None;
    }
    if said.is_none() && !event.is_again() && !review.ended {
        return Some(json!({"decision": "block", "reason": view::no_verdict(review)}));
    }
    // Asked again it gave none either. That is told once, and not again after each later answer: one that comes before that changes nothing.
    let unsaid = said.is_none() && (!review.ended || review.unsaid);
    or_later(id, ends(id, said, unsaid))
}

fn finish(id: &str, said: Option<Verdict>) -> Option<Value> {
    or_later(id, done(id, said))
}

/// If git can't take it now, it's kept in its file, and the end of the next turn tries again.
fn or_later(id: &str, done: Result<(), String>) -> Option<Value> {
    done.err().map(|_| json!({"systemMessage": view::isnt_kept_yet(id)}))
}

#[cfg(test)]
mod tests;
