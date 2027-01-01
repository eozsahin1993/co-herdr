//! `heel may-merge`, for the heel-watch skill's may-merge.sh.
//!
//! Whether a coordinator may merge a topic's pull request now. Run it from inside
//! the repo right before every merge, with the commit you did the final check on.
//!
//!     may-merge.sh <branch> <checked commit>
//!
//! It prints the settings in force and the user's rules, then one line per finding, and exits 1 if any of them is a "no":
//!     no   why it may not be merged
//!     if   something only you know: merge only if it's so
//!     yes  the pull request, and the option that merges that commit and no later one
//! Without a yes, the coordinator's hook lets no merge through.
//! That the user wrote to the lead since the coordinator did is a no, whether that lead is still there or not. It goes by what the lead's
//! hook wrote down (dashboard/src/shared/turn.rs). For a lead without that hook it's an if. So is what they answered to its questions, and
//! what that lead was told and hasn't read.

pub mod data;
mod logic;
mod view;

use crate::repo::Repo;
use crate::settings::logic::catalog::Key;
use crate::shared::ci::{LastEnd, Went};
use crate::waiting::logic::Stands;
use crate::{print, review, settings, waiting};
use logic::{If, No, Source};
use std::process::exit;

/// A yes that this has said for that commit is over, as a reviewer has found something. Fails if it still counts.
pub fn takes_back(commit: &str) -> std::io::Result<()> {
    data::forget(commit)
}

pub fn run(words: &[&str]) -> ! {
    let [branch, commit] = *words else {
        eprintln!("{}", view::USAGE);
        exit(2)
    };
    exit(if may_merge(branch, commit, &mut print) { 0 } else { 1 })
}

/// What is said of it, line by line, as soon as it's found: GitHub can take a while.
struct Found<'a> {
    branch: &'a str,
    say: &'a mut dyn FnMut(&str),
    may: bool,
}

impl Found<'_> {
    fn no(&mut self, no: &No) {
        self.may = false;
        (self.say)(&view::no(no, self.branch));
    }

    fn only_if(&mut self, only: &If) {
        (self.say)(&view::only_if(only, self.branch));
    }
}

fn may_merge(branch: &str, commit: &str, say: &mut dyn FnMut(&str)) -> bool {
    let mut found = Found { branch, say, may: true };
    if let Err(no) = judge(commit, &mut found) {
        found.no(&no);
    }
    found.may
}

/// It fails with what makes it pointless to look any further.
fn judge(commit: &str, found: &mut Found) -> Result<(), No> {
    let branch = found.branch;
    let checked = data::commit(commit).ok_or_else(|| No::UnknownCommit(commit.to_owned()))?;
    // Until this says yes again. An earlier one must not count any more, however this ends.
    data::forget(&checked).map_err(failed)?;
    let repo = Repo::here().map_err(failed)?;
    let merge = repo.setting(Key::Merge).map_err(|_| No::CantRead(Source::Settings))?;
    (found.say)(&settings::with_rules(&repo.name).ok_or(No::CantRead(Source::Settings))?);

    let topic = data::topic(branch).map_err(failed)?;
    logic::by_their_word(&topic, merge == "me").iter().for_each(|no| found.no(no));
    if !topic.waits.is_empty() {
        let all = waiting::facts().map_err(failed)?;
        let its = all.iter().find(|wait| wait.branch == branch).map(|wait| &wait.stands);
        if !matches!(its, Some(Stands::Merged(_) | Stands::Over)) {
            found.no(&No::Waits(topic.waits.clone()));
        }
    }
    let mut names = vec![branch.to_owned()];
    if let Some(others) = data::other_names(branch, &checked) {
        names.extend(others.iter().cloned());
        found.only_if(&If::NotHere(others));
    }

    // A word of the user to a lead is about each branch that its worktree has had. Their word that this one can be merged ends that, if it
    // came later.
    let agents = data::Agents::look(&repo.common, branch).map_err(failed)?;
    for talk in logic::by_talks(agents.talks(), &topic) {
        match talk {
            Ok(only) => found.only_if(&only),
            Err(no) => found.no(&no),
        }
    }
    logic::by_answers(agents.answers(), &topic).iter().for_each(|only| found.only_if(only));
    logic::by_unread(agents.unread(), &topic).iter().for_each(|only| found.only_if(only));
    agents.without_hook(branch).iter().for_each(|only| found.only_if(only));

    let pull = data::pull(branch)?;
    let (number, head) = (pull.number.unwrap_or_default(), pull.head.as_str());
    if pull.fork {
        return Err(No::Fork(number));
    }
    if pull.draft {
        found.no(&No::Draft(number));
    }
    logic::told(&topic, head).iter().for_each(|only| found.only_if(only));

    let by_final_check = || {
        // Before the marks are read: one that git couldn't take yet can have taken an earlier ok back.
        let is_kept = names.iter().all(|name| review::is_all_kept(&repo.common, name));
        [(!is_kept).then_some(No::Unkept), data::not_checked(branch, &checked)]
    };
    by_final_check().iter().flatten().for_each(|no| found.no(no));
    if repo.setting(Key::Review).ok().as_deref() != Some("none") {
        data::not_reviewed(branch, &names, &checked).iter().for_each(|no| found.no(no));
    }
    if head != checked {
        found.no(&No::Elsewhere { number, head: head.to_owned(), checked: checked.clone() });
    }
    ci(head, found)?;

    data::forget(head).map_err(failed)?;
    if found.may {
        data::let_through(head).map_err(failed)?;
        // GitHub can take a while, and a reviewer that found something meanwhile had no yes to take back.
        by_final_check().iter().flatten().for_each(|no| found.no(no));
        if !found.may {
            return data::forget(head).map_err(failed);
        }
        (found.say)(&view::yes(number, head));
    }
    Ok(())
}

/// How CI went on the commit that would be merged.
fn ci(head: &str, found: &mut Found) -> Result<(), No> {
    let runs = match data::went(found.branch, head)? {
        Went::OnlyTried => {
            found.no(&No::OnlyTried(head.to_owned()));
            return Ok(());
        }
        Went::Runs(runs) => runs,
    };
    if runs.is_empty() {
        found.only_if(&If::NoCi(head.to_owned()));
    }
    let earlier = logic::earlier_names(&runs, found.branch);
    let is_renamed = earlier.is_some();
    earlier.into_iter().for_each(|names| found.only_if(&If::Earlier(names, head.to_owned())));
    for run in &runs {
        if run.end == LastEnd::Unchecked && data::left_out(run)? {
            found.no(&No::Unchecked { workflow: run.workflow.clone(), head: head.to_owned() });
        }
        logic::not_green(run, is_renamed).iter().for_each(|no| found.no(no));
    }
    Ok(())
}

fn failed(why: impl std::fmt::Display) -> No {
    No::Failed(why.to_string())
}

#[cfg(test)]
mod tests;
