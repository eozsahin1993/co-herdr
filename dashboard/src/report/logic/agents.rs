//! What follows from what herdr lists, and from what the skills keep with a branch: what a topic is at, and since when.

use super::facts::{Ask, Doing, Gave};
use super::remote::Work;
use super::testing::Running;
use super::topics::{Wait, Watched};
use crate::shared::agent::Agent;
use crate::shared::topic::{Branch, Team};
use crate::shared::turn::{Handover, Notes, State};
use crate::text::clean;
use std::collections::BTreeMap;

/// The project's settings that count here.
#[derive(Default)]
pub struct Rules {
    pub user_merges: bool,
    /// Whether the project wants no review by agents: then theirs doesn't count as one.
    pub no_review: bool,
    /// How many leads and workers may be busy at once, if there's a limit.
    pub limit: Option<usize>,
}

/// When each status, review and test run was first seen, by its topic's key. herdr reports no times.
#[derive(Default, PartialEq)]
pub struct Seen(pub BTreeMap<String, f64>);

impl Seen {
    /// What there is to keep of these.
    pub fn of(topics: &[Watched]) -> Self {
        let mut seen: BTreeMap<String, f64> = topics.iter().map(|topic| (topic.key.clone(), topic.since)).collect();
        seen.extend(topics.iter().filter_map(|topic| Some((topic.review_key.clone(), topic.reviewing?))));
        seen.extend(topics.iter().filter_map(|topic| Some((topic.test_key.clone(), topic.testing?))));
        Seen(seen)
    }

    /// When that was first seen: now, if it's new.
    fn since(&self, key: &str, now: f64) -> f64 {
        self.0.get(key).copied().filter(|&since| since != 0.0).unwrap_or(now)
    }
}

impl Gave {
    fn of(handover: &Handover) -> Option<Self> {
        let state = handover.state.clone()?;
        let its = if state == State::Stuck { &handover.open } else { &handover.user };
        let words = its.as_deref().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        Some(Gave { state, at: handover.at.unwrap_or_default(), words: clean(&words) })
    }
}

impl Watched {
    /// What its agents say of it, given its workspace and what its lead asks, if it does. Not yet what git says: on().
    pub fn new(
        name: String,
        place: Option<String>,
        team: &Team,
        asks: Option<Ask>,
        running: &Running,
        seen: &Seen,
        now: f64,
    ) -> Self {
        let (lead, workers) = (team.lead, &team.workers);
        let pane = lead.and_then(|lead| lead.pane.clone());
        let mut status = lead.and_then(|lead| lead.status.clone());
        let stuck = workers.iter().find(|worker| worker.is_blocked()).filter(|_| status.as_deref() != Some("blocked"));
        let doing = match (asks, stuck, lead) {
            (Some(ask), ..) => Doing::Asks(ask),
            (_, Some(stuck), _) => {
                // A worker is its lead's: it shows there.
                status = Some("blocked".to_owned());
                Doing::Worker(clean(stuck.short(lead)))
            }
            (.., Some(lead)) if lead.name.as_ref() != Some(&lead.title) && ![&name, "Claude Code"].contains(&&*lead.title) => {
                Doing::Title(clean(&lead.title))
            }
            _ => Doing::default(),
        };
        // As the file from before this was Rust has it, so that the minutes go on.
        let or_none = |text: Option<&str>| text.unwrap_or("None").to_owned();
        let changes = lead.map(|lead| &lead.changes).filter(|changes| !changes.is_null()).map(ToString::to_string);
        let at = or_none(place.as_deref().or(pane.as_deref()));
        let key = format!("{at} {name} {} {}", or_none(status.as_deref()), or_none(changes.as_deref()));
        let (review_key, test_key) = (format!("{at} {name} reviewing"), format!("{at} {name} testing"));
        let reviewed = |agent: &Agent| agent.reviewers.iter().any(|reviewer| running.alive.contains(reviewer));
        let tests = |agent: &Agent| agent.pane.as_ref().is_some_and(|pane| running.testing.contains(pane));
        Watched {
            since: seen.since(&key, now),
            reviewing: team.any(reviewed).then(|| seen.since(&review_key, now)),
            testing: team.any(tests).then(|| seen.since(&test_key, now)),
            helped: workers.iter().any(|worker| worker.is_working()),
            stuck: workers.iter().any(|worker| worker.is_blocked()),
            asker: stuck.and_then(|worker| worker.pane.clone()),
            workers: workers.len(),
            worker_panes: workers.iter().filter_map(|worker| worker.pane.clone()).collect(),
            doing,
            key,
            review_key,
            test_key,
            place,
            name,
            status,
            pane,
            ..Watched::default()
        }
    }

    /// The same with what its lead's hook has written down, once it's known which commit its branch is at: a handover only counts for that
    /// one, and for the last turn.
    pub fn with(self, notes: &Notes) -> Self {
        let given = notes.record().and_then(|record| record.given(&self.head));
        Watched { gave: given.and_then(Gave::of), ..self }
    }

    /// The same with its branch.
    pub fn on(self, branch: Branch, work: Work, rules: &Rules) -> Self {
        // The final check is a look by another agent too, and often the only one at the last commit.
        let looks = [&branch.checked, &branch.reviewed];
        let reviewed = looks.into_iter().find(|commit| **commit == branch.head && !rules.no_review);
        Watched {
            reviewed: reviewed.cloned().unwrap_or_default(),
            yours: rules.user_merges && branch.merge_words.is_empty() || branch.reviewer == "you",
            held: branch.hold == "true",
            waits: Some(Wait { branch: branch.name.clone(), other: branch.waits, at: branch.waits_at })
                .filter(|wait| !wait.other.is_empty()),
            branch: branch.name,
            head: branch.head,
            work,
            pushed: branch.pushed,
            checked: branch.checked,
            ..self
        }
    }
}
