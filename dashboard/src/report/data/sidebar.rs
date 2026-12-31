//! What herdr's own sidebar shows of the topics while the report runs.

use crate::ask::{herdr, Failed, Result, Why};
use crate::report::logic::facts::Side;
use crate::report::logic::topics::Known;
use crate::report::Report;
use crate::shown::Shown;
use crate::state;
use crate::system::{again, Breaks};
use crate::time::now;
use indexmap::IndexMap;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{create_dir_all, File};
use std::io;
use std::os::fd::AsRawFd;
use std::sync::Arc;

/// Seconds herdr keeps a line that isn't sent again.
const KEEP: f64 = 15.0;

/// A pane or a workspace, by its id.
type Id = (&'static str, String);

/// What the sidebar says of something, in words. The view's: ../mod.rs hands it over.
pub type Words = fn(&Side) -> String;

/// The report sends what herdr shows only if its config asks for it: see sidebar.sh, which writes that.
/// What an agent waits on the user for goes out as herdr's words for its status, for the config's
/// state_text: herdr writes those in the color of the status, so they follow its theme, also on another
/// computer with a theme of its own. The color of a token is fixed in the config. So $stuck
/// is one, as herdr has no status that is red but the one that waits on the user. $working is on a lead that works, and $first sorts
/// the agents list: what waits on the user is on top, and below that what the coordinator has to go on with, as its lead has handed it
/// over, the stuck ones first. Workers are left out of it.
/// $project is behind the lead's name, as the list has the leads of all projects.
/// Configs from before that have $need, in fixed colors, and older ones $stage, a topic's stages as one short line.
pub struct Sidebar {
    report: Arc<Report>,
    words: Words,
    socket: String,
    /// Held while this report is the one that sends.
    lock: Option<File>,
    sent: IndexMap<Id, Sent>,
    viewed: f64,
    asks: Asks,
}

/// What a place was sent last.
struct Sent {
    /// Its tokens, and its words for each status, or that it has none.
    told: Value,
    /// When it was sent, and when it first was.
    at: f64,
    since: f64,
}

/// Which of the lines herdr's config asks for. The others aren't sent: each costs herdr a request every
/// few seconds.
#[derive(Clone, Copy, Default)]
struct Asks {
    /// The words for the status, and not $need.
    words: bool,
    working: bool,
    stuck: bool,
    stage: bool,
    /// The sidebar's width, if the project is asked for.
    project: Option<i64>,
}

impl Sidebar {
    pub fn start(report: Arc<Report>, words: Words) {
        let Some(socket) = herdr::socket() else { return };
        let mut sidebar =
            Sidebar { report, words, socket, lock: None, sent: IndexMap::new(), viewed: 0.0, asks: Asks::default() };
        // Hidden or not: herdr's sidebar is there all the same.
        let mut breaks = Breaks::default();
        again(&Arc::new(Shown::new()), (5, 5), move || {
            let wait = breaks.watch(|| if sidebar.mine().unwrap_or(false) { sidebar.send().unwrap_or(5) } else { 5 });
            sidebar.report.known().sidebar_broke = breaks.again();
            (wait.unwrap_or(5), wait.unwrap_or(5))
        });
    }

    /// Whether this report is the one that sends: a repo can have several coordinators, each with a
    /// report. The system frees the lock when its report ends, and another one takes over.
    fn mine(&mut self) -> io::Result<bool> {
        if self.lock.is_none() {
            let repo = self.report.common.as_deref().unwrap_or_default();
            let key = Sha256::digest(format!("{}\n{repo}", self.socket));
            let key: String = key.iter().take(6).map(|byte| format!("{byte:02x}")).collect();
            create_dir_all(state())?;
            let lock = File::create(state().join(format!("sidebar-{key}.lock")))?;
            // SAFETY: a descriptor that stays open during the call.
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Ok(false);
            }
            self.lock = Some(lock);
        }
        Ok(true)
    }

    /// Send each line that changed, or that herdr would drop soon. Returns the seconds to wait.
    fn send(&mut self) -> Result<u64> {
        let now = now();
        let look = now - self.viewed > 60.0;
        let mut ours = false;
        if look {
            // In quotes, as the new lines have the old word in a comment.
            let (need, working) = (herdr::mentions("\"$need\""), herdr::mentions("$working"));
            let words = !need && working && herdr::mentions("state_text");
            ours = need || words;
            let project = herdr::mentions("\"$project\"").then(herdr::sidebar_width);
            let stuck = words && herdr::mentions("\"$stuck\"");
            self.asks = Asks { words, working: ours && working, stuck, stage: !ours || herdr::mentions("$stage"), project };
        }
        let lines = {
            let known = self.report.known();
            if known.herdr_ok != Some(true) || known.github_ok.is_none() {
                return Ok(1); // nothing to go by: old lines run out by themselves
            }
            lines(&known, &self.report.project, self.asks, now, self.words)
        };
        if look {
            self.viewed = now; // again now and then: herdr forgets it at a restart
            if ours {
                refused(view())?; // without the lines of sidebar.sh, the agents list stays the user's
            }
        }
        self.sent.retain(|place, _| lines.contains_key(place));
        for (place, told) in lines {
            let before = self.sent.get(&place);
            if !due(before, &told, now) {
                continue;
            }
            let since = before.filter(|before| before.told == told).map_or(now, |before| before.since);
            if refused(tell(&place, &told))?.is_some_and(|code| !code.ends_with("_not_found")) {
                return Ok(60); // a herdr without this request, most likely. Not found: that one was just closed
            }
            self.sent.insert(place, Sent { told, at: now, since });
        }
        Ok(1)
    }
}

/// Whether a place has to be told now: something changed, or herdr would drop it soon. Cleared
/// ones only until herdr has dropped all from before: another project's report may still have sent its
/// $first for the same pane after they were cleared.
fn due(before: Option<&Sent>, told: &Value, now: f64) -> bool {
    let nothing = told["state_labels"].is_null() && told["tokens"].as_object().is_none_or(|all| all.values().all(Value::is_null));
    match before {
        None => !nothing,
        Some(before) if before.told != *told => true,
        Some(before) => now - before.at >= KEEP / 3.0 && !(nothing && now - before.since > KEEP),
    }
}

/// What an agent of this report's topics is told: also that it has no words, so that those from before go.
fn ours(tokens: Value, words: Option<Value>) -> Value {
    match words {
        Some(words) => json!({"tokens": tokens, "state_labels": words}),
        None => json!({"tokens": tokens, "clear_state_labels": true}),
    }
}

/// What each place is told: its `tokens`, and in `state_labels` its words for a status.
fn lines(known: &Known, project: &str, asks: Asks, now: f64, words: Words) -> IndexMap<Id, Value> {
    // Of every agent, or a coordinator that asks something would be below the leads. Nothing of its words: it
    // may be in another project, whose report runs too and has the same source.
    let mut lines: IndexMap<Id, Value> =
        known.blocked.iter().map(|pane| (("pane", pane.clone()), json!({"tokens": {"first": "1"}}))).collect();
    for topic in &known.topics {
        if let Some(place) = topic.place.as_ref().filter(|_| asks.stage) {
            lines.insert(
                ("workspace", place.clone()),
                json!({"tokens": {"stage": words(&Side::Far(topic.status.as_deref(), &known.far_for_sidebar(topic)))}}),
            );
        }
        if let Some(pane) = &topic.pane {
            // Without its lead, a worker that waits shows as itself.
            let need = known.need(topic).map(|need| words(&Side::Need(need)));
            let works = asks.working && need.is_none() && topic.status.as_deref() == Some("working");
            let working = works.then(|| words(&Side::Working(now - topic.since)));
            // None for a lead that works: herdr puts what has no $first last, and that may also be an
            // agent that waits, on a machine without a report. Those two are sorted by their status.
            // Not in the color of $need, which stands for what waits on the user, and only with a status that has words of ours.
            let has_words = asks.words && matches!(topic.status.as_deref(), Some("idle" | "done"));
            let ready = known.ready(topic).filter(|_| has_words && need.is_none()).map(|ready| words(&ready));
            let stuck = known.stuck(topic).filter(|_| asks.stuck && need.is_none()).map(|stuck| words(&stuck));
            let first = match () {
                () if topic.blocked() => Some("1"),
                () if need.is_some() => Some("2"),
                () if stuck.is_some() => Some("3"),
                () => ready.as_ref().map(|_| "4"),
            };
            let mut tokens = if asks.words { json!({"first": first}) } else { json!({"need": need, "first": first}) };
            if asks.working {
                tokens["working"] = json!(working);
            }
            if asks.stuck {
                tokens["stuck"] = json!(stuck);
            }
            let says = need.or(ready);
            let labels = |statuses: &[&str]| statuses.iter().map(|&status| (status.to_owned(), json!(says))).collect::<Value>();
            let asker = topic.asker.as_ref().filter(|_| asks.words);
            if asker.is_some() {
                tokens["first"] = Value::Null; // the worker is on the list instead
            }
            // Only of those on the list: herdr gets a request every few seconds for each agent that has a token.
            let add_project = |tokens: &mut Value| {
                if let Some(width) = asks.project {
                    let listed = !tokens["first"].is_null() || !tokens["working"].is_null();
                    tokens["project"] = json!(listed.then(|| words(&Side::Project { project, name: &topic.name, width })));
                }
            };
            add_project(&mut tokens);
            let told = (asks.words && says.is_some() && asker.is_none())
                .then(|| labels(if topic.blocked() { &["blocked"] } else { &["idle", "done"] }));
            lines.insert(("pane", pane.clone()), ours(tokens, told));
            let worker = ours(json!({"role": "worker"}), None);
            lines.extend(topic.worker_panes.iter().map(|pane| (("pane", pane.clone()), worker.clone())));
            if let Some(asker) = asker {
                // It has the name of its topic there, and is red, as its lead isn't. A click on it is at the question.
                let mut tokens = json!({"first": "1", "role": null});
                add_project(&mut tokens);
                let told = ours(tokens, Some(labels(&["blocked"])));
                lines.insert(("pane", asker.clone()), told);
            }
        }
    }
    lines
}

/// herdr's code for it if it said no. Fails if it said nothing.
fn refused(answer: Result<Value>) -> Result<Option<String>> {
    match answer {
        Ok(_) => Ok(None),
        Err(Failed { why: Why::Refused(code, _), .. }) => Ok(Some(code)),
        Err(failed) => Err(failed),
    }
}

/// Have herdr's agents list show what waits on the user, below it what was handed over, and then the leads that work.
fn view() -> Result<Value> {
    herdr::ask(
        "agent.view.set",
        json!({"source": "heel", "label": "active",
            "sort": [{"field": {"token": "first"}}, {"field": "attention", "order": "desc"}],
            "filter": {"op": "all", "filters": [
                {"op": "not", "filter": {"op": "eq", "field": {"token": "role"}, "value": "worker"}},
                // Only what lines() gives one of these, so no coordinator that works.
                // By its status too: on another machine there may be no report to send $first.
                {"op": "any", "filters": [{"op": "exists", "field": {"token": "first"}},
                                          {"op": "exists", "field": {"token": "working"}},
                                          {"op": "eq", "field": "status", "value": "blocked"}]}]}}),
    )
}

fn tell((kind, id): &Id, told: &Value) -> Result<Value> {
    let mut params = told.clone();
    params["source"] = json!("heel");
    params["ttl_ms"] = json!(KEEP as u64 * 1000);
    params[format!("{kind}_id")] = json!(id);
    herdr::ask(&format!("{kind}.report_metadata"), params)
}

#[cfg(test)]
#[path = "../tests/sidebar.rs"]
mod in_a_world;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleared_tokens_are_sent_until_herdr_dropped_the_old_ones() {
        let (set, cleared) = (json!({"tokens": {"first": "1"}}), json!({"tokens": {"first": null}}));
        let words = json!({"tokens": {"first": null}, "state_labels": {"idle": "#7 for your review"}});
        let sent = |told: &Value, at, since| Some(Sent { told: told.clone(), at, since });
        assert!(due(None, &words, 100.0) && due(sent(&words, 100.0, 50.0).as_ref(), &words, 105.0));
        assert!(due(sent(&words, 100.0, 50.0).as_ref(), &cleared, 101.0));
        assert!(due(None, &set, 100.0));
        assert!(!due(None, &cleared, 100.0));
        assert!(due(sent(&set, 100.0, 50.0).as_ref(), &cleared, 101.0));
        assert!(!due(sent(&set, 100.0, 50.0).as_ref(), &set, 104.0));
        assert!(due(sent(&set, 100.0, 50.0).as_ref(), &set, 105.0));
        assert!(!due(sent(&cleared, 100.0, 100.0).as_ref(), &cleared, 104.0));
        assert!(due(sent(&cleared, 100.0, 100.0).as_ref(), &cleared, 105.0));
        assert!(!due(sent(&cleared, 111.0, 100.0).as_ref(), &cleared, 116.0));
    }
}
