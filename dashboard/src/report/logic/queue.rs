//! What hasn't begun: the topics that wait for a place, and the list "Next up".

use super::agents::{Agent, Rules};
use super::facts::{Doing, Listed};
use super::topics::Topic;
use crate::text::clean;

/// How an item on "Next up" starts that the user has to do after a merge.
const AFTER: &str = "After merge:";

/// A topic in the queue, as its file has it.
pub struct Entry {
    pub branch: Option<String>,
    /// Whether it was sent its brief.
    pub sent: bool,
    /// Since when it waits.
    pub at: Option<f64>,
}

impl Listed {
    /// From the items as they are listed, "1. item" and so on.
    pub fn of(items: &[String]) -> Self {
        let mut listed = Listed::default();
        for (_, item) in items.iter().filter_map(|item| item.split_once(". ")) {
            let item = clean(item);
            match item.strip_prefix(AFTER) {
                Some(after) => listed.after.push(after.trim().to_owned()),
                None => listed.next.push(item),
            }
        }
        listed
    }
}

/// The topics in the queue, with the reason why each hasn't begun. Not one that has its worktree or its brief by now.
pub fn queued(entries: &[Entry], topics: &[Topic], agents: &[Agent], rules: &Rules, now: f64) -> Vec<Topic> {
    // As the script counts them.
    let ours = |agent: &&Agent| topics.iter().any(|topic| topic.place.is_some() && topic.place == agent.space);
    let busy = agents.iter().filter(|agent| agent.is_busy()).filter(ours).count();
    let free = rules.limit.map_or(usize::MAX, |limit| limit.saturating_sub(busy));
    // One that was sent its brief, or whose lead is busy, has its place already. Another can have only its worktree.
    let own = |entry: &Entry| topics.iter().find(|topic| Some(&topic.branch) == entry.branch.as_ref());
    let is_busy = |topic: &Topic| agents.iter().any(|agent| agent.space == topic.place && agent.is_busy());
    let waits = |entry: &&Entry| !entry.sent && !own(entry).is_some_and(is_busy);
    let topic = |(i, entry): (usize, &Entry)| {
        let branch = entry.branch.clone()?;
        let doing = match rules.limit {
            Some(limit) if i >= free => Doing::Limited(limit),
            _ => Doing::Placed,
        };
        let (name, since) = (clean(&branch.replace('/', "-")), entry.at.unwrap_or(now));
        Some(Topic { queued: true, name, branch, doing, since, ..Topic::default() })
    };
    entries.iter().filter(waits).enumerate().filter(|(_, entry)| own(entry).is_none()).filter_map(topic).collect()
}
