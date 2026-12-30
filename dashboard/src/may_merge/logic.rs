//! What speaks against a merge, and what only the coordinator can know, by what is found of the topic.

use crate::shared::agent::Agent;
use crate::shared::ci::{Last, LastEnd, Run};
use crate::shared::topic::{Branch, Space};
use crate::shared::turn::{since, Talk};
use std::collections::BTreeSet;

/// What it has to read before anybody can say yes.
#[derive(Debug, PartialEq)]
pub enum Source {
    Settings,
    Pulls,
    Runs,
}

/// Why it may not be merged.
#[derive(Debug, PartialEq)]
pub enum No {
    /// What was given as the commit that was checked is none here.
    UnknownCommit(String),
    /// Heel couldn't look at something without which nobody can say yes.
    Failed(String),
    CantRead(Source),
    /// The user reviews it, with the words that they asked for that in.
    Asked(String),
    /// It's marked for that without words, where the coordinator merges.
    Marked,
    /// The same where the user does.
    Reviewed,
    /// Nobody wrote down that they want it merged.
    NotTold,
    /// With why, or "".
    Hold(String),
    Waits(String),
    /// The user wrote to its lead or a worker, as that line says.
    Talk(String),
    Unopened,
    Fork(i64),
    Draft(i64),
    /// It has a verdict that git couldn't keep yet.
    Unkept,
    /// It's another commit that passed the final check, or none.
    NotChecked {
        checked: String,
        passed: Option<String>,
    },
    /// The review was of that later one. `here`: the branch is set back here too.
    SetBack {
        reviewed: String,
        checked: String,
        here: bool,
    },
    /// Only of that one, which it no longer has.
    NotReviewed(Option<String>),
    /// The pull request has another commit than the one that was checked.
    Elsewhere {
        number: i64,
        head: String,
        checked: String,
    },
    OnlyTried(String),
    /// With the branch that it ran on, if that is an earlier name.
    NotGreen {
        workflow: String,
        how: String,
        on: Option<String>,
    },
    Unchecked {
        workflow: String,
        head: String,
    },
}

/// What only the coordinator knows: whether it's so.
#[derive(Debug, PartialEq)]
pub enum If {
    /// There is no such branch here. Those that have the commit.
    NotHere(Vec<String>),
    /// The user wrote to another lead, whose worktree has had the branch below or above this one.
    Other(Talk),
    /// What they answered to a question of its own.
    Answered(String),
    /// Its lead was told something that it hasn't read.
    Unread(String, String),
    /// An agent that can be its lead has no hook that writes down what the user wrote: its name, or else its pane.
    NoHook(Result<String, String>),
    NoHerdr,
    /// What they said, and at which commit it was then, if that is another one.
    Told {
        words: String,
        since: Option<(String, String)>,
    },
    NoCi(String),
    /// CI ran on that commit only under these names.
    Earlier(Vec<String>, String),
}

/// What the user said about this one, as topic.sh keeps it.
pub fn by_their_word(topic: &Branch, coordinator_merges: bool) -> Vec<No> {
    let review = match topic.reviewer.as_str() {
        "you" if !topic.review_words.is_empty() => Some(No::Asked(topic.review_words.clone())),
        "you" if coordinator_merges => Some(No::Marked),
        "you" => Some(No::Reviewed),
        _ if !coordinator_merges && topic.merge_words.is_empty() => Some(No::NotTold),
        _ => None,
    };
    let hold = (topic.hold == "true").then(|| No::Hold(topic.hold_why.clone()));
    review.into_iter().chain(hold).collect()
}

/// What the lead of a branch is called: that is what its worktree's folder is.
pub fn lead_of(branch: &str) -> String {
    branch.replace('/', "-")
}

/// Whether that is about this branch. What the user writes to a lead is about each one that its worktree has had.
fn is_about(talk: &Talk, branch: &str) -> bool {
    talk.lead == lead_of(branch) || talk.branches.iter().any(|had| had == branch)
}

/// Those that came after the user's word that this one can be merged, which ends the others.
fn open<'a>(all: Vec<Talk>, topic: &'a Branch) -> impl Iterator<Item = Talk> + 'a {
    let word = since(Some(&topic.merge_when));
    all.into_iter().filter(move |talk| talk.when > word)
}

/// Of any other lead that they wrote to, only the coordinator knows that it has nothing to do with this.
pub fn by_talks(all: Vec<Talk>, topic: &Branch) -> Vec<Result<If, No>> {
    let found = |talk: Talk| if is_about(&talk, &topic.name) { Err(No::Talk(talk.line)) } else { Ok(If::Other(talk)) };
    open(all, topic).map(found).collect()
}

/// Its lead has gone on with those. Only the words can tell whether they are against this.
pub fn by_answers(all: Vec<Talk>, topic: &Branch) -> Vec<If> {
    open(all, topic).filter(|talk| is_about(talk, &topic.name)).map(|talk| If::Answered(talk.line)).collect()
}

/// Only the coordinator knows whether that is for this merge, or for what comes after it.
pub fn by_unread(all: Vec<Talk>, topic: &Branch) -> Vec<If> {
    all.into_iter().filter(|talk| is_about(talk, &topic.name)).map(|talk| If::Unread(talk.agent, talk.line)).collect()
}

/// An agent that can be a lead of this repository, and the folder of its workspace: its shell can be in any other.
pub struct Maybe<'a> {
    pub agent: &'a Agent,
    pub tree: &'a str,
}

/// `lead`: what the topic's own is called, which can end like that too.
pub fn maybe_leads<'a>(agents: &'a [Agent], spaces: &'a [Space], repo: &str, lead: &str) -> Vec<Maybe<'a>> {
    let maybe = |agent: &'a Agent| {
        let space = spaces.iter().find(|space| space.id.is_some() && space.id == agent.space);
        let is_ours = space.and_then(|space| space.repo.as_deref()).is_none_or(|its| its == repo);
        let tree = space.and_then(|space| space.path.as_deref()).unwrap_or(&agent.cwd);
        let is_other = |name: &str| name != lead && (name.ends_with("-coord") || name.ends_with("-general"));
        (is_ours && !agent.name.as_deref().is_some_and(is_other)).then_some(Maybe { agent, tree })
    };
    agents.iter().filter_map(maybe).collect()
}

/// What they said, and whether that covers the commit that would be merged.
pub fn told(topic: &Branch, head: &str) -> Option<If> {
    let words = Some(topic.merge_words.clone()).filter(|words| !words.is_empty())?;
    Some(If::Told { words, since: (topic.merge_at != head).then(|| (topic.merge_at.clone(), head.to_owned())) })
}

/// The names that it ran under, if none of them is this one's: it may have had another one then.
pub fn earlier_names(runs: &[Last], branch: &str) -> Option<Vec<String>> {
    let on: BTreeSet<&str> = runs.iter().map(|run| run.branch.as_str()).filter(|on| !on.is_empty()).collect();
    let is_its = on.is_empty() || on.len() == 1 && on.contains(branch);
    (!is_its).then(|| on.into_iter().map(str::to_owned).collect())
}

/// How it went wrong, or how far it is.
pub fn not_green(run: &Last, is_renamed: bool) -> Option<No> {
    let (LastEnd::Runs(how) | LastEnd::Wrong(how)) = &run.end else { return None };
    let on = Some(run.branch.clone()).filter(|on| is_renamed && !on.is_empty());
    Some(No::NotGreen { workflow: run.workflow.clone(), how: how.clone(), on })
}

/// Whether a workflow does its work at the push, by its last runs: one lately ran for a commit's push and for its pull request both, on
/// another branch than the default one. Many never have anything to do for a topic, as those for tags, releases or bots.
pub fn works_at_push(runs: &[Run], into: &str) -> bool {
    let its: Vec<&Run> = runs.iter().filter(|run| run.branch.as_deref() != Some(into)).collect();
    let same = |one: &Run, other: &Run| one.branch == other.branch && one.commit == other.commit;
    let is = |run: &Run, event: &str| run.event.contains(event); // also for pull_request_target
    its.iter().any(|one| is(one, "push") && its.iter().any(|other| is(other, "pull_request") && same(one, other)))
}
