//! What herdr's own sidebar shows of the topics while the report runs.

use crate::herdr;
use crate::report::{mark, Facts, Report, Stage, Topic};
use crate::time::{now, span};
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
/// writes that. $need is on a lead that waits on the user, and $working on one that works. $first sorts
/// the agents list: what waits on the user is on top. $stage, a topic's stages as one short line, is for
/// configs from before $need. And workers are left out of the agents list.
pub struct Sidebar {
    report: Arc<Report>,
    socket: String,
    /// Held while this report is the one that sends.
    lock: Option<File>,
    sent: IndexMap<Place, Sent>,
    viewed: f64,
    asks: Asks,
}

/// What a place was sent last.
struct Sent {
    tokens: Value,
    /// When it was sent, and when it first was.
    at: f64,
    since: f64,
}

/// Which of the lines herdr's config asks for. The others aren't sent: each costs herdr a request every
/// few seconds.
#[derive(Clone, Copy, Default)]
struct Asks {
    working: bool,
    stage: bool,
}

impl Sidebar {
    pub fn start(report: Arc<Report>) {
        let Some(socket) = herdr::socket() else { return };
        let mut sidebar = Sidebar { report, socket, lock: None, sent: IndexMap::new(), viewed: 0.0, asks: Asks::default() };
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
        let now = now();
        let look = now - self.viewed > 60.0;
        let need = look && theme::mentions("$need");
        if look {
            self.asks = Asks { working: need && theme::mentions("$working"), stage: !need || theme::mentions("$stage") };
        }
        let lines = {
            let facts = self.report.facts();
            if facts.herdr_ok != Some(true) || facts.github_ok.is_none() {
                return Ok(1); // nothing to go by: old lines run out by themselves
            }
            lines(&facts, self.asks, now)
        };
        if look {
            self.viewed = now; // again now and then: herdr forgets it at a restart
            if need {
                view()?; // without the lines of sidebar.sh, the agents list stays the user's
            }
        }
        self.sent.retain(|place, _| lines.contains_key(place));
        for (place, tokens) in lines {
            let before = self.sent.get(&place);
            if !due(before, &tokens, now) {
                continue;
            }
            let since = before.filter(|before| before.tokens == tokens).map_or(now, |before| before.since);
            let error = tell(&place, &tokens)?;
            if error.is_some_and(|error| !error.ends_with("_not_found")) {
                return Ok(60); // a herdr without this request, most likely. Not found: that one was just closed
            }
            self.sent.insert(place, Sent { tokens, at: now, since });
        }
        Ok(1)
    }
}

/// Whether a place's tokens have to be sent now: they changed, or herdr would drop them soon. Cleared
/// ones only until herdr has dropped all from before: another project's report may still have sent its
/// $first for the same pane after they were cleared.
fn due(before: Option<&Sent>, tokens: &Value, now: f64) -> bool {
    let nothing = tokens.as_object().is_none_or(|tokens| tokens.values().all(Value::is_null));
    match before {
        None => !nothing,
        Some(before) if before.tokens != *tokens => true,
        Some(before) => now - before.at >= KEEP / 3.0 && !(nothing && now - before.since > KEEP),
    }
}

/// The tokens for each place.
fn lines(facts: &Facts, asks: Asks, now: f64) -> IndexMap<Place, Value> {
    // Of every agent, or a coordinator that asks something would be below the leads.
    let mut lines: IndexMap<Place, Value> =
        facts.blocked.iter().map(|pane| (("pane", pane.clone()), json!({"first": "1"}))).collect();
    for topic in &facts.topics {
        if let Some(place) = topic.place.as_ref().filter(|_| asks.stage) {
            lines.insert(("workspace", place.clone()), json!({"stage": line(facts, topic)}));
        }
        if let Some(pane) = &topic.pane {
            // Without its lead, a worker that waits shows as itself.
            let need = need(facts, topic);
            let working = working(topic, now).filter(|_| asks.working && need.is_none());
            // None for a lead that works: herdr puts what has no $first last, and that may also be an
            // agent that waits, on a machine without a report. Those two are sorted by their status.
            let first = if topic.blocked() { Some("1") } else { need.as_ref().map(|_| "2") };
            let mut tokens = json!({"need": need, "first": first});
            if asks.working {
                tokens["working"] = json!(working);
            }
            lines.insert(("pane", pane.clone()), tokens);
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
    let number = far.pull.map_or(String::new(), |pull| format!("#{pull} "));
    far.yours.then(|| format!("{number}for your review"))
}

/// For how long a lead has worked, by the minute: so its line changes once a minute at most.
fn working(topic: &Topic, now: f64) -> Option<String> {
    let age = now - topic.since;
    let working = || if age < 60.0 { "working".to_owned() } else { format!("working · {}", span(age)) };
    (topic.status.as_deref() == Some("working")).then(working)
}

fn line(facts: &Facts, topic: &Topic) -> String {
    let mut far = facts.far(topic);
    if far.pull.is_none() && !facts.github_read {
        far.stages = vec![Stage::Unknown; far.stages.len()]; // there may be one: the pane says so, a line can't
    }
    let dots: Vec<&str> = far.stages.iter().map(|stage| stage.dot()).collect();
    format!("{} {}{}", mark(topic.status.as_deref()), dots.join("─"), if far.yours { " YOUR REVIEW" } else { "" })
}

/// Have herdr's agents list show what waits on the user, and below it the leads that work.
fn view() -> io::Result<Option<String>> {
    ask(
        "agent.view.set",
        json!({"source": "co-herdr", "label": "active",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleared_tokens_are_sent_until_herdr_dropped_the_old_ones() {
        let (set, cleared) = (json!({"first": "1"}), json!({"first": null}));
        let sent = |tokens: &Value, at, since| Some(Sent { tokens: tokens.clone(), at, since });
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
