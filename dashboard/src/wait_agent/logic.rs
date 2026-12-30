//! What wait-agent.sh is called for, and how an agent's last turn stands by what its hook wrote down.

use crate::shared::turn::{Handover, How, Notes, Record};
use crate::time::{clock, dated};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Call<'a> {
    pub agent: &'a str,
    /// Its job ends in a commit.
    pub commit: bool,
    /// It waits on an answer, so first of all it's to go on.
    pub next: bool,
    /// Nobody waits: only what it handed over or said last.
    pub now: bool,
}

pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    let (&agent, flags) = words.split_first()?;
    let mut call = Call { agent, ..Call::default() };
    for flag in flags {
        *match *flag {
            "--commit" => &mut call.commit,
            "--next" => &mut call.next,
            "--now" => &mut call.now,
            _ => return None,
        } = true;
    }
    let is_one = !agent.starts_with('-') && !(call.now && (call.commit || call.next));
    is_one.then_some(call)
}

/// What is written down of it, and the commit that its worktree is at now, or "".
#[derive(Clone)]
pub struct Seen {
    pub notes: Notes,
    pub head: String,
}

#[derive(Debug, PartialEq)]
pub enum Stands {
    Over,
    Runs,
    /// Its next turn comes by itself, as a job of its own runs or a wake-up is due.
    Waits,
    /// It can't be read.
    Unknown,
}

impl Seen {
    pub fn record(&self) -> Option<&Record> {
        self.notes.record()
    }

    /// What it handed over, if that counts.
    pub fn given(&self) -> Option<&Handover> {
        self.record()?.given(&self.head)
    }

    pub fn stands(&self) -> Stands {
        let Some(record) = self.record() else { return Stands::Unknown };
        match &record.turn {
            Some(turn) if turn.ended.is_none() => Stands::Runs,
            Some(turn) if turn.is_done() && turn.holds() && self.given().is_none() => Stands::Waits,
            _ => Stands::Over,
        }
    }

    /// Whether its next turn comes any moment, as something was typed into its pane that it hasn't read. If it doesn't come, that's lost.
    pub fn has_unread(&self) -> bool {
        self.record().is_some_and(|record| record.unread().any(|order| !order.kept))
    }

    pub fn is_unfinished(&self) -> bool {
        self.record().is_some_and(Record::is_unfinished)
    }

    /// Whether that was found out before.
    pub fn has_died(&self) -> bool {
        self.record().and_then(|record| record.turn.as_ref()).is_some_and(|turn| turn.how == Some(How::Died))
    }

    /// When its last turn ended.
    pub fn ended(&self) -> Option<f64> {
        self.record()?.turn.as_ref()?.ended
    }

    /// Whether nobody was told yet that it did.
    pub fn has_news(&self) -> bool {
        self.ended().is_some_and(|ended| self.record().and_then(|record| record.told) != Some(ended))
    }

    /// When it handed over.
    pub fn handed_over(&self) -> Option<f64> {
        self.record()?.handover.as_ref()?.at
    }

    /// The same as people read it.
    pub fn handed_over_at(&self, now: f64) -> Option<String> {
        Some(clock(self.handed_over()?, now))
    }

    /// When what is written down of it is from, with the day.
    pub fn since(&self) -> Option<String> {
        self.handed_over().or(self.ended()).map(dated)
    }

    /// Another one than before if a turn has begun or ended since.
    pub fn turn(&self) -> Option<(Option<i64>, Option<f64>)> {
        self.record().map(|record| record.turn.as_ref().map_or((None, None), |turn| (turn.n, turn.ended)))
    }
}

/// Whether that agent is a worker of the lead whose worktree is there, going by its name.
pub fn is_worker_of(agent: &str, tree: &str) -> bool {
    let lead = tree.rsplit('/').next().unwrap_or_default();
    agent.strip_prefix(lead).is_some_and(|rest| rest.starts_with('-'))
}
