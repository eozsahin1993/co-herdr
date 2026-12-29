//! One look after another at herdr, git and GitHub: what they answer goes to ../logic/, and what that makes of it into what is known.

use super::branches::Branches;
use super::herdr::Herd;
use super::queue::entries;
use super::shells::Shells;
use crate::claude::waits_for;
use crate::herdr;
use crate::report::logic::agents::{led, Agent, Rules, Seen, Space, Team};
use crate::report::logic::ci::Pushed;
use crate::report::logic::queue::queued;
use crate::report::logic::topics::Topic;
use crate::report::Report;
use crate::settings::data::watch::Watch;
use crate::settings::logic::catalog::{agents_review, limit, user_merges, Key};
use crate::system::{load, run, save};
use crate::time::now;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::PoisonError;

/// What stays from one look at herdr to the next.
pub struct Looks {
    file: PathBuf,
    seen: Seen,
    /// Not with --once, which only looks.
    pub keep: bool,
    rules: Rules,
    /// The settings that they are from.
    merge: Watch,
    review: Watch,
    workers: Watch,
    shells: Shells,
    pushed: Pushed,
}

impl Looks {
    pub fn new(project: &str) -> Self {
        let file = crate::state().join(format!("{project}.report.json"));
        let seen =
            load(&file).as_object().into_iter().flatten().filter_map(|(key, at)| Some((key.clone(), at.as_f64()?))).collect();
        Looks {
            file,
            seen: Seen(seen),
            keep: false,
            rules: Rules::default(),
            merge: Watch::new(project),
            review: Watch::new(project),
            workers: Watch::new(project),
            shells: Shells::default(),
            pushed: Pushed::default(),
        }
    }

    /// The topics that wait for a place. The limit is only asked for if some do.
    fn queued(&mut self, topics: &[Topic], agents: &[Agent]) -> Vec<Topic> {
        let entries = entries();
        if entries.is_empty() {
            return vec![];
        }
        if let Some(workers) = self.workers.news(Key::Workers) {
            self.rules.limit = limit(&workers);
        }
        queued(&entries, topics, agents, &self.rules, now())
    }
}

impl Report {
    /// What the project is, its pull requests, and what was merged. What git knows by itself is there at
    /// once, as gh takes a second.
    pub fn ask_project(&self) {
        let mut project = self.known().project.clone();
        project.ask_git();
        self.known().project = project.clone();
        let read = project.ask_github();
        self.asked.store(true, Relaxed);
        let mut known = self.known();
        let waits = known.topics.iter().any(|topic| topic.waits.is_some());
        known.project = project;
        known.github_ok = Some(read);
        known.github_read |= read;
        drop(known);
        if waits {
            self.ask_waits();
        }
    }

    /// How what the topics wait for stands. The heel-watch skill's waiting.sh knows, for the coordinator too.
    fn ask_waits(&self) {
        let script = crate::clone().join("skills/heel-watch/waiting.sh");
        let told = run(&script.to_string_lossy(), &["--facts"]).unwrap_or_default();
        let told: HashMap<&str, (&str, &str)> = told
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(branch, rest)| Some((branch, rest.split_once('\t')?)))
            .collect();
        let mut known = self.known();
        // Also for one that it says nothing of, as it was asked: else each look would ask again.
        let waits = known.topics.iter().filter_map(|topic| topic.waits.clone()).map(|wait| {
            let (other, state) = told.get(wait.branch.as_str()).copied().unwrap_or((&wait.other, ""));
            let found = (other.to_owned(), state.to_owned());
            (wait, found)
        });
        let waits = waits.collect();
        known.waits = waits;
    }

    pub fn ask_herdr(&self) {
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(Herd { spaces, tabs, agents }) = Herd::ask() else {
            self.known().herdr_ok = Some(false);
            return;
        };
        let panes: Vec<_> = agents.iter().filter_map(|agent| Some((agent.pane.as_deref()?, agent.cwd.as_str()))).collect();
        let running = looks.shells.look(&panes);
        let asked = |team: &Team| team.asks().map(|lead| waits_for(&lead.cwd, &lead.session));
        let repo = self.common.as_deref();
        let topics: Vec<Topic> = if repo.is_some() {
            // Asked again only once a settings file has changed.
            if let Some(merge) = looks.merge.news(Key::Merge) {
                looks.rules.user_merges = user_merges(&merge);
            }
            if let Some(review) = looks.review.news(Key::Review) {
                looks.rules.no_review = !agents_review(&review);
            }
            let branches = Branches::ask(self.known().project.clone());
            let topic = |space: &Space| {
                let (id, path) = (space.id.as_deref()?, space.path.as_deref()?);
                let (branch, team) = (branches.of(path), Team::of(id, &tabs, &agents));
                let topic = Topic::new(space.name(path), Some(id.to_owned()), &team, asked(&team), &running, &looks.seen, now());
                Some(topic.on(branch, &looks.rules))
            };
            spaces.iter().filter(|space| space.is_topic(repo)).filter_map(topic).collect()
        } else {
            let here = herdr::space();
            let topic = |agent| {
                let team = Team::alone(agent);
                Topic::new(agent.shown_name(), None, &team, asked(&team), &running, &looks.seen, now())
            };
            agents.iter().filter(|agent| agent.is_beside(here.as_deref())).map(topic).collect()
        };
        let queued = if repo.is_some() { looks.queued(&topics, &agents) } else { vec![] };
        // Also over a restart.
        let seen = Seen::of(&topics);
        if seen != looks.seen {
            looks.seen = seen;
            if looks.keep {
                let _ = save(&looks.file, &json!(looks.seen.0));
            }
        }
        let mut known = self.known();
        known.ahead = looks.pushed.ahead(&topics, &known.project.pulls, self.asked.swap(false, Relaxed));
        known.led = led(&spaces, &agents, repo);
        known.blocked = agents.iter().filter(|agent| agent.is_blocked()).filter_map(|agent| agent.pane.clone()).collect();
        known.topics = topics;
        known.queued = queued;
        known.herdr_ok = Some(true);
        // A new one is looked at right away, and all of them again whenever GitHub is.
        let new = known.topics.iter().filter_map(|topic| topic.waits.as_ref()).any(|wait| !known.waits.contains_key(wait));
        drop(known);
        if new {
            self.ask_waits();
        }
    }
}
