//! What the table to change the settings in reads, saves and asks. The last two in threads of their own, as Claude Code is asked
//! whether it knows a model: the settings, which someone else can change too, and what the user's own is set to.

use super::files::path;
use super::place::{Place, Project};
use crate::bell;
use crate::settings::logic::catalog::{Key, ROLES};
use crate::settings::logic::in_force::Settings;
use crate::settings::logic::rows::{Content, Row};
use crate::settings::logic::table::{Facts, Job, State};
use crate::settings::Table;
use crate::system::{stamp, Stamp};
use crate::text::clean;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often it looks whether someone else changed the settings.
const LOOK: Duration = Duration::from_secs(2);
/// The exit status that says that no coordinator is to start.
pub const NOTHING: i32 = 3;
/// How long the end waits for what is still being saved.
const PATIENCE: Duration = Duration::from_secs(15);

/// Text of the user's can have anything in it, and is drawn.
fn cleaned(content: Content) -> Content {
    let rows = content.rows.into_iter().map(|row| Row {
        own: row.own.as_deref().map(clean),
        shared: row.shared.as_deref().map(clean),
        ..row
    });
    Content {
        project: content.project.as_deref().map(clean),
        rows: rows.collect(),
        rules: content.rules.iter().map(|(all, rule)| (*all, clean(rule))).collect(),
        ..content
    }
}

fn read(project: &Project) -> Result<Content, String> {
    Content::of(&mut Settings::new(Place::here(), project)).map(cleaned)
}

impl Job {
    /// Save it. Gives what to know about it, or why it wasn't saved.
    fn save(&self, settings: Settings) -> Result<String, String> {
        let mut settings = settings.for_all(self.change.all);
        let key = |name: &str| Key::named(name).ok_or_else(|| format!("there is no setting {name}"));
        let parts = &self.change.parts;
        if let Some(value) = &self.pick {
            let below: Vec<&str> = parts.iter().map(|part| part.below.as_str()).collect();
            let key = key(&parts[0].key)?;
            return settings.pick(key, key.meant(value), &below);
        }
        let back = self.parts().into_iter().map(|(name, now, before, below)| Ok((key(name)?, now, before, below)));
        settings.back(&back.collect::<Result<Vec<_>, String>>()?)
    }
}

impl Table {
    /// With the flag of `heel settings`, if there is one.
    pub fn open(flag: Option<&str>) -> Result<Self, String> {
        let project = Project::here(flag.is_some())?;
        let content = read(&project)?;
        let (all, start, lost) = (content.project.is_none(), flag == Some("--start"), project.name.is_empty());
        let facts = Facts { all, content, start, lost, ..Facts::default() };
        Ok(Table { state: Mutex::new(State { facts, ..State::default() }), news: Condvar::new(), project })
    }

    /// Save what was changed, one after the other, and in between see what others changed.
    pub fn keep(&self) {
        let mut before: Option<Vec<Stamp>> = None;
        loop {
            let mut state = self.lock();
            if state.jobs.is_empty() {
                state = self.news.wait_timeout(state, LOOK).unwrap_or_else(PoisonError::into_inner).0;
            }
            let files = state.facts.content.files.clone();
            let stamps = || files.iter().map(|name| stamp(path(name))).collect::<Vec<_>>();
            if let Some(job) = state.jobs.pop_front() {
                state.busy = true;
                drop(state);
                let said = job.save(Settings::new(Place::here(), &self.project));
                before = Some(stamps());
                let content = read(&self.project).ok();
                let ends = self.lock().saved(job, said, content);
                self.news.notify_all();
                if ends {
                    bell::end();
                }
                bell::ring();
                continue;
            }
            drop(state);
            let now = stamps();
            if before.as_ref() != Some(&now) {
                before = Some(now); // from before it's read, so that a change meanwhile isn't missed
                if let Ok(content) = read(&self.project) {
                    let mut state = self.lock();
                    if state.jobs.is_empty() && state.facts.content != content {
                        state.renew(content);
                        bell::ring();
                    }
                }
            }
        }
    }

    /// Find out what the defaults are now, one after the other, as that takes a moment.
    pub fn ask(&self) {
        loop {
            let state = self.lock();
            let Some((role, question)) = state.facts.unknown() else {
                drop(self.news.wait(state).unwrap_or_else(PoisonError::into_inner));
                continue;
            };
            drop(state);
            let on = ROLES
                .into_iter()
                .find(|one| one.name() == role)
                .map(|role| Settings::new(Place::here(), &self.project).runs_on(role));
            let place = Place::here();
            let said = on.and_then(|on| place.agents.runs_as(&on.ok()?, &question.1).ok()).unwrap_or_default();
            let (model, effort) = said.split_once('\t').unwrap_or_default();
            self.lock().facts.runs_as.insert(question, (clean(model), clean(effort)));
            bell::ring();
        }
    }

    /// Once what is still being saved is: what to say in the end, if something went wrong, and the exit status.
    pub fn ended(&self) -> (Option<String>, i32) {
        let (mut state, end) = (self.lock(), Instant::now() + PATIENCE);
        // With a signal, such as Ctrl-C, the user left, even if they pressed enter before: what's still being saved is
        // waited for, but nothing starts.
        let went_on = state.went_on;
        let mut left = PATIENCE;
        while (state.busy || !state.jobs.is_empty()) && !left.is_zero() {
            state = self.news.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
            left = end.saturating_duration_since(Instant::now());
        }
        let wrong = match &state.facts.failed {
            _ if left.is_zero() => Some("The last change may not be saved: see heel settings".to_owned()),
            Some((why, _)) => Some(why.clone()),
            None => None,
        };
        let status = match (state.facts.start, went_on) {
            (true, true) => 0,
            (true, false) => NOTHING,
            _ => i32::from(wrong.is_some()),
        };
        (wrong.map(|wrong| format!("heel: {wrong}")), status)
    }
}
