//! One look after another at herdr, git and GitHub: what they answer goes to ../logic/, and what that makes of it into what is known.

use super::shells::Shells;
use crate::agents::claude_logs::waits_for;
use crate::ask::git::Branches;
use crate::ask::queue::entries;
use crate::ask::turns::{self, Places};
use crate::ask::{herdr, run};
use crate::report::logic::agents::{Rules, Seen};
use crate::report::logic::ci::Pushed;
use crate::report::logic::queue::queued;
use crate::report::logic::topics::Watched;
use crate::report::Report;
use crate::settings::data::watch::Watch;
use crate::settings::logic::catalog::{agents_review, limit, user_merges, Key};
use crate::shared::agent::Agent;
use crate::shared::topic::{Team, Topic};
use crate::shared::turn::Notes;
use crate::system::{load, save, whole};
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
    places: Places,
}

/// What a lead's hook has written down, if it still does: one that was started again without it has had turns since of which nobody
/// knows. What one handed over that is gone stays so.
fn notes(topic: &Topic, places: &mut Places) -> Notes {
    let lead = topic.team.lead;
    let name = lead.and_then(|lead| lead.name.as_deref()).unwrap_or(topic.lead_name());
    let notes = turns::notes(&places.file(name, topic.path));
    let counts = lead.is_none() || notes.record().is_some_and(turns::has_hooks);
    if counts {
        notes
    } else {
        Notes::None
    }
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
            places: Places::default(),
        }
    }

    /// The topics that wait for a place. The limit is only asked for if some do.
    fn queued(&mut self, topics: &[Watched], agents: &[Agent]) -> Vec<Watched> {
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
    /// What the project is, its pull requests, and what was merged.
    pub fn ask_remote(&self) {
        let broke = whole(|| self.look_at_remote()).is_none();
        let mut known = self.known();
        known.remote_broke = broke;
        if broke {
            known.github_ok = Some(false);
        }
    }

    /// What git knows by itself is there at once, as gh takes a second.
    fn look_at_remote(&self) {
        let mut remote = self.known().remote.clone();
        remote.ask_git();
        self.known().remote = remote.clone();
        let read = remote.ask_github();
        self.asked.store(true, Relaxed);
        let mut known = self.known();
        let waits = known.topics.iter().any(|topic| topic.waits.is_some());
        known.remote = remote;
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

    /// What is open, and who works at it. herdr's sidebar gets nothing more after a look that broke off: its lines run out.
    pub fn ask_herdr(&self) {
        let broke = whole(|| self.look_at_herdr()).is_none();
        let mut known = self.known();
        known.herdr_broke = broke;
        if broke {
            known.herdr_ok = Some(false);
        }
    }

    fn look_at_herdr(&self) {
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let looks = &mut *looks;
        let Ok(herd) = herdr::herd() else {
            self.known().herdr_ok = Some(false);
            return;
        };
        let agents = &herd.agents;
        let panes: Vec<_> = agents.iter().filter_map(|agent| Some((agent.pane.as_deref()?, agent.cwd.as_str()))).collect();
        let running = looks.shells.look(&panes);
        let asked = |team: &Team| team.asks().map(|lead| waits_for(&lead.cwd, &lead.session));
        let repo = self.common.as_deref();
        let topics: Vec<Watched> = if repo.is_some() {
            // Asked again only once a settings file has changed.
            if let Some(merge) = looks.merge.news(Key::Merge) {
                looks.rules.user_merges = user_merges(&merge);
            }
            if let Some(review) = looks.review.news(Key::Review) {
                looks.rules.no_review = !agents_review(&review);
            }
            let project = self.known().remote.clone();
            let (merged, branches) = (project.in_default(), Branches::ask());
            let watched = |topic: Topic| {
                let (place, team) = (topic.space.id.clone(), &topic.team);
                let work = project.work(&topic.branch, &merged);
                let watched = Watched::new(topic.name(), place, team, asked(team), &running, &looks.seen, now());
                let notes = notes(&topic, &mut looks.places);
                watched.on(topic.branch, work, &looks.rules).with(&notes)
            };
            herd.topics(repo, |path| branches.of(path)).into_iter().map(watched).collect()
        } else {
            let here = herdr::space();
            let watched = |agent| {
                let team = Team::alone(agent);
                Watched::new(agent.shown_name(), None, &team, asked(&team), &running, &looks.seen, now())
            };
            agents.iter().filter(|agent| agent.is_beside(here.as_deref())).map(watched).collect()
        };
        let queued = if repo.is_some() { looks.queued(&topics, agents) } else { vec![] };
        // Also over a restart.
        let seen = Seen::of(&topics);
        if seen != looks.seen {
            looks.seen = seen;
            if looks.keep {
                let _ = save(&looks.file, &json!(looks.seen.0));
            }
        }
        let mut known = self.known();
        known.ahead = looks.pushed.ahead(&topics, &known.remote.pulls, self.asked.swap(false, Relaxed));
        known.led = herd.is_led(repo);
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
