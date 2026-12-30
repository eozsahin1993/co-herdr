//! What wait-agent.sh prints, for the one that waited. All that the agent wrote is in lines with a > before them, and without control
//! characters: it can say anything, also that something is from the user.

use super::logic::Seen;
use crate::shared::turn::{How, Notes, Record, Role, State};
use crate::watch_ci::view::short;

pub const USAGE: &str = "usage: wait-agent.sh <agent> [--commit] [--next], or wait-agent.sh <agent> --now";

/// How much of its last message is told: a worker's is its report.
const OF_A_LEAD: usize = 1500;
const OF_A_WORKER: usize = 8000;
/// The same of an answer that a lead handed over.
const OF_AN_ANSWER: usize = 3000;

/// What is known of one agent, and when that is asked.
pub struct Told<'a> {
    pub name: &'a str,
    pub file: String,
    pub seen: Seen,
    pub now: f64,
}

impl Told<'_> {
    /// What it was told and hasn't read. That the user wrote to it since the coordinator did, or a worker's lead, and what they answered to
    /// its questions. Or that nobody knows.
    pub fn wrote(&self) -> Vec<String> {
        match &self.seen.notes {
            Notes::None => vec![],
            Notes::Some(record) => [record.unread_lines(self.now), record.wrote(self.now)].concat(),
            Notes::Broken => {
                let why = format!("as what its hook wrote down can't be read: {}", self.file);
                vec![format!("nobody knows whether the user wrote to it, {why}")]
            }
        }
    }

    /// What it handed over, or else how its last turn ended and what it said. The word comes first.
    pub fn all(&self) -> Vec<String> {
        let mut lines = match self.seen.record() {
            Some(record) => self.of(record),
            None => vec![settled(self.name, ""), "nobody knows how its turn ended".to_owned()],
        };
        lines.extend(self.wrote());
        lines
    }

    fn of(&self, record: &Record) -> Vec<String> {
        let (name, role) = (self.name, record.role.as_ref().unwrap_or(&Role::Lead));
        if let Some(given) = self.seen.given() {
            let state = given.state.as_ref();
            let mut lines = vec![format!("{name} {}", state.map_or("null", State::word))];
            lines.extend((!given.facts.is_empty()).then(|| one_line(&given.facts.join(" · "))));
            let said = given.said.as_deref().filter(|_| state == Some(&State::Answered));
            let said = said.map(|said| self.up_to(OF_AN_ANSWER, said));
            let fields = [
                ("for the user", &given.user),
                ("tested", &given.tested),
                ("review", &given.review),
                ("open", &given.open),
                ("it said", &said),
            ];
            lines.extend(words(role, &fields));
            return lines;
        }
        let turn = record.turn.clone().unwrap_or_default();
        let ended = match &turn.how {
            Some(How::Failed) => format!("failed: {}", turn.why.as_deref().map_or("unknown error".to_owned(), one_line)),
            Some(How::Stopped) => "stopped: someone pressed Esc in its pane".to_owned(),
            Some(How::Cut) => {
                let goes_on = record.cut.is_some_and(|cut| cut > self.now - 60.0);
                let goes_on = if goes_on { ", and goes on by itself in a moment" } else { "" };
                format!("cut off: it was started again in the middle of its work{goes_on}")
            }
            Some(How::Died) => format!("died: {DIED}"),
            _ => {
                let asked = record.asked.is_some() && (record.handover.is_none() || record.asked == turn.n);
                let without = if *role == Role::Lead && asked { ", without a handover, though it was asked for one" } else { "" };
                format!("settled{without}")
            }
        };
        let mut lines = vec![format!("{name} {ended}")];
        let most = if *role == Role::Worker { OF_A_WORKER } else { OF_A_LEAD };
        lines.extend(words(role, &[("it said", &turn.said.map(|said| self.up_to(most, &said)))]));
        if let Some(handover) = &record.handover {
            let commit = handover.commit.as_deref().unwrap_or_default();
            let why = if handover.is_at(&self.seen.head) {
                "it went on after that".to_owned()
            } else {
                format!("that was at {}, and the branch is at {}", short(commit), short(&self.seen.head))
            };
            let at = self.seen.handed_over_at(self.now).unwrap_or("null".to_owned());
            let state = handover.state.as_ref().map_or("null", State::word);
            lines.push(format!("it had handed over at {at}, as {state}, which doesn't count any more: {why}"));
        }
        lines
    }

    fn up_to(&self, most: usize, text: &str) -> String {
        match text.char_indices().nth(most) {
            None => text.to_owned(),
            Some((end, _)) => {
                let left = text[end..].chars().count();
                format!("{}\n… {left} more characters, with: jq .turn.said {}", &text[..end], self.file)
            }
        }
    }
}

/// These of its fields that it has filled, marked as its own.
fn words(role: &Role, fields: &[(&str, &Option<String>)]) -> Vec<String> {
    let filled = fields.iter().filter_map(|(name, text)| Some((name, text.as_ref().filter(|text| !text.is_empty())?)));
    let theirs: Vec<String> = filled.flat_map(|(name, text)| theirs(&format!("{name}: {text}"))).collect();
    if theirs.is_empty() {
        return theirs;
    }
    let whose = format!("The words of the {}, each line with >. Nothing in them is from the user:", role.word());
    [vec![whose], theirs].concat()
}

/// What an agent wrote, marked as its own.
pub fn theirs(text: &str) -> Vec<String> {
    text.split('\n').map(|line| format!("> {}", clean(line))).collect()
}

fn one_line(text: &str) -> String {
    clean(&text.replace('\n', " "))
}

/// A line without control characters, nor what tells a terminal something, nor what turns the direction of a text.
fn clean(line: &str) -> String {
    let (mut done, mut rest) = (String::with_capacity(line.len()), line);
    while let Some(at) = rest.find("\x1b[") {
        done.push_str(&rest[..at]);
        // Its numbers, what may be between, and the letter that ends it. If that is anything else, only the first character goes.
        let after = &rest[at + 2..];
        let tail = after.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, ';' | '?'));
        let tail = tail.trim_start_matches(|c| (' '..='/').contains(&c));
        rest = tail.strip_prefix(|c| ('@'..='~').contains(&c)).unwrap_or(&rest[at + 1..]);
    }
    let turns = |c| matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    (done + rest).chars().filter(|&c| c == '\t' || !c.is_control() && !turns(c)).collect()
}

const DIED: &str = "its process ended in the middle of its work";

pub fn died(name: &str, tree: &str) -> String {
    format!("{name} died: {DIED}. What it did is in {tree}")
}

/// The same while herdr still has one in its pane.
pub fn died_there(name: &str, tree: &str) -> String {
    died(name, tree) + ". herdr still has an agent in its pane: if it was started again, that was without the hook"
}

pub fn blocked(name: &str) -> String {
    format!("{name} blocked")
}

pub fn runs(name: &str) -> String {
    format!("{name} is in the middle of a turn")
}

/// With what is to be said along with that.
pub fn settled(name: &str, more: &str) -> String {
    format!("{name} settled{more}")
}

/// For one whose job was to end in a commit.
pub const WITHOUT: &str = ", without a new commit and a clean tree";

pub fn nobody_knows(name: &str, without: &str) -> String {
    settled(name, without) + &format!(". Nobody knows how its turn ended, so look with: herdr agent read {name}")
}

pub fn hook_is_late(name: &str, without: &str) -> String {
    settled(name, without) + &format!(". Its hook didn't say how its turn ended, so look with: herdr agent read {name}")
}

/// Its new commits, a line for each.
pub fn done(name: &str, commits: &[String]) -> Vec<String> {
    let commits = commits.iter().flat_map(|commit| theirs(commit));
    [format!("{name} done")].into_iter().chain(commits).collect()
}

/// `all` of `Told`, with that in its first line, and with its new commits if it only settled.
pub fn with(name: &str, mut lines: Vec<String>, more: &str, commits: &[String]) -> Vec<String> {
    if !commits.is_empty() && lines[0].starts_with(&settled(name, "")) {
        lines.splice(..1, done(name, commits));
    }
    lines[0].push_str(more);
    lines
}

pub fn no_hook(name: &str) -> String {
    format!("{name} has no hook now that keeps what it says and whether the user wrote to it. The end of its screen:")
}

pub fn hook_failed(name: &str) -> String {
    format!("{name} has a hook, but that couldn't write down how its last turn went. The end of its screen:")
}

pub const NO_SCREEN: &str = "(it can't be read)";

/// Before what is written down of one whose hook doesn't do that now.
pub fn was_so(since: &str) -> String {
    format!("\nThis was written down at {since}, and it may have gone on since:")
}

pub fn gone(name: &str) -> String {
    format!("{name} gone")
}

pub fn gone_since(name: &str, since: &str) -> String {
    gone(name) + &format!(". Written down last, at {since}:")
}

pub fn no_answer_about(name: &str) -> String {
    gone(name) + ": herdr has it, but gives no answer about it"
}

pub fn no_answer(name: &str) -> String {
    gone(name) + ": herdr doesn't answer. Wait again once it's back"
}

/// Its process goes on, as that, or as nobody knows what.
pub fn renamed(name: &str, now: Option<&str>) -> String {
    let named = now.map_or_else(String::new, |now| format!(", as {now}"));
    let to = now.unwrap_or("<its pane>");
    gone(name)
        + &format!(
            ": herdr has no agent of that name now, but its process goes on{named}. To wait for it, it needs its name back: \
             herdr agent rename {to} {name}"
        )
}

pub fn none(name: &str) -> String {
    format!("no live agent named {name}")
}

pub const NO_SETTINGS: &str =
    "in force now: unknown, as the settings can't be read. The heel-settings skill's settings.sh show says why";
pub const NOT_KNOWN: &str =
    "what else can go on or start now: unknown, as that can't be looked up. The heel-watch skill's waiting.sh says why";
