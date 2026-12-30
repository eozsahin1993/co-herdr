//! What it says to the lead, and what the coordinator reads of what was looked up.

use super::logic::{Fact, No, Wrong};
use crate::shared::turn::State;
use crate::watch_ci::view::{only_tried, short, tried};

/// The same as at the top of handover.sh.
pub const USAGE: &str = "  handover.sh ready      the topic is done, and its pull request can have the final check
  handover.sh answered   it asked something, or for something without a pull request: the last message has it
  handover.sh stuck      it can't go on by itself

The fields go in as lines on stdin, each as long as it needs to be, but at most 800 characters:

  handover.sh ready <<'END'
  user: what the user can see or do now, in plain words, as it's passed on to them
  tested: what you ran, with the results, and what you didn't run
  review: what the review found, and what you did about it
  open: what the user or the coordinator should decide or know, or: nothing
  END

`ready` needs user, tested and review; `stuck` needs user, and open for what's in the way. It looks up
the pull request, the commit, CI and the reviewed commit itself. For `ready` they have to be
right: all is committed and pushed, CI is green, or there is none, and the branch was reviewed, unless
the project's Review setting is none. If not, it says what's missing, and nothing was handed over.";

/// What stands for the review where the project has none.
pub const NO_REVIEW: &str = "none by an agent, as the project has it";

pub fn why_not(why: &No) -> String {
    let why = match why {
        No::Worker => "you are a worker: your last message is what your lead gets, whole".to_owned(),
        No::Name => "this isn't the pane of an agent that herdr has a name for".to_owned(),
        No::Failed(why) => why.clone(),
        No::NotWritten(file) => format!("couldn't write {}", file.display()),
    };
    format!("handover.sh: {why}. Nothing was handed over")
}

pub fn wrong(all: &[Wrong]) -> String {
    all.iter().fold("Nothing was handed over:".to_owned(), |text, one| format!("{text}\n- {}", what(one)))
}

fn what(wrong: &Wrong) -> String {
    match wrong {
        Wrong::Stray(line) => format!("no field starts with: {line}. They are user:, tested:, review: and open:"),
        Wrong::Long { field, has, most } => {
            format!("{field} has {has} characters, and {most} is the most: the pull request can have more")
        }
        Wrong::NoBranch => "no branch is checked out here: git switch to yours".to_owned(),
        Wrong::Changed(files) => format!("{files} files have changes that aren't committed: git status"),
        Wrong::SetBack { reviewed, head } => format!(
            "the review was of {}, a later commit that the branch was set back from: have {} reviewed",
            short(reviewed),
            short(head)
        ),
        Wrong::NoReview { branch, of } => {
            let of = of.as_ref().map_or_else(String::new, |of| format!(", only one of {}, a commit it no longer has", short(of)));
            format!("no review of {branch} is known{of}: have its reviewer read it with the heel-review skill's review.sh diff")
        }
        Wrong::NotPushed { branch, head, there } => {
            let there = there.as_deref().map_or("no commit", short);
            format!("{branch} isn't pushed: it's at {} here, and at {there} in the remote", short(head))
        }
        Wrong::NoPull(branch) => {
            format!("there is no open pull request from {branch}: open one, or hand over answered if this needs none")
        }
        Wrong::Behind { number, there, head } => {
            format!("#{number} is at {}, and the branch here at {}: push it", short(there), short(head))
        }
        Wrong::OnlyTried { branch, .. } if crate::shared::ci::is_a_try(branch) => tried(branch),
        Wrong::OnlyTried { branch, commit } => only_tried(branch, commit) + " in the background",
        Wrong::NoRunYet { branch, commit } => {
            let commit = short(commit);
            format!("CI has no run for {commit} yet, which is new: wait for it with watch-ci.sh {branch} in the background")
        }
        Wrong::StillRuns { workflow, branch } => {
            format!("CI still runs: {workflow}. Wait for it with watch-ci.sh {branch} in the background")
        }
        Wrong::NotGreen { workflow, end } => format!("CI isn't green: {workflow} is {end}"),
        Wrong::Missing(field) => format!("{field}: is missing"),
    }
}

pub fn fact(fact: &Fact) -> String {
    match fact {
        Fact::NoGitHub => "GitHub couldn't be read, so neither pull request nor CI were checked".to_owned(),
        Fact::NotKnownIfPushed => "nor whether it's pushed".to_owned(),
        Fact::Pull { number, draft } => format!("#{number}{}", if *draft { ", a draft" } else { "" }),
        Fact::NoCi => "CI couldn't be read".to_owned(),
        Fact::NoRun => "no CI run".to_owned(),
        Fact::Skipped(workflow) => format!("all of {workflow} was skipped"),
        Fact::Green => "CI green".to_owned(),
        Fact::At(commit) => format!("commit {}", short(commit)),
        Fact::Reviewed { commit, ago: 0 } => format!("reviewed at {}", short(commit)),
        Fact::Reviewed { commit, ago } => format!("reviewed at {}, {ago} commits ago", short(commit)),
    }
}

pub fn done(state: &State, facts: &[String]) -> String {
    let facts = if facts.is_empty() { String::new() } else { format!(": {}", facts.join(" · ")) };
    format!(
        "Handed over as {}{facts}\nNow end your turn with your report in plain words, as your last message: the user reads it here.",
        state.word()
    )
}
