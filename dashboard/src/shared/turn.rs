//! What is written down about the turns of an agent, so that nobody has to read it off its screen: one small file per agent,
//! `turns/<agent>.json` in the git folder of its worktree. It's never committed, and goes away with the worktree. Only this computer has
//! it. Outside git it's in Heel's state folder. ask/turns.rs reads and changes it. Times are seconds since 1970.
//!
//! Beside the files is .lock, which one that changes them has meanwhile: it stays there. And <agent>.json.unknown.<any>, a mark that
//! something had to be written down and couldn't, also where there is no file yet. Until the next change nobody knows then what is so,
//! whatever the file says, as with one that can't be read. While its hook only waits for Heel's program, it's <agent>.json.unknown.waits-<its
//! process>.<any>: then that hook writes it down, as of when the mark was left.
//!
//! Sessions of an older and of a newer Heel use the files at the same time: a field can be added, but none may ever mean something else, or
//! be of another kind.

use super::kept::{nothing, object, words, One};
use crate::time::clock;
use serde_json::{json, Value};

object! {
    /// The whole file. It has the number of its version too, 1, and a reader leaves one with another alone: see `Notes`.
    pub struct Record {
        /// Its name in herdr.
        pub agent: Option<String>,
        pub role: Option<Role>,
        /// Its process, if that has hooks that write here. They are gone when it is.
        pub pid: Option<i64>,
        /// When that started, as after a reboot another process can have its number.
        pub pid_began: Option<String>,
        /// The id of its conversation, to continue that.
        pub session: Option<String>,
        /// Those that it had here before that one. Their temporary folders go with the worktree too.
        pub sessions_before: Vec<String>,
        /// The last one.
        pub turn: Option<Turn>,
        /// The coordinator asked for something, and the user hasn't written since. For a worker: its lead did, and it isn't done.
        pub owed: bool,
        /// When a new start cut it off in the middle of that. It goes on by itself within seconds, and then this is gone.
        pub cut: Option<f64>,
        /// When the coordinator last wrote to it, or a worker's lead.
        pub ordered: Option<f64>,
        /// What the user answered to its questions in its pane since then.
        pub answers: Vec<Answer>,
        /// When the user last wrote to it, or someone in the tab of a worker who didn't say they were its lead.
        pub user_wrote: Option<f64>,
        /// What it was told with tell-agent.sh and hasn't read yet, and the last that it has.
        pub orders: Vec<Order>,
        /// The turn, by its number, at the end of which it was sent back as it hadn't handed over.
        pub asked: Option<i64>,
        /// The last thing that it handed over since the coordinator wrote. It only counts as long as `given` says so.
        pub handover: Option<Handover>,
        /// The end of the turn that wait-agent.sh has told about.
        pub told: Option<f64>,
    }
}

object! {
    pub struct Turn {
        pub n: Option<i64>,
        pub by: Option<By>,
        pub began: Option<f64>,
        /// Not while it runs.
        pub ended: Option<f64>,
        pub how: Option<How>,
        pub why: Option<String>,
        /// What it had scheduled again and again began it.
        pub due: bool,
        /// Its own jobs that still run, and what it has scheduled.
        pub waits: Vec<Wait>,
        /// Its last message, whole.
        pub said: Option<String>,
        /// When it was closed with /exit after that.
        pub left: Option<f64>,
    }
}

object! {
    pub struct Wait {
        pub r#type: Option<String>,
        pub what: Option<String>,
        /// For what is scheduled: that it comes only once.
        pub once: bool,
    }
}

object! {
    pub struct Answer {
        pub at: Option<f64>,
        pub question: Option<String>,
        pub answer: Option<String>,
    }
}

object! {
    /// What the coordinator tells a lead, or a lead its worker, with tell-agent.sh.
    pub struct Order {
        /// Each has a higher one than those before it.
        pub n: Option<i64>,
        pub at: Option<f64>,
        /// As it's typed, with who it's from.
        pub text: Option<String>,
        /// It isn't in its pane, as that was blocked, or it was lost there. So its hook gives it that, as soon as it can.
        pub kept: bool,
        /// Not until its hook has seen it.
        pub read: Option<f64>,
    }
}

object! {
    /// What a lead tells the coordinator at the end of a turn, with handover.sh.
    pub struct Handover {
        pub state: Option<State>,
        pub at: Option<f64>,
        /// The number of the turn that it ended.
        pub turn: Option<i64>,
        /// The commit that its branch was at, or "".
        pub commit: Option<String>,
        pub user: Option<String>,
        pub tested: Option<String>,
        pub review: Option<String>,
        pub open: Option<String>,
        /// What handover.sh looked up itself.
        pub facts: Vec<String>,
        /// The last message of that turn.
        pub said: Option<String>,
    }
}

words! {
    pub enum Role {
        Lead = "lead",
        Worker = "worker",
    }
}

words! {
    /// Who began a turn.
    pub enum By {
        Coordinator = "coordinator",
        User = "user",
        /// A worker's.
        Lead = "lead",
        Itself = "itself",
    }
}

words! {
    /// How a turn ended.
    pub enum How {
        Done = "done",
        Failed = "failed",
        /// Someone pressed Esc in its pane.
        Stopped = "stopped",
        /// It had more to do, and was started again.
        Cut = "cut",
        /// It had more to do, and its process ended.
        Died = "died",
    }
}

words! {
    pub enum State {
        Ready = "ready",
        Answered = "answered",
        Stuck = "stuck",
    }
}

/// Whether the next turn comes by itself after one with these, as a job of its own runs, or a wake-up is due. What it has scheduled
/// again and again doesn't count: that never ends.
pub fn comes_by_itself(waits: &[Wait]) -> bool {
    waits.iter().any(|wait| wait.r#type.as_deref() != Some("cron") || wait.once)
}

impl Turn {
    /// The same of this one.
    pub fn holds(&self) -> bool {
        comes_by_itself(&self.waits)
    }

    pub fn is_done(&self) -> bool {
        self.how == Some(How::Done)
    }
}

impl Handover {
    /// Whether the branch is still at the commit that it was handed over at, as far as is known.
    pub fn is_at(&self, head: &str) -> bool {
        let commit = self.commit.as_deref().unwrap_or_default();
        commit.is_empty() || head.is_empty() || commit == head
    }
}

/// How much of what it was told, of a question and of its answer is told.
const ORDER: usize = 100;
const QUESTION: usize = 300;
const ANSWER: usize = 600;

impl Answer {
    /// In quotes, as the question is the agent's, and nothing in it may look like more than that. None if nobody knows when it was. The
    /// question is "its" or, for the agent itself, "your" own.
    pub fn line(&self, now: f64, whose: &str) -> Option<String> {
        let told = |text: &Option<String>, most| {
            let text = text.as_deref().unwrap_or("null");
            json!(text.chars().take(most).collect::<String>()).to_string()
        };
        let (at, question, answer) = (clock(self.at?, now), told(&self.question, QUESTION), told(&self.answer, ANSWER));
        Some(format!("at {at} the user answered {whose} question {question} with {answer}"))
    }
}

impl Order {
    /// When it was told that, as people read it.
    pub fn told(&self, now: f64) -> String {
        self.at.map_or("some time".to_owned(), |at| clock(at, now))
    }

    /// How it begins, in quotes.
    pub fn start(&self) -> String {
        json!(self.text.as_deref().unwrap_or_default().chars().take(ORDER).collect::<String>()).to_string()
    }

    fn line(&self, now: f64) -> String {
        let (at, text) = (self.told(now), self.start());
        let then = if self.kept {
            "It gets that with its next prompt, with the user's answer or at the end of its turn"
        } else {
            "Look whether it's still in its pane. If not, it gets that along with what you tell it next"
        };
        format!("it hasn't read what it was told at {at}: {text}. {then}")
    }
}

impl Record {
    /// What it was told and hasn't read yet.
    pub fn unread(&self) -> impl Iterator<Item = &Order> {
        self.orders.iter().filter(|order| order.read.is_none())
    }

    /// A line for each of those.
    pub fn unread_lines(&self, now: f64) -> Vec<String> {
        self.unread().map(|order| order.line(now)).collect()
    }

    /// What it handed over, if that counts, given the commit that its branch is at now, or "": it's for the turn that it ended, in
    /// the regular way, and for that commit. Any later turn or commit can have made it untrue.
    pub fn given(&self, head: &str) -> Option<&Handover> {
        self.gave(head).filter(|_| self.turn.as_ref().is_none_or(Turn::is_done))
    }

    /// The same of a turn that isn't over yet.
    pub fn gave(&self, head: &str) -> Option<&Handover> {
        let turn = self.turn.as_ref().and_then(|turn| turn.n);
        self.handover.as_ref().filter(|handover| handover.turn == turn && handover.is_at(head))
    }

    /// Whether it had more to do when its process ended, or would have if that ended now: in the middle of a turn, or as it waited for a
    /// job of its own, which ends with it. Not if the user closed it then.
    pub fn is_unfinished(&self) -> bool {
        let Some(turn) = &self.turn else { return false };
        let handed_over = self.handover.as_ref().is_some_and(|handover| handover.turn == turn.n);
        let waits = turn.is_done() && turn.left.is_none() && turn.holds() && !handed_over;
        turn.ended.is_none() || turn.how == Some(How::Died) || waits
    }

    /// Whether the user wrote to it after that, or since the coordinator last did, or a worker's lead.
    fn wrote_after(&self, ordered: Option<f64>) -> bool {
        self.user_wrote.unwrap_or_default() > ordered.unwrap_or_default()
    }

    /// Says so if the user wrote to it since the coordinator did, or a worker's lead.
    pub fn word(&self, now: f64) -> Option<String> {
        if !self.wrote_after(self.ordered) {
            return None;
        }
        let at = clock(self.user_wrote?, now);
        let after = match &self.handover {
            _ if self.role == Some(Role::Worker) => {
                "after its lead last did. Or its lead did, without beginning with \"From your lead:\""
            }
            None => "after the coordinator last did",
            Some(handover) if self.wrote_after(handover.at) => "after it handed over",
            Some(_) => "before it handed over",
        };
        Some(format!("the user wrote to it at {at}, {after}"))
    }

    /// The same, and a line for each question of its own that they answered since then.
    pub fn wrote(&self, now: f64) -> Vec<String> {
        self.word(now).into_iter().chain(self.answers.iter().filter_map(|answer| answer.line(now, "its"))).collect()
    }
}

/// What a file says.
#[derive(Clone, Debug, PartialEq)]
pub enum Notes {
    /// There is none, as nobody has written one yet.
    None,
    /// It can't be read, is one of another version, or has something else for one of the times that a merge goes by. Then nobody
    /// knows, and whoever asks says so.
    Broken,
    Some(Box<Record>),
}

/// Why nobody knows, given where that file is, or would be: beside it there can be marks alone.
pub fn why_unknown(file: &str) -> String {
    format!("as what its hook had to write down is missing or can't be read: {file}")
}

/// The version that all of this is about. Another one is left alone.
const VERSION: i64 = 1;

impl Notes {
    /// Of a file with that, which is null if it can't be read.
    pub fn of(file: &Value) -> Self {
        let (handover, of_this) = (&file["handover"], file["version"].as_f64() == Some(VERSION as f64));
        let times = [&file["user_wrote"], &file["ordered"], &handover["at"]].iter().all(|at| at.is_number() || at.is_null());
        let known = of_this && times && (handover.is_object() || handover.is_null());
        let record = known.then(|| One::read(file)).flatten();
        record.map_or(Notes::Broken, |record| Notes::Some(Box::new(record)))
    }

    /// Why its lead isn't through, although all that it did is merged: it was cut off, its next turn comes by itself, or it hasn't read
    /// what it was told; or it waits for the coordinator, who has read what it handed over at best, but not answered. Whatever came after
    /// a ready is no matter: that is merged too. One without a file is through, as nobody ever knows more of it.
    pub fn left_open(&self, file: &str, now: f64) -> Option<String> {
        let unknown = || format!("nobody knows whether its lead is through, {}", why_unknown(file));
        let record = match self {
            Notes::None => return None,
            Notes::Broken => return Some(unknown()),
            Notes::Some(record) => record,
        };
        if record.turn.is_none() && record.was.get("turn").is_some_and(|turn| !nothing(turn)) {
            return Some(unknown());
        }
        if record.is_unfinished() {
            return Some("its lead was in the middle of its work, or waits for a job or a wake-up of its own".to_owned());
        }
        if record.unread().next().is_some() {
            return Some("its lead hasn't read yet what it was told last".to_owned());
        }
        match record.handover.as_ref().map(|handover| (&handover.state, handover.at)) {
            Some((Some(State::Ready), _)) => None,
            Some((Some(state), Some(at))) => {
                let at = clock(at, now);
                Some(format!("its lead handed over as {} at {at}, and waits for the coordinator", state.word()))
            }
            Some(_) => Some(unknown()),
            None => record.owed.then(|| "its lead has yet to hand over what the coordinator last asked it for".to_owned()),
        }
    }

    pub fn record(&self) -> Option<&Record> {
        match self {
            Notes::Some(record) => Some(record),
            _ => None,
        }
    }
}

/// The file after that change, given what it had, which is null if it can't be read, or None without one. One that can't be read, or
/// is of another version, begins anew, but as if the user had just written: nobody knows.
pub fn changed(old: Option<Value>, now: f64, change: impl FnOnce(&mut Record)) -> Value {
    let old = match old {
        None => json!({"version": VERSION}),
        Some(old) if old == json!({}) => json!({"version": VERSION}),
        Some(old) if Notes::of(&old) == Notes::Broken => json!({"version": VERSION, "user_wrote": now}),
        Some(old) => old,
    };
    let mut record: Record = One::read(&old).unwrap_or_default();
    change(&mut record);
    let mut new = record.written();
    new["version"] = json!(VERSION); // also in a new one in its place
    new
}

/// An agent of the repository, there or not any more, by its file.
pub struct Its {
    /// Its lead, or itself: that is named after the worktree's folder.
    pub lead: String,
    /// The branches that the worktree is about: see ask/turns.rs.
    pub branches: Vec<String>,
    pub agent: String,
    pub file: String,
    pub notes: Notes,
    /// When the file was changed.
    pub changed: f64,
}

/// Since when what the user wrote to a lead is open, given when they said that its topic can be merged: what they wrote before that is
/// settled.
pub fn since(merge_when: Option<&str>) -> f64 {
    let is_number = |when: &&str| when.bytes().all(|c| c.is_ascii_digit());
    merge_when.filter(is_number).and_then(|when| when.parse().ok()).unwrap_or_default()
}

/// That the user wrote to a lead since the coordinator did, or to a worker of that lead's. Or that they answered a question of one.
#[derive(Debug, PartialEq)]
pub struct Talk {
    /// Whom they wrote to, and its lead, if that isn't the same.
    pub agent: String,
    pub lead: String,
    pub branches: Vec<String>,
    pub when: f64,
    pub line: String,
}

/// All of those. An agent whose file can't be read is among them: nobody knows then.
pub fn talks(all: &[Its], now: f64) -> Vec<Talk> {
    // What the user told a worker, its lead knows at best. So it's the coordinator's word to the lead that ends it.
    let folder = |its: &Its| its.file.rsplit_once('/').map(|(folder, _)| folder.to_owned());
    let to_lead = |of: &Its| {
        let lead = all.iter().find(|one| one.agent == of.lead && folder(one) == folder(of));
        lead.and_then(|lead| lead.notes.record()?.ordered)
    };
    let talk = |its: &Its| {
        let (agent, lead) = (&its.agent, &its.lead);
        let is_lead = agent == lead;
        let (when, line) = match &its.notes {
            Notes::None => return None,
            Notes::Some(record) if is_lead => (record.user_wrote?, record.word(now)?),
            Notes::Some(record) if record.wrote_after(to_lead(its)) => {
                let when = record.user_wrote?;
                let line = format!(
                    "the user wrote to {agent}, a worker of {lead}, at {}, after the coordinator last wrote to {lead}. \
                     Or {lead} did, without beginning with \"From your lead:\"",
                    clock(when, now)
                );
                (when, line)
            }
            Notes::Broken if is_lead || its.changed.floor() >= to_lead(its).unwrap_or_default().floor() => {
                let why = why_unknown(&its.file);
                (its.changed, format!("nobody knows whether the user wrote to {agent}, {why}"))
            }
            _ => return None,
        };
        Some(Talk { agent: agent.clone(), lead: lead.clone(), branches: its.branches.clone(), when: when.floor(), line })
    };
    all.iter().filter_map(talk).collect()
}

/// What each lead of these was told and hasn't read yet.
pub fn unread(all: &[Its], now: f64) -> Vec<Talk> {
    let of = |its: &Its| {
        let lines = its.notes.record().map(|record| record.unread_lines(now)).unwrap_or_default();
        let talk = |line| {
            let (agent, lead, branches) = (its.agent.clone(), its.lead.clone(), its.branches.clone());
            Talk { agent, lead, branches, when: now, line }
        };
        lines.into_iter().map(talk).collect::<Vec<_>>()
    };
    all.iter().filter(|its| its.agent == its.lead).flat_map(of).collect()
}

/// What the user answered to questions of these, in their panes. Each has gone on with it.
pub fn answers(all: &[Its], now: f64) -> Vec<Talk> {
    let of = |its: &Its| {
        let answers = its.notes.record().map(|record| record.answers.clone()).unwrap_or_default();
        let talk = |answer: &Answer| {
            let (agent, lead, branches) = (its.agent.clone(), its.lead.clone(), its.branches.clone());
            Some(Talk { agent, lead, branches, when: answer.at?.floor(), line: answer.line(now, "its")? })
        };
        answers.iter().filter_map(talk).collect::<Vec<_>>()
    };
    all.iter().flat_map(of).collect()
}
