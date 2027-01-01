//! What becomes of what is written down about the turns of an agent when something happens to it, and whether it's sent back.

use crate::shared::turn::{comes_by_itself, Answer, By, How, Order, Record, Role, Turn, Wait};
use crate::time::clock;
use serde_json::{json, Map, Value};
use std::cmp::Reverse;
use std::collections::HashSet;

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

/// The record after that event. If the agent can be given something along with it, that's what it was told and hasn't read: then this says
/// it, and a turn that would be over goes on.
pub fn after(record: &mut Record, who: &Who, session: Option<&str>, event: &Event, now: f64) -> Vec<Word> {
    let is_same = who.is_in(record);
    (record.agent, record.role) = (Some(who.agent.clone()), Some(who.role.clone()));
    (record.pid, record.pid_began) = (who.pid, Some(who.began.clone()));
    if let Some(session) = session {
        let last = record.session.replace(session.to_owned()).filter(|last| !last.is_empty());
        record.sessions_before.extend(last);
        let mut seen = HashSet::from([session.to_owned()]);
        record.sessions_before.retain(|one| seen.insert(one.clone()));
    }
    let mut given = vec![];
    match event {
        Event::Started(source) => started(record, source, is_same, now),
        Event::Prompt(text) => {
            let came = comes(record, &who.role, text, now);
            let is_told = came.is_some();
            let (by, along) = came.unwrap_or_else(|| {
                let by = writer(&who.role, text, !due(record, text).is_empty());
                let word = if by == By::Itself { Word::Own } else { Word::Prompt };
                (by, Some(word))
            });
            given = gives(record, &who.role, along, now);
            // One that is from nobody brings what it's given: the turn is about that.
            let new = given.iter().rev().find_map(|word| if let Word::New(_, text) = word { Some(text) } else { None });
            let (by, is_told) = match new {
                Some(new) if by == By::Itself => (writer(&who.role, begin(new), false), true),
                _ => (by, is_told),
            };
            prompted(record, text, by, is_told, now);
        }
        Event::Answered(answers) => {
            let new = |(question, answer): &(String, String)| Answer {
                at: Some(now),
                question: Some(question.clone()),
                answer: Some(answer.clone()),
                ..Answer::default()
            };
            record.answers.extend(answers.iter().map(new));
            record.answers.drain(..record.answers.len().saturating_sub(ANSWERS));
            given = gives(record, &who.role, Some(Word::Answer), now);
        }
        Event::Ended { by_the_user: true } => {
            if let Some(turn) = &mut record.turn {
                turn.left = Some(now);
            }
        }
        Event::Over(over) => {
            if over.how == How::Done {
                given = gives(record, &who.role, None, now);
            }
            if given.is_empty() {
                ended(record, over, now);
            }
        }
        Event::Ended { .. } => {}
    }
    given
}

// --- What it was told ---

/// What the agent reads about what it was told, as it doesn't get all of that in the order it was told.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    /// When its coordinator or its lead told it that, and all of it. It hasn't had that yet.
    New(String, String),
    /// When, and how it begins: it's in the prompt that the hook gives this along with.
    Here(String, String),
    /// When, and all of it. It has had that before, but another conversation of it can have been the one.
    Known(String, String),
    /// What the user answered. It has had that too.
    Answered(String),
    /// When it got what they wrote last. They can also only have cleared its conversation then, or nobody knows whether they wrote.
    Wrote(String),
    /// What the hook gives this along with, if that is from now: a prompt, what else is in it, or the user's answer.
    Prompt,
    Rest,
    Answer,
    /// A prompt that is from nobody, so that all of these count before it.
    Own,
}

impl Word {
    fn is_past(&self) -> bool {
        matches!(self, Word::Known(..) | Word::Answered(_) | Word::Wrote(_))
    }
}

/// Where a pasted text begins and ends, in a bare one. No text has these itself.
const PASTED: [char; 2] = ['\u{1}', '\u{2}'];

/// A text without what can change on its way through a pane, which is its spaces, and with the tags that Claude Code puts around what was
/// pasted as those two.
fn bare(text: &str) -> String {
    let (mut bare, mut rest) = (String::new(), text);
    let plain = |text: &str| text.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>();
    let tags = [("<pasted_content", PASTED[0]), ("</pasted_content", PASTED[1])];
    while let Some((at, mark)) = tags.iter().filter_map(|(tag, mark)| Some((rest.find(tag)?, *mark))).min() {
        bare.push_str(&plain(&rest[..at]));
        bare.push(mark);
        rest = rest[at..].split_once('>').map_or("", |(_, rest)| rest);
    }
    bare + &plain(rest)
}

/// Whether that bare text has nothing but pastes that begin so. What the user types is never in one.
fn are_pastes(mut left: &str, start: &str) -> bool {
    let start = bare(start);
    while let Some(rest) = left.strip_prefix(PASTED[0]) {
        // It can be cut off before its end.
        let Some((paste, more)) = rest.split_once(PASTED[1]) else { return rest.is_empty() };
        if paste.contains(PASTED[0]) || !(paste.is_empty() || paste.starts_with(&start)) {
            return false;
        }
        left = more;
    }
    left.is_empty()
}

/// Who an order is from, as it begins with that.
fn begin(order: &str) -> &str {
    order.split_inclusive(':').next().unwrap_or_default()
}

/// Those of its orders that this prompt has in it are read. One that was typed before those and isn't is lost, as its pane takes one
/// after the other: the hook has to give it that. Whoever wrote the prompt then, if it has any, and whether there is more in it: that is
/// the user's, unless it's all in pastes that begin as an order does.
fn comes(record: &mut Record, role: &Role, prompt: &str, now: f64) -> Option<(By, Option<Word>)> {
    let mut left = bare(prompt);
    let text = |order: &Order| order.text.clone().unwrap_or_default();
    let mut all: Vec<_> =
        record.orders.iter_mut().filter(|order| order.read.is_none()).map(|order| (bare(&text(order)), order)).collect();
    // One can begin with all of another. And each can be there twice, if it was sent again.
    all.sort_by_key(|(its, _)| Reverse(its.len()));
    let mut last: Option<Order> = None;
    for (its, order) in all.into_iter().filter(|(its, _)| !its.is_empty()) {
        if left.contains(&its) {
            left = left.replace(&its, "");
            order.read = Some(now);
            last = last.into_iter().chain([order.clone()]).max_by_key(|order| order.n);
        }
    }
    let last = last?;
    record.orders.iter_mut().filter(|order| order.read.is_none() && order.n < last.n).for_each(|order| order.kept = true);
    let text = text(&last);
    let by = if are_pastes(&left, begin(&text)) { writer(role, begin(&text), false) } else { By::User };
    Some((by, left.contains(|c| !PASTED.contains(&c)).then_some(Word::Rest)))
}

/// What only the hook can give it is read with that. If it gets anything later than it was told, this is all from there on, in the order
/// it was told, with what it's given along with.
fn gives(record: &mut Record, role: &Role, along: Option<Word>, now: f64) -> Vec<Word> {
    let (mut all, mut read, mut when) = (vec![], vec![], 0.0);
    for order in &mut record.orders {
        let is_new = order.kept && order.read.is_none();
        if is_new {
            order.read = Some(now);
        }
        // Their numbers say which was first, also if the clock was set back in between.
        when = order.at.unwrap_or(when).max(when);
        let (at, text) = (order.told(now), order.text.clone().unwrap_or_default());
        all.push(match order.read {
            None => continue,
            Some(_) if is_new => (when, Word::New(at, text)),
            Some(read) if read == now => (when, Word::Here(at, order.start())),
            Some(_) => (when, Word::Known(at, text)),
        });
        if order.read == Some(now) {
            read.push(order.clone());
        }
    }
    let answers = record.answers.iter().filter_map(|answer| Some((answer.at?, Word::Answered(answer.line(now, "your")?))));
    let wrote = record.user_wrote.map(|at| (at, Word::Wrote(clock(at, now))));
    all.extend(answers.chain(wrote).filter(|(at, _)| *at < now));
    all.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    read.iter().for_each(|order| was_told(record, role, order, now));

    let mut words: Vec<Word> = all.into_iter().map(|(_, word)| word).skip_while(Word::is_past).collect();
    if words.iter().all(|word| matches!(word, Word::Here(..))) {
        return vec![];
    }
    match along {
        Some(Word::Own) => words.insert(0, Word::Own),
        along => words.extend(along),
    }
    words
}

/// It counts from when it was told that, as the user can have written or answered since, but not from before what it was told last. The
/// turn is about that from now on.
fn was_told(record: &mut Record, role: &Role, order: &Order, now: f64) {
    let (at, by) = (
        order.at.unwrap_or(now).max(record.ordered.unwrap_or_default()).min(now),
        writer(role, begin(order.text.as_deref().unwrap_or_default()), false),
    );
    if let Some(turn) = record.turn.as_mut().filter(|turn| turn.ended.is_none()) {
        (turn.by, turn.due) = (Some(by.clone()), false);
    }
    let answers = std::mem::take(&mut record.answers);
    let has_spoken = record.user_wrote.is_some_and(|wrote| wrote > at);
    is_asked(record, &by, at);
    record.owed &= !has_spoken;
    record.answers = answers.into_iter().filter(|answer| by != By::Coordinator || answer.at > Some(at)).collect();
}

/// The coordinator asks it for something, or its lead does.
fn is_asked(record: &mut Record, by: &By, at: f64) {
    match by {
        By::Coordinator => {
            (record.owed, record.asked, record.handover, record.ordered) = (true, None, None, Some(at));
            record.answers.clear();
        }
        By::Lead => (record.owed, record.ordered) = (true, Some(at)),
        By::User | By::Itself | By::Other(_) => {}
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
                record.orders.clear();
            }
        }
        Source::Clear => {
            forgets(record);
            record.user_wrote = Some(now);
        }
        Source::Resume => {
            // What was typed and not read is gone with its process.
            record.orders.iter_mut().filter(|order| order.read.is_none()).for_each(|order| order.kept = true);
            resumed(record, now);
        }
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
    let begin = |starts: &[&'static str]| starts.iter().copied().find(|start| text.trim_start().starts_with(start));
    // Words typed after something pasted are always from the user: a prompt sent through herdr has none, but there can be another one.
    let has_tag = prompt.trim_start().starts_with("<pasted_content");
    let after = if has_tag { more } else { prompt.find("<pasted_content").map_or("", |at| &prompt[at..]) };
    let is_from = |starts| begin(starts).is_some_and(|start| are_pastes(&bare(after), start));
    let itself = [
        "<task-notification",
        "<agent-message",
        "<system-reminder",
        "<<autonomous-loop",
        "Another Claude session sent",
        "Your claude.ai usage limit has reset",
        "Your claude.ai usage is available again",
    ];
    if is_from(&["From the coordinator:"]) {
        By::Coordinator
    } else if more.trim().is_empty() && (is_scheduled || begin(&itself).is_some()) {
        By::Itself
    } else if *role == Role::Worker && is_from(&["From your lead:", "You are a worker of "]) {
        By::Lead
    } else {
        By::User
    }
}

/// Without the tag that Claude Code puts before a long text, as that counts as pasted, and what comes after its end.
fn unpasted(prompt: &str) -> (&str, &str) {
    let tag = prompt.trim_start().strip_prefix("<pasted_content");
    let Some((id, text)) = tag.and_then(|rest| rest.split_once('>')) else { return (prompt, "") };
    // What was pasted can have such a tag in it, but not with that id.
    let end = text.find(&format!("</pasted_content{id}>")).or_else(|| text.find("</pasted_content"));
    (text.trim_start(), end.and_then(|at| text[at..].split_once('>')).map_or("", |(_, more)| more))
}

/// What it has scheduled that is the same as this prompt.
fn due(record: &Record, prompt: &str) -> Vec<Wait> {
    let text = kept(unpasted(prompt).0);
    let waits = record.turn.iter().flat_map(|turn| &turn.waits);
    waits.filter(|wait| is_scheduled(wait) && wait.what.as_deref() == Some(&text)).cloned().collect()
}

fn prompted(record: &mut Record, prompt: &str, by: By, is_told: bool, now: f64) {
    let is_due = by == By::Itself && due(record, prompt).iter().any(|wait| !wait.once);
    match &mut record.turn {
        Some(turn) if turn.ended.is_none() => {
            if by != By::Itself {
                (turn.by, turn.due) = (Some(by.clone()), false);
            }
        }
        turn => {
            let n = turn.as_ref().and_then(|turn| turn.n).unwrap_or(0) + 1;
            let waits = turn.take().map(|turn| turn.waits).unwrap_or_default().into_iter().filter(is_scheduled).collect();
            let new = Turn { n: Some(n), by: Some(by.clone()), began: Some(now), due: is_due, waits, ..Turn::default() };
            *turn = Some(new);
        }
    }
    record.cut = None;
    match by {
        By::User => (record.owed, record.user_wrote) = (false, Some(now)),
        by if !is_told => is_asked(record, &by, now),
        _ => {}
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
    // What it has yet to be given goes first.
    let has_more = record.unread().any(|order| order.kept);
    !has_more && may_owe(record, over) && record.gave(head).is_none() && (is_new || !is_due)
}

/// How it gives the agent that note along with an event. At the end of a turn, that goes on with it.
pub fn along(event: &str, note: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": note}})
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
