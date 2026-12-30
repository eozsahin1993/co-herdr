//! What sweep.sh is told to do, and what becomes of a topic by what is found of it.

use crate::shared::agent::Agent;

#[derive(Debug, PartialEq)]
pub enum Call<'a> {
    List,
    Remove(Vec<&'a str>),
    RemoveDone,
    /// With the pane of the lead that asks this about its own topic, if one does.
    Check(&'a str, Option<&'a str>),
    /// With the state that the user has seen.
    Drop(&'a str, &'a str),
}

pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    Some(match *words {
        [] | ["", ..] => Call::List,
        ["--remove", ref topics @ ..] if !topics.is_empty() => Call::Remove(topics.to_vec()),
        ["--remove-done"] => Call::RemoveDone,
        ["--check", topic] => Call::Check(topic, None),
        ["--check", topic, "--but", pane] => Call::Check(topic, Some(pane).filter(|pane| !pane.is_empty())),
        ["--drop", topic, state] if !state.is_empty() => Call::Drop(topic, state),
        _ => return None,
    })
}

/// A topic's worktree, as herdr lists its workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub space: String,
    pub label: String,
    pub path: String,
    /// herdr's one status for all agents in it, or "none".
    pub status: String,
}

impl Tree {
    /// What its lead is called, and all that is written down about it: it's named after the worktree's folder.
    pub fn lead(&self) -> &str {
        self.path.trim_end_matches('/').rsplit('/').next().unwrap_or_default()
    }
}

/// The one with that name: its workspace's id, its label or its branch. None if there is none, or several.
pub fn find<'a>(trees: &'a [Tree], name: &str, branch: impl Fn(&Tree) -> Option<String>) -> Option<&'a Tree> {
    if name.is_empty() {
        return None;
    }
    if let Some(its) = trees.iter().find(|tree| tree.space == name) {
        return Some(its);
    }
    let same = |other: &str| other.replace('/', "-") == name.replace('/', "-");
    let mut all = trees.iter().filter(|tree| same(&tree.label) || branch(tree).is_some_and(|branch| same(&branch)));
    all.next().filter(|_| all.next().is_none())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Nothing is open.
    Done,
    /// All of its branch is merged, but there is more, of which only the coordinator can say whether it's settled.
    Read,
    Keep,
    /// Only the user can say that it's no loss.
    Ask,
}

/// What a topic is found to be.
#[derive(Debug, PartialEq)]
pub struct Judged {
    /// None if its worktree is on none.
    pub branch: Option<String>,
    pub reason: Reason,
}

#[derive(Debug, PartialEq)]
pub enum Reason {
    InUse(Use),
    Uncommitted,
    Hold,
    Open(i64),
    Detached,
    /// Its branch has never had a commit: a lead that has just started, or isn't briefed yet.
    NothingYet,
    /// Pushed from elsewhere: they would go with the branch there.
    MoreOnGitHub,
    NotMerged,
    /// All of its branch is merged. With all that there is beside it: whoever reads that and then names the topic goes by it.
    Merged(How, Vec<More>),
}

/// How a branch was merged: all of its commits are in the default one, or it's that pull request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    AllIn,
    Pull(i64),
}

/// Why nobody may remove a worktree now, not even the user who drops its work. `others`: the lead asks this itself, so it's about the
/// other agents there.
#[derive(Debug, PartialEq)]
pub enum Use {
    Working {
        others: bool,
    },
    Blocked {
        others: bool,
    },
    /// herdr can't tell what another agent there does.
    Unknown,
    Job,
    /// GitHub closes a pull request whose base branch is deleted.
    Base(i64),
}

/// What a lead has open beside its branch.
#[derive(Debug, PartialEq)]
pub enum More {
    /// That file of a worker can't be read: nobody knows whether the user wrote to it, nor which conversation it had. Once the file is
    /// gone, nothing asks for that any more.
    Unread(String),
    /// From another branch of its own.
    Pull(i64, String),
    /// Another branch of its own, with commits that are in no merged pull request.
    Branch(String),
    /// Its conversation has that open pull request, or a worker's has: it can have opened it, or only named it.
    Linked(i64, String),
    /// Its conversations can't be asked for any, or not for all.
    Unknown(Unknown),
    /// It isn't through, or the user has the last word with it, as those words say.
    Left(String),
}

/// Why nobody can tell which pull requests a conversation is about.
#[derive(Debug, PartialEq)]
pub enum Unknown {
    /// What its own hook wrote down can't be read, and only that says which conversation it had: the lead, and the file.
    Lead(String, String),
    /// That went wrong.
    Asked(String),
}

impl Reason {
    pub fn verdict(&self) -> Verdict {
        match self {
            Reason::MoreOnGitHub | Reason::NotMerged => Verdict::Ask,
            Reason::Merged(_, more) => beside(more),
            _ => Verdict::Keep,
        }
    }
}

/// By all that there is beside a branch that is merged, the strictest first.
fn beside(more: &[More]) -> Verdict {
    let has = |is: fn(&More) -> bool| more.iter().any(is);
    match () {
        () if more.is_empty() => Verdict::Done,
        () if has(|more| matches!(more, More::Unread(_) | More::Pull(..))) => Verdict::Keep,
        // Whoever names a topic to remove may do so by an earlier look, at which nothing was unknown.
        () if has(|more| matches!(more, More::Unknown(_))) => Verdict::Ask,
        // That pull request can be its own, and then it goes on. Only of a lead that is through is it left to whoever reads this.
        () if has(|more| matches!(more, More::Linked(..))) && has(|more| matches!(more, More::Left(_))) => Verdict::Keep,
        () => Verdict::Read,
    }
}

/// herdr's word for what they do, without the agent in that pane.
pub fn status_without(agents: &[Agent], space: &str, but: &str) -> &'static str {
    let others = agents.iter().filter(|agent| agent.space.as_deref() == Some(space) && agent.pane.as_deref() != Some(but));
    let all: Vec<&str> = others.map(|agent| agent.status.as_deref().unwrap_or_default()).collect();
    match () {
        () if all.contains(&"working") => "working",
        () if all.contains(&"blocked") => "blocked",
        () if all.iter().all(|status| is_idle(status)) => "idle",
        () => "unknown",
    }
}

fn is_idle(status: &str) -> bool {
    ["idle", "done"].contains(&status)
}

/// Whether nobody there is in the middle of something. No agent is fine: it's gone. Where nobody has named the topic, one of which herdr
/// can't tell what it does isn't.
pub fn is_free(agents: &[Agent], space: &str, is_named: bool) -> bool {
    let mut its = agents.iter().filter(|agent| agent.space.as_deref() == Some(space));
    its.all(|agent| if is_named { !agent.is_busy() } else { agent.status.as_deref().is_some_and(is_idle) })
}

/// "<pane> <turns>": the agent in that pane, and how many turns of it herdr has counted. As cleanup.sh gives it on, for that of a lead
/// whose topic goes: another number stands for another turn, and one that has come or gone too.
pub fn turn_of(agents: &[Agent], pane: &str) -> String {
    let its = agents.iter().find(|agent| agent.pane.as_deref() == Some(pane));
    let turns = its.map_or("gone".to_owned(), |agent| agent.turns.map_or("none".to_owned(), |turns| turns.to_string()));
    format!("{pane} {turns}")
}

/// Since when what the user wrote to a lead is open: what they wrote before they said that it can be merged is settled. See may-merge.sh.
pub fn since(merge_when: Option<&str>) -> f64 {
    let is_number = |when: &&str| when.bytes().all(|c| c.is_ascii_digit());
    merge_when.filter(is_number).and_then(|when| when.parse().ok()).unwrap_or_default()
}

/// What goes with a topic that is dropped.
#[derive(Debug, Default, PartialEq)]
pub struct Lost {
    /// Each as `git status` has it.
    pub files: Vec<String>,
    /// What git ignores there: files, and folders that it ignores as a whole, with a / at the end.
    pub ignored: Vec<String>,
    pub commits: Vec<String>,
    pub pull: Option<i64>,
    pub hold: bool,
    /// That the user wrote to its lead or a worker, and nobody has dealt with that yet.
    pub talks: Vec<String>,
}

/// What became of a topic's branch at the remote.
#[derive(Debug, PartialEq)]
pub enum There {
    /// It has none.
    Not,
    Deleted,
    Kept,
    /// It isn't at the commit any more that was looked at.
    Newer,
}

/// What was done to a topic.
#[derive(Debug, PartialEq)]
pub enum Did {
    /// With the files that only it had. `talks`: what the user wrote there and nobody has dealt with, if it was dropped.
    Removed {
        here: bool,
        there: There,
        own: Vec<String>,
        talks: Vec<String>,
    },
    /// It's left alone, as it's that.
    Left(Judged),
    Busy,
    /// Its lead had another turn than cleanup.sh saw.
    Turned,
    /// It isn't as the user saw it any more.
    Changed,
    /// Nobody can tell the user all that they would lose. With that file of a worker, if that is why.
    CantDrop(Option<String>),
    CantRead,
    CantTell,
}
