//! What may-merge.sh prints, a line for each thing that it finds.

use super::logic::{If, No, Source};
use crate::watch_ci::view::{only_tried, short, tried};

pub const USAGE: &str = "usage: may-merge.sh <branch> <checked commit>";

/// `branch`: the one that is to be merged.
pub fn no(no: &No, branch: &str) -> String {
    let word = format!("topic.sh {branch} merge '<their words>'");
    let why = match no {
        No::UnknownCommit(given) => {
            format!("{given} is no commit here: fetch, and check the branch again. If it's from a fork, the user merges it, on GitHub")
        }
        No::Failed(why) => why.clone(),
        No::CantRead(Source::Settings) => "can't read the project's settings".to_owned(),
        No::CantRead(Source::Pulls) => "can't read the pull requests".to_owned(),
        No::CantRead(Source::Runs) => "can't read the CI runs".to_owned(),
        No::Asked(words) => format!("the user reviews it, as they said: \"{words}\". Wait for their word, then: {word}"),
        No::Marked => format!(
            "it's marked for the user's review, but not with the words they asked for that in. If they did, wait for their word. If they \
             never did: topic.sh {branch} unreview"
        ),
        No::Reviewed => format!("the user reviews it: wait for their word, then: {word}"),
        No::NotTold => format!(
            "the project's Merge setting is you, and nobody wrote down that the user wants this one merged. If they told you or its lead: \
             {word}"
        ),
        No::Hold(why) if why.is_empty() => "on hold: the user is talking with its lead".to_owned(),
        No::Hold(why) => format!("on hold: {why}"),
        No::Waits(other) => format!("it waits until {other} is merged. If it needs to wait no longer: topic.sh {branch} go"),
        No::Talk(line) => format!(
            "{line}. Ask the lead what came of it, with tell-agent.sh: that ends this, if its hook is still there. So does the user's \
             word that it can be merged: {word}"
        ),
        No::Unopened => format!("no open pull request from {branch}"),
        No::Fork(number) => format!(
            "pull request #{number} is from a fork, which nothing here can check by its branch: the user reviews and merges it, on GitHub. \
             Tell them so"
        ),
        No::Draft(number) => format!("pull request #{number} is a draft"),
        No::Unkept => format!(
            "a review of {branch} has ended, and git can't write its verdict down, as something else has its settings locked. Try again \
             in a moment"
        ),
        No::NotChecked { checked, passed } => {
            let only = passed.as_deref().map_or_else(String::new, |passed| format!(", only {}", short(passed)));
            format!(
                "no final check has passed {}{only}: have a subagent run the heel-review skill's review.sh check {branch}, and do what it \
                 says",
                short(checked)
            )
        }
        No::SetBack { reviewed, checked, here } => {
            let (reviewed, checked) = (short(reviewed), short(checked));
            let back = if *here {
                String::new()
            } else {
                format!("its lead sets it back here too, with: git reset --keep {checked}. Then ")
            };
            format!(
                "the review of {branch} was of {reviewed}, a later commit that it was set back from: {back}have {checked} reviewed with \
                 the heel-review skill"
            )
        }
        No::NotReviewed(of) => {
            let only = of.as_deref().map_or_else(String::new, |of| format!(", only one of {}, a commit it no longer has", short(of)));
            format!(
                "no review of {branch} is known{only}: its lead, or a subagent of yours if it has none, has it reviewed with the \
                 heel-review skill"
            )
        }
        No::Elsewhere { number, head, checked } => format!(
            "pull request #{number} is at {}, not at {}, which you checked: check what's new",
            short(head),
            short(checked)
        ),
        No::OnlyTried(_) if crate::shared::ci::is_a_try(branch) => tried(branch),
        No::OnlyTried(head) => {
            only_tried(branch, head)
                + " in the background. If none comes, its lead adds a commit, without [skip ci], and pushes that"
        }
        No::NotGreen { workflow, how, on } => {
            let on = on.as_deref().map_or_else(String::new, |on| format!(", on {on}"));
            format!("CI isn't green: {workflow} is {how}{on}")
        }
        No::Unchecked { workflow, head } => format!(
            "CI checked nothing in {workflow}: all of it was skipped, and it didn't run at the push of {}. Its lead adds a commit, \
             without [skip ci], and pushes that. If that changes nothing, the user merges it, on GitHub",
            short(head)
        ),
    };
    format!("no   {why}")
}

pub fn only_if(only: &If, branch: &str) -> String {
    let what = match only {
        If::NotHere(same) => {
            let same = if same.is_empty() { String::new() } else { format!(". With that commit: {}", same.join(",")) };
            format!(
                "it's no topic of yours that has another name here: there is no branch {branch} here, and a review or a hold goes along \
                 with a new name{same}"
            )
        }
        If::Other(talk) => {
            format!("that isn't about this topic: {} has {}, and {}", talk.lead, talk.branches.join(", "), talk.line)
        }
        If::Answered(line) => format!("this says nothing against merging: {line}"),
        If::Unread(name, line) => format!("{name} needn't read this before the merge: {line}"),
        If::NoHook(Ok(name)) => format!(
            "the user hasn't written to {name} since you did: it has no hook that writes that down, so look with wait-agent.sh {name} \
             --now"
        ),
        If::NoHook(Err(pane)) => format!(
            "the user hasn't written to the agent in pane {pane} since you did: it's in a worktree of this topic, without a hook that \
             writes that down. Look with: herdr pane read {pane}"
        ),
        If::NoHerdr => "the user hasn't written to the lead of this topic since you did: herdr doesn't answer, so nobody knows whether \
                        there is one without a hook"
            .to_owned(),
        If::Told { words, since: None } => format!("they said to merge this one, not only that they like it: \"{words}\""),
        If::Told { words, since: Some((then, now)) } => format!(
            "their word covers what came after it: they said \"{words}\" at {}, and now it's at {}",
            short(then),
            short(now)
        ),
        If::NoCi(head) => format!("the repo has no CI for this change: no run on {}", short(head)),
        If::Earlier(names, head) => {
            format!("{} is an earlier name of {branch}: CI ran on {} only there", names.join(", "), short(head))
        }
    };
    format!("if   {what}")
}

pub fn yes(number: i64, head: &str) -> String {
    format!("yes  pull request #{number}, with --match-head-commit {head}")
}
