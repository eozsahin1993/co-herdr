//! What herdr's own sidebar shows of the topics while the report runs.

use crate::herdr;
use crate::report::{mark, Facts, Report, Stage, Topic, STAGES};
use crate::time::now;
use crate::{state, theme};
use indexmap::IndexMap;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{create_dir_all, File};
use std::os::fd::AsRawFd;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;
use std::{io, thread};

/// Seconds herdr keeps a line that isn't sent again.
const KEEP: f64 = 15.0;

/// A pane or a workspace, by its id.
type Place = (&'static str, String);

/// The report sends tokens that herdr shows only if its config asks for them: see sidebar.sh, which
/// writes that. $need is on a lead that waits on the user, and $first sorts the agents list: what waits
/// on the user is on top. $stage, a topic's stages as one short line, is for configs from before $need.
/// And workers are left out of the agents list.
pub struct Sidebar {
    report: Arc<Report>,
    socket: String,
    /// Held while this report is the one that sends.
    lock: Option<File>,
    /// What each place was sent last, and when.
    sent: IndexMap<Place, (Value, f64)>,
    viewed: f64,
}

impl Sidebar {
    pub fn start(report: Arc<Report>) {
        let Some(socket) = herdr::socket() else { return };
        let mut sidebar = Sidebar { report, socket, lock: None, sent: IndexMap::new(), viewed: 0.0 };
        thread::spawn(move || loop {
            // Odd data must not end the thread, as in every().
            let turn = catch_unwind(AssertUnwindSafe(|| if sidebar.mine()? { sidebar.send() } else { Ok(5) }));
            thread::sleep(Duration::from_secs(turn.unwrap_or(Ok(5)).unwrap_or(5)));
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
    fn send(&mut self) -> io::Result<u64> {
        let lines = {
            let facts = self.report.facts();
            if facts.herdr_ok != Some(true) || facts.github_ok.is_none() {
                return Ok(1); // nothing to go by: old lines run out by themselves
            }
            lines(&facts)
        };
        let now = now();
        if now - self.viewed > 60.0 {
            self.viewed = now; // again now and then: herdr forgets it at a restart
            if theme::mentions("$need") {
                view()?; // without the lines of sidebar.sh, the agents list stays the user's
            }
        }
        self.sent.retain(|place, _| lines.contains_key(place));
        for (place, tokens) in lines {
            let fine = match self.sent.get(&place) {
                Some((before, at)) => *before == tokens && now - at < KEEP / 3.0,
                None => tokens.as_object().is_none_or(|tokens| tokens.values().all(Value::is_null)),
            };
            if fine {
                continue;
            }
            let error = tell(&place, &tokens)?;
            if error.is_some_and(|error| !error.ends_with("_not_found")) {
                return Ok(60); // a herdr without this request, most likely. Not found: that one was just closed
            }
            self.sent.insert(place, (tokens, now));
        }
        Ok(1)
    }
}

/// The tokens for each place.
fn lines(facts: &Facts) -> IndexMap<Place, Value> {
    // Of every agent, or a coordinator that asks something would be below the leads.
    let mut lines: IndexMap<Place, Value> =
        facts.blocked.iter().map(|pane| (("pane", pane.clone()), json!({"first": "1"}))).collect();
    for topic in &facts.topics {
        if let Some(place) = &topic.place {
            lines.insert(("workspace", place.clone()), json!({"stage": line(facts, topic)}));
        }
        if let Some(pane) = &topic.pane {
            // Without its lead, a worker that waits shows as itself.
            let need = need(facts, topic);
            let first = if topic.blocked() { Some("1") } else { need.as_ref().map(|_| "2") };
            lines.insert(("pane", pane.clone()), json!({"need": need, "first": first}));
            lines.extend(topic.worker_panes.iter().map(|pane| (("pane", pane.clone()), json!({"role": "worker"}))));
        }
    }
    lines
}

/// What a lead waits on the user for, short enough for a narrow sidebar.
fn need(facts: &Facts, topic: &Topic) -> Option<String> {
    if topic.blocked() {
        let what = match () {
            () if topic.stuck => "worker waits on you",
            () if topic.doing.starts_with("asks: ") => "asks you a question",
            () => "waits on you",
        };
        return Some(what.to_owned());
    }
    let far = facts.far(topic);
    far.pull.filter(|_| far.yours).map(|pull| format!("#{pull} for your review"))
}

fn line(facts: &Facts, topic: &Topic) -> String {
    let mut far = facts.far(topic);
    if far.pull.is_none() && !facts.github_read {
        far.stages = vec![Stage::Unknown; STAGES.len()]; // there may be one: the pane says so, a line can't
    }
    let dots: Vec<&str> = far.stages.iter().map(|stage| stage.dot()).collect();
    format!("{} {}{}", mark(topic.status.as_deref()), dots.join("─"), if far.yours { " YOUR REVIEW" } else { "" })
}

/// Have herdr's agents list show only what waits on the user, on top what does so most.
fn view() -> io::Result<Option<String>> {
    ask(
        "agent.view.set",
        json!({"source": "co-herdr", "label": "need you",
            "sort": [{"field": {"token": "first"}}, {"field": "attention", "order": "desc"}],
            "filter": {"op": "all", "filters": [
                {"op": "not", "filter": {"op": "eq", "field": {"token": "role"}, "value": "worker"}},
                // By its status too: on another machine there may be no report to send $first.
                {"op": "any", "filters": [{"op": "exists", "field": {"token": "first"}},
                                          {"op": "eq", "field": "status", "value": "blocked"}]}]}}),
    )
}

fn tell((kind, id): &Place, tokens: &Value) -> io::Result<Option<String>> {
    // The source keeps the project's old name: herdr would show the stage of one from before twice.
    let mut params = json!({"source": "herdr-coord", "tokens": tokens, "ttl_ms": KEEP as u64 * 1000});
    params[format!("{kind}_id")] = json!(id);
    ask(&format!("{kind}.report_metadata"), params)
}

/// Returns herdr's error code, if any.
fn ask(method: &str, params: Value) -> io::Result<Option<String>> {
    Ok(herdr::ask(method, params)?["error"]["code"].as_str().map(str::to_owned))
}
