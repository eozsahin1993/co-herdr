//! What herdr's own sidebar shows of the topics while the report runs.

use crate::draw::fit;
use crate::herdr;
use crate::report::{mark, Facts, Report, Stage, Topic, Turn};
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

/// The columns of a row in the agents list that no name has: its edges, the dot, herdr's " · ", and the bar that a
/// long list scrolls by.
const AROUND: i64 = 8;
/// What the project has at least, so that it's still known beside a long name.
const LEAST: i64 = 4;

/// A pane or a workspace, by its id.
type Place = (&'static str, String);

/// The report sends what herdr shows only if its config asks for it: see sidebar.sh, which writes that.
/// What an agent waits on the user for goes out as herdr's words for its status, for the config's
/// state_text: herdr writes those in the color of the status, so they follow its theme, also on another
/// computer with a theme of its own. The color of a token is fixed in the config. $working is on a lead
/// that works, and $first sorts the agents list: what waits on the user is on top. Workers are left out of it.
/// $project is behind the lead's name, as the list has the leads of all projects.
/// Configs from before that have $need, in fixed colors, and older ones $stage, a topic's stages as one short line.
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
    stage: bool,
    /// The sidebar's width, if the project is asked for.
    project: Option<i64>,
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
        let mut ours = false;
        if look {
            // In quotes, as the new lines have the old word in a comment.
            let (need, working) = (theme::mentions("\"$need\""), theme::mentions("$working"));
            let words = !need && working && theme::mentions("state_text");
            ours = need || words;
            let project = theme::mentions("\"$project\"").then(theme::sidebar_width);
            self.asks = Asks { words, working: ours && working, stage: !ours || theme::mentions("$stage"), project };
        }
        let lines = {
            let facts = self.report.facts();
            if facts.herdr_ok != Some(true) || facts.github_ok.is_none() {
                return Ok(1); // nothing to go by: old lines run out by themselves
            }
            lines(&facts, &self.report.project, self.asks, now)
        };
        if look {
            self.viewed = now; // again now and then: herdr forgets it at a restart
            if ours {
                view()?; // without the lines of sidebar.sh, the agents list stays the user's
            }
        }
        self.sent.retain(|place, _| lines.contains_key(place));
        for (place, told) in lines {
            let before = self.sent.get(&place);
            if !due(before, &told, now) {
                continue;
            }
            let since = before.filter(|before| before.told == told).map_or(now, |before| before.since);
            let error = tell(&place, &told)?;
            if error.is_some_and(|error| !error.ends_with("_not_found")) {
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
fn lines(facts: &Facts, project: &str, asks: Asks, now: f64) -> IndexMap<Place, Value> {
    // Of every agent, or a coordinator that asks something would be below the leads. Nothing of its words: it
    // may be in another project, whose report runs too and has the same source.
    let mut lines: IndexMap<Place, Value> =
        facts.blocked.iter().map(|pane| (("pane", pane.clone()), json!({"tokens": {"first": "1"}}))).collect();
    for topic in &facts.topics {
        if let Some(place) = topic.place.as_ref().filter(|_| asks.stage) {
            lines.insert(("workspace", place.clone()), json!({"tokens": {"stage": line(facts, topic)}}));
        }
        if let Some(pane) = &topic.pane {
            // Without its lead, a worker that waits shows as itself.
            let need = need(facts, topic);
            let working = working(topic, now).filter(|_| asks.working && need.is_none());
            // None for a lead that works: herdr puts what has no $first last, and that may also be an
            // agent that waits, on a machine without a report. Those two are sorted by their status.
            let first = if topic.blocked() { Some("1") } else { need.as_ref().map(|_| "2") };
            let mut tokens = if asks.words { json!({"first": first}) } else { json!({"need": need, "first": first}) };
            if asks.working {
                tokens["working"] = json!(working);
            }
            let words = |statuses: &[&str]| statuses.iter().map(|&status| (status.to_owned(), json!(need))).collect::<Value>();
            let asker = topic.asker.as_ref().filter(|_| asks.words);
            if asker.is_some() {
                tokens["first"] = Value::Null; // the worker is on the list instead
            }
            // Only of those on the list: herdr gets a request every few seconds for each agent that has a token.
            let add_project = |tokens: &mut Value| {
                if let Some(width) = asks.project {
                    let listed = !tokens["first"].is_null() || !tokens["working"].is_null();
                    tokens["project"] = json!(listed.then(|| beside(&topic.name, project, width)));
                }
            };
            add_project(&mut tokens);
            let says = (asks.words && need.is_some() && asker.is_none())
                .then(|| words(if topic.blocked() { &["blocked"] } else { &["idle", "done"] }));
            lines.insert(("pane", pane.clone()), ours(tokens, says));
            let worker = ours(json!({"role": "worker"}), None);
            lines.extend(topic.worker_panes.iter().map(|pane| (("pane", pane.clone()), worker.clone())));
            if let Some(asker) = asker {
                // It has the name of its topic there, and is red, as its lead isn't. A click on it is at the question.
                let mut tokens = json!({"first": "1", "role": null});
                add_project(&mut tokens);
                let told = ours(tokens, Some(words(&["blocked"])));
                lines.insert(("pane", asker.clone()), told);
            }
        }
    }
    lines
}

/// The project's name, in what a lead's own leaves of the sidebar. herdr cuts all names of a row alike, so it
/// would shorten the lead's for it.
fn beside(name: &str, project: &str, width: i64) -> String {
    let room = (width - AROUND - fit(name, i64::MAX).1).max(LEAST);
    if fit(project, room).0 == project {
        return project.to_owned();
    }
    format!("{}…", fit(project, room - 1).0)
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
    (far.turn == Some(Turn::You)).then(|| format!("{number}for your review"))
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
    format!(
        "{} {}{}",
        mark(topic.status.as_deref()),
        dots.join("─"),
        if far.turn == Some(Turn::You) { " YOUR REVIEW" } else { "" }
    )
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

fn tell((kind, id): &Place, told: &Value) -> io::Result<Option<String>> {
    let mut params = told.clone();
    // The source keeps the project's old name: herdr would show the stage of one from before twice.
    params["source"] = json!("herdr-coord");
    params["ttl_ms"] = json!(KEEP as u64 * 1000);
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
    fn the_project_has_what_the_leads_name_leaves() {
        assert_eq!(beside("fix-login-timeout", "website", 32), "website");
        assert_eq!(beside("fix-login-timeout", "website", 31), "websi…");
        assert_eq!(beside("fix-login-timeout", "website", 28), "web…");
        assert_eq!(beside("fix-a-much-longer-name", "website", 32), "web…");
        assert_eq!(beside("fix-a-much-longer-name", "shop", 32), "shop");
        assert_eq!(beside("fix-login-timeout", "日本語日本語", 31), "日本…");
    }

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
