//! What becomes of what is written down about the turns of an agent when something happens to it, and whether it's sent back.

use crate::shared::turn::{comes_by_itself, Answer, By, How, Record, Role, Turn, Wait};
use serde_json::{json, Map, Value};
use std::time::Duration;

/// How much is kept of what it waits for.
const WHAT: usize = 200;
/// How many answers of the user are kept.
const ANSWERS: usize = 20;

/// Whom the hook runs for.
pub struct Who {
    /// Its name in herdr.
    pub agent: String,
    pub role: Role,
    pub pid: Option<i64>,
    /// When that process started, or "".
    pub began: String,
}

/// What Claude Code says has happened.
pub enum Event {
    Started(Source),
    Prompt(String),
    /// The user answered its questions: each with the answer.
    Answered(Vec<(String, String)>),
    /// It was closed, by the user or not.
    Ended {
        by_the_user: bool,
    },
    Over(Over),
}

/// How its process or its conversation began.
#[derive(PartialEq)]
pub enum Source {
    Startup,
    Clear,
    Resume,
    /// Such as after it was compacted.
    Other,
}

/// The end of a turn.
pub struct Over {
    pub how: How,
    pub why: Option<String>,
    /// Its own jobs that still run, and what it has scheduled.
    pub waits: Vec<Wait>,
    pub said: Option<String>,
}

/// What the hook does at the end.
#[derive(Debug, PartialEq)]
pub enum Then {
    Nothing,
    Say(Value),
    /// The agent goes on, as something has cut it off.
    Wake,
    /// That coordinator is brought back.
    Resume {
        name: String,
        pid: String,
    },
}

// --- What it's given ---

/// The words of a command, from a list in JSON. There are none in anything else.
pub fn words(list: &str) -> Vec<String> {
    serde_json::from_str(list).unwrap_or_default()
}

/// How long to wait before a look at a session that has just begun: two seconds if nothing else is said.
pub fn seconds(said: Option<&str>) -> Duration {
    said.and_then(|said| Duration::try_from_secs_f64(said.parse().ok()?).ok()).unwrap_or(Duration::from_secs(2))
}

/// What Claude Code gives the hook, or null if that can't be read. In a text that was cut in the middle of an emoji there is half of one,
/// such as \ud83d. serde refuses that, but the rest is fine.
pub fn read(input: &str) -> Value {
    serde_json::from_str(input).or_else(|_| serde_json::from_str(&without_halves(input))).unwrap_or_default()
}

/// That JSON with the sign for an unknown letter in place of each half.
fn without_halves(json: &str) -> String {
    let unit = |text: &str| u32::from_str_radix(text.strip_prefix("\\u")?.get(..4)?, 16).ok();
    let (mut new, mut rest) = (String::new(), json);
    while let Some(at) = rest.find('\\') {
        new.push_str(&rest[..at]);
        rest = &rest[at..];
        let long = match unit(rest) {
            Some(0xD800..=0xDBFF) if matches!(unit(&rest[6..]), Some(0xDC00..=0xDFFF)) => 12,
            Some(0xD800..=0xDFFF) => {
                new.push_str("\\ufffd");
                rest = &rest[6..];
                continue;
            }
            Some(_) => 6,
            None => 1 + rest[1..].chars().next().map_or(0, char::len_utf8), // as with \\ or \"
        };
        new.push_str(&rest[..long]);
        rest = &rest[long..];
    }
    new + rest
}

/// What happened, by what Claude Code gives the hook. None if nothing of that is written down, as with a subagent's.
pub fn event(input: &Value) -> Option<Event> {
    if !(input["agent_id"].is_null() || input["agent_id"] == false) {
        return None;
    }
    let over = |how, why: &Value| {
        // Such as "rate_limit".
        let why = (!why.is_null()).then(|| said(why));
        let last = input["last_assistant_message"].as_str().map(str::to_owned);
        Some(Event::Over(Over { how, why, waits: waits(input), said: last }))
    };
    match input["hook_event_name"].as_str()? {
        "SessionStart" => Some(Event::Started(match input["source"].as_str() {
            Some("startup") => Source::Startup,
            Some("clear") => Source::Clear,
            Some("resume") => Source::Resume,
            _ => Source::Other,
        })),
        "UserPromptSubmit" => Some(Event::Prompt(input["prompt"].as_str().unwrap_or_default().to_owned())),
        "PostToolUse" if input["tool_name"] == "AskUserQuestion" => Some(Event::Answered(answers(&input["tool_response"]))),
        "SessionEnd" => Some(Event::Ended { by_the_user: input["reason"] == "prompt_input_exit" }),
        "Stop" => over(How::Done, &Value::Null),
        "StopFailure" => over(How::Failed, &input["error"]),
        "Interrupt" => over(How::Stopped, &input["reason"]),
        _ => None,
    }
}

/// A text as it is, and anything else as its JSON.
fn said(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

/// What the user answered: several to one question can be chosen, and a note written to them.
fn answers(response: &Value) -> Vec<(String, String)> {
    let notes = &response["annotations"];
    let answer = |(question, answer): (&String, &Value)| {
        let chosen = answer.as_array().map(|all| all.iter().map(said).collect::<Vec<_>>().join(", "));
        let note = notes[question]["notes"].as_str().map(str::to_owned);
        let all = [Some(chosen.unwrap_or_else(|| said(answer))), note];
        (question.clone(), all.into_iter().flatten().collect::<Vec<_>>().join(" · "))
    };
    response["answers"].as_object().into_iter().flatten().map(answer).collect()
}

/// Its background jobs that still run, and what it has scheduled.
fn waits(input: &Value) -> Vec<Wait> {
    let list = |name: &str| input[name].as_array().into_iter().flatten();
    let running = list("background_tasks").filter(|task| task["status"] == "running").map(|task| {
        let called = ["command", "description", "name"].into_iter().find_map(|name| task[name].as_str());
        let kind = task["type"].as_str().map(str::to_owned);
        Wait { r#type: kind, what: Some(kept(called.unwrap_or_default())), ..Wait::default() }
    });
    let scheduled = list("session_crons").map(|cron| Wait {
        r#type: Some("cron".to_owned()),
        what: Some(kept(cron["prompt"].as_str().unwrap_or_default())),
        once: cron["recurring"] == false,
        ..Wait::default()
    });
    running.chain(scheduled).collect()
}

/// As much of a text as is kept of what it waits for.
fn kept(text: &str) -> String {
    text.chars().take(WHAT).collect()
}

fn is_scheduled(wait: &Wait) -> bool {
    wait.r#type.as_deref() == Some("cron")
}

// --- What becomes of the record ---

impl Who {
    /// Whether that was written down for the process that it is now.
    fn is_in(&self, record: &Record) -> bool {
        self.pid.is_some() && record.pid == self.pid && record.pid_began.as_deref() == Some(&self.began)
    }
}

/// The record after that event.
pub fn after(record: &mut Record, who: &Who, session: Option<&str>, event: &Event, now: f64) {
    let is_same = who.is_in(record);
    (record.agent, record.role) = (Some(who.agent.clone()), Some(who.role.clone()));
    (record.pid, record.pid_began) = (who.pid, Some(who.began.clone()));
    if let Some(session) = session {
        record.session = Some(session.to_owned());
    }
    match event {
        Event::Started(source) => started(record, source, is_same, now),
        Event::Prompt(text) => prompted(record, &who.role, text, now),
        Event::Answered(answers) => {
            let new = |(question, answer): &(String, String)| Answer {
                at: Some(now),
                question: Some(question.clone()),
                answer: Some(answer.clone()),
                ..Answer::default()
            };
            record.answers.extend(answers.iter().map(new));
            record.answers.drain(..record.answers.len().saturating_sub(ANSWERS));
        }
        Event::Ended { by_the_user: true } => {
            if let Some(turn) = &mut record.turn {
                turn.left = Some(now);
            }
        }
        Event::Over(over) => ended(record, over, now),
        Event::Ended { .. } => {}
    }
}

/// Another conversation: nothing of the one before counts.
fn forgets(record: &mut Record) {
    (record.turn, record.handover, record.owed, record.asked, record.cut) = (None, None, false, None, None);
}

fn started(record: &mut Record, source: &Source, is_same: bool, now: f64) {
    match source {
        Source::Startup => {
            // Not if a prompt of this very process came first, as start-lead.sh sends the brief right after the start.
            if !(is_same && record.turn.as_ref().is_some_and(|turn| turn.ended.is_none())) {
                forgets(record);
            }
        }
        Source::Clear => {
            forgets(record);
            record.user_wrote = Some(now);
        }
        Source::Resume => resumed(record, now),
        Source::Other => {}
    }
}

/// Its background jobs ended with its process: if it waited for one of them, nothing would ever wake it. What comes again and again
/// goes on, unless the user closed it: that stops it. What comes once can be lost, as a wake-up of /loop is. What was cut goes on by
/// itself, if it was asked for, and the user has not written since. Nor does one that was closed, however often it is started again
/// before its next turn.
fn resumed(record: &mut Record, now: f64) {
    let given = record.handover.as_ref().map(|handover| handover.turn);
    let Some(turn) = &mut record.turn else { return };
    let left = turn.left.is_some();
    let goes_on = |wait: &&Wait| !left && is_scheduled(wait);
    let on: Vec<Wait> = turn.waits.iter().filter(goes_on).cloned().collect();
    let waited = turn.is_done() && (on != turn.waits || on.iter().any(|wait| wait.once)) && given != Some(turn.n);
    if turn.ended.is_none() || turn.how == Some(How::Died) || waited {
        (turn.ended, turn.how) = (Some(now), Some(How::Cut));
    }
    turn.waits = on;
    record.cut = (turn.how == Some(How::Cut) && record.owed && !left).then_some(now);
}

/// Who wrote that: what isn't known to be from someone else is the user's. The hook gets only the text. What Claude Code itself types
/// goes by how it begins, or, for what the agent has scheduled, by being the same as in its list at the end of the turn before.
fn writer(role: &Role, prompt: &str, is_scheduled: bool) -> By {
    let (text, more) = unpasted(prompt);
    let begins = |starts: &[&str]| starts.iter().any(|start| text.trim_start().starts_with(start));
    // Words typed after something pasted are always from the user: a prompt sent through herdr has none.
    if !more.trim().is_empty() {
        By::User
    } else if begins(&["From the coordinator:"]) {
        By::Coordinator
    } else if begins(&[
        "<task-notification",
        "<agent-message",
        "<system-reminder",
        "<<autonomous-loop",
        "Another Claude session sent",
        "Your claude.ai usage limit has reset",
        "Your claude.ai usage is available again",
    ]) || is_scheduled
    {
        By::Itself
    } else if *role == Role::Worker && begins(&["From your lead:", "You are a worker of "]) {
        By::Lead
    } else {
        By::User
    }
}

/// Without the tag that Claude Code puts before a long text, as that counts as pasted, and what is typed after it.
fn unpasted(prompt: &str) -> (&str, &str) {
    let tag = prompt.trim_start().strip_prefix("<pasted_content");
    let Some((_, text)) = tag.and_then(|rest| rest.split_once('>')) else { return (prompt, "") };
    let end = prompt.rmatch_indices("</pasted_content").find_map(|(at, _)| prompt[at..].split_once('>'));
    (text.trim_start(), end.map_or("", |(_, more)| more))
}

fn prompted(record: &mut Record, role: &Role, prompt: &str, now: f64) {
    let waits = record.turn.iter().flat_map(|turn| &turn.waits);
    let scheduled: Vec<Wait> = waits.filter(|wait| is_scheduled(wait)).cloned().collect();
    let text = kept(unpasted(prompt).0);
    let came: Vec<&Wait> = scheduled.iter().filter(|wait| wait.what.as_deref() == Some(&text)).collect();
    let by = writer(role, prompt, !came.is_empty());
    match &mut record.turn {
        Some(turn) if turn.ended.is_none() => {
            if by != By::Itself {
                (turn.by, turn.due) = (Some(by.clone()), false);
            }
        }
        turn => {
            let n = turn.as_ref().and_then(|turn| turn.n).unwrap_or(0) + 1;
            let due = came.iter().any(|wait| !wait.once);
            let new = Turn { n: Some(n), by: Some(by.clone()), began: Some(now), due, waits: scheduled, ..Turn::default() };
            *turn = Some(new);
        }
    }
    record.cut = None;
    match by {
        By::Coordinator => {
            (record.owed, record.asked, record.handover, record.ordered) = (true, None, None, Some(now));
            record.answers.clear();
        }
        By::Lead => (record.owed, record.ordered) = (true, Some(now)),
        By::User => (record.owed, record.user_wrote) = (false, Some(now)),
        By::Itself | By::Other(_) => {}
    }
}

fn ended(record: &mut Record, over: &Over, now: f64) {
    let new = || Turn { n: Some(1), by: Some(By::Itself), began: Some(now), ..Turn::default() };
    let turn = record.turn.get_or_insert_with(new);
    (turn.ended, turn.how, turn.why) = (Some(now), Some(over.how.clone()), over.why.clone());
    (turn.waits, turn.said) = (over.waits.clone(), over.said.clone());
    if let Some(handover) = record.handover.as_mut().filter(|handover| handover.turn == turn.n) {
        handover.said.clone_from(&turn.said);
    }
    if record.role == Some(Role::Worker) && over.how == How::Done && over.waits.is_empty() {
        record.owed = false;
    }
}

// --- What it answers ---

/// Whether the coordinator could still wait for something at the end of this turn, whatever the branch is at: it asked for something,
/// and the lead wasn't sent back for that, or has handed over since it was. Not while the next turn comes by itself.
pub fn may_owe(record: &Record, over: &Over) -> bool {
    let turn = record.turn.as_ref().and_then(|turn| turn.n);
    let given = record.handover.as_ref().and_then(|handover| handover.turn);
    let once_more = |asked: i64| turn != Some(asked) && given.is_some_and(|given| given >= asked);
    // Not by stop_hook_active, which is also true for a turn that a hook began, as after a restart.
    over.how == How::Done
        && !comes_by_itself(&over.waits)
        && record.owed
        && record.pid.is_some()
        && record.asked.is_none_or(once_more)
}

/// Whether the lead is sent back at the end of this turn, given the commit that its branch is at, or "": it hasn't handed over in it.
/// But not each time that a schedule of its own begins one, without a new commit.
pub fn is_sent_back(record: &Record, over: &Over, head: &str) -> bool {
    let is_due = record.turn.as_ref().is_some_and(|turn| turn.due);
    let is_new = record.handover.as_ref().is_none_or(|handover| !handover.is_at(head));
    may_owe(record, over) && record.gave(head).is_none() && (is_new || !is_due)
}

/// How it has the turn go on, with that note.
pub fn sends_back(note: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "Stop", "additionalContext": note}})
}

/// All answers as one, as Claude Code reads only one.
pub fn as_one(answers: &[Value]) -> Option<Value> {
    let mut all = Map::new();
    for answer in answers {
        all.extend(answer.as_object().cloned().unwrap_or_default());
    }
    let said: Vec<&str> = answers.iter().filter_map(|answer| answer["systemMessage"].as_str()).collect();
    if !said.is_empty() {
        all.insert("systemMessage".to_owned(), json!(said.join("\n")));
    }
    (!all.is_empty()).then_some(Value::Object(all))
}
