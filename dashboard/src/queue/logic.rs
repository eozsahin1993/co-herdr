//! Which of the topics can start now, and what the others wait for.

use crate::shared::agent::Agent;
use crate::shared::queue::Entry;
use std::collections::BTreeSet;

pub struct Seen {
    /// In their order.
    pub waits: Vec<Waits>,
    /// How many leads and workers may be busy at once, and how many are. None without a limit.
    pub places: Option<(usize, usize)>,
}

pub struct Waits {
    pub entry: Entry,
    pub state: State,
}

/// How its lead is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Another process starts it right now.
    Starting,
    Blocked,
    Working,
    /// Not there, or there and ready.
    Free,
}

impl State {
    pub fn of(lead: Option<&Agent>) -> Self {
        match lead {
            Some(lead) if lead.is_blocked() => State::Blocked,
            Some(lead) if lead.is_working() => State::Working,
            _ => State::Free,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub todo: Todo,
    pub branch: String,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo {
    /// It can start now.
    Start,
    /// Nothing to do.
    Queue,
}

#[derive(Debug, PartialEq)]
pub enum Why {
    Starting,
    /// Its lead is there without its brief, and waits for an answer.
    Blocked,
    /// The same, and works on something else.
    Working,
    /// So many may be busy at once, and are. And whether its brief is kept.
    Limit {
        max: usize,
        has_brief: bool,
    },
    /// Its worktree is there, but its lead never got the brief.
    CutOff,
    Place {
        has_brief: bool,
    },
}

/// `has_worktree` is only asked for one that has a place.
pub fn rows(seen: &Seen, has_worktree: impl Fn(&Entry) -> bool) -> Vec<Row> {
    let mut left = seen.places.map(|(max, busy)| max.saturating_sub(busy));
    let mut row = |waits: &Waits| {
        let has_brief = waits.entry.brief().is_some();
        let (todo, why) = match (waits.state, left, seen.places) {
            // These have a place already.
            (State::Starting, ..) => (Todo::Queue, Why::Starting),
            (State::Blocked, ..) => (Todo::Queue, Why::Blocked),
            (State::Working, ..) => (Todo::Queue, Why::Working),
            (State::Free, Some(0), Some((max, _))) => (Todo::Queue, Why::Limit { max, has_brief }),
            (State::Free, ..) => {
                left = left.map(|left| left - 1);
                (Todo::Start, if has_worktree(&waits.entry) { Why::CutOff } else { Why::Place { has_brief } })
            }
        };
        Row { todo, branch: waits.entry.branch.clone().unwrap_or_default(), why }
    };
    seen.waits.iter().map(&mut row).collect()
}

/// Who is busy: the leads and workers that work or are blocked hold a task, and one that is being started is about to. One without a
/// name is known by its pane.
pub fn who_is_busy<'a>(agents: &'a [Agent], starting: &'a BTreeSet<String>) -> BTreeSet<Option<&'a String>> {
    let busy = agents.iter().filter(|agent| agent.is_busy()).map(|agent| agent.name.as_ref().or(agent.pane.as_ref()));
    busy.chain(starting.iter().map(Some)).collect()
}

/// How many that are.
pub fn busy(agents: &[Agent], starting: &BTreeSet<String>) -> usize {
    who_is_busy(agents, starting).len()
}

/// Whether it's off the queue, as its lead has its brief. That it works, or has committed something, doesn't say so: the user can have
/// typed something there. Only without a brief there is nothing to lose.
pub fn is_over(entry: &Entry, was_told: impl FnOnce(&str) -> bool, went_on: impl FnOnce() -> bool) -> bool {
    entry.sent || entry.brief().map_or_else(went_on, was_told)
}
