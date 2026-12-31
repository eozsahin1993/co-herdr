//! What is news of each lead, given how it stands and what was told before.

use crate::shared::heard::{Asked, Heard, Last, GONE};
use crate::time::clock;
use crate::wait_agent::logic::{Seen, Stands};
use crate::watch_ci::logic::{End, Its};
use std::collections::HashMap;

/// A lead at one look. All that is told of it goes by that, so nothing can come in between.
pub struct Lead {
    pub name: String,
    pub tree: String,
    /// In herdr's words. None if that doesn't list it.
    pub status: Option<String>,
    /// How often its status had changed, as herdr counts it.
    pub changes: String,
    pub file: String,
    pub seen: Seen,
    /// Whether hooks write down its turns now.
    pub hooks: bool,
    /// Whether its screen shows a job of its own. Only asked for if `needs_screen` says so.
    pub job: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Blocked,
    /// Its turn is over, by its hook.
    Over,
    /// The same by herdr alone: its hook says something else, or there is none.
    Late,
    Settled,
    /// It never had a turn.
    Idle,
    Unread,
    Wrote,
    Died,
    /// herdr doesn't list it any more.
    Gone,
}

#[derive(Debug, PartialEq)]
pub struct News {
    pub what: What,
    /// What it's written down as once it was told, so that it's told once.
    pub mark: String,
    /// The same for what is told along with it.
    pub along: Vec<String>,
    /// Else it only looks so, as while a hook is late, a turn is about to begin or herdr starts again: then it's news once it has been so
    /// for a while.
    pub sure: bool,
}

impl What {
    /// Whether another one can have its place then.
    pub fn frees(self) -> bool {
        !matches!(self, What::Blocked | What::Unread | What::Wrote)
    }
}

pub fn is_over(status: &str) -> bool {
    !["working", "blocked"].contains(&status)
}

impl Lead {
    /// The first thing that is new, as the rest comes along with it or right after.
    pub fn news(&self, told: &[String]) -> Option<News> {
        let is_new = |mark: &String| !told.contains(mark);
        let wrote = self.wrote();
        let along = |more: Vec<String>| more.into_iter().chain(wrote.clone()).collect();
        let news = |what, mark: String, along| News { what, mark, along, sure: matches!(what, What::Blocked | What::Wrote) };
        let first = match self.status.as_deref() {
            None => Some(news(What::Gone, GONE.to_owned(), along(self.unread()))),
            Some("blocked") => Some(news(What::Blocked, format!("blocked {}", self.stretch()), along(vec![]))),
            Some(_) if self.is_over() => self.ended(&is_new).map(|(what, mark, sure)| {
                let over = (what == What::Died).then(|| self.over());
                News { sure, ..news(what, mark, along(self.unread().into_iter().chain(over).collect())) }
            }),
            Some(_) => None,
        };
        let unread = self.unread().pop().filter(|_| self.is_over());
        let unread = unread.map(|mark| news(What::Unread, mark, self.unread()));
        let wrote = wrote.clone().map(|mark| news(What::Wrote, mark, vec![]));
        [first, unread, wrote].into_iter().flatten().find(|news| is_new(&news.mark))
    }

    /// Whether herdr says that its turn is over. Sometimes that doesn't know, for as long as it takes: then a turn that runs by its hook does.
    fn is_over(&self) -> bool {
        let Some(status) = self.status.as_deref().filter(|status| is_over(status)) else { return false };
        !["unknown", ""].contains(&status) || !self.hooks || self.seen.stands() != Stands::Runs
    }

    /// The time in which its status stays the same, in one turn.
    fn stretch(&self) -> String {
        format!("{} {}", self.changes, self.turn())
    }

    fn turn(&self) -> i64 {
        self.seen.turn().and_then(|(n, _)| n).unwrap_or_default()
    }

    fn over(&self) -> String {
        format!("over {}", self.stretch())
    }

    /// Given that herdr says so. Not while a job of its own runs or a wake-up is due, as its next turn comes by itself then.
    fn ended(&self, is_new: &impl Fn(&String) -> bool) -> Option<(What, String, bool)> {
        let settled = || (!self.job).then(|| (What::Settled, self.over(), false));
        let Some(record) = self.seen.record() else { return settled() };
        if !self.hooks {
            let died = format!("died {}", self.turn());
            // Told once. Then someone has started it again without the hook, and it's read by its screen.
            let is_dead = record.pid.is_some() && record.is_unfinished() && is_new(&died);
            return if is_dead { Some((What::Died, died, false)) } else { settled() };
        }
        match (self.seen.stands(), self.seen.ended()) {
            (Stands::Waits, _) => None,
            (Stands::Unknown, _) => settled(),
            (Stands::Runs, _) => Some((What::Late, format!("late {}", self.turn()), false)),
            (Stands::Over, None) => Some((What::Idle, format!("idle {}", self.stretch()), false)),
            (Stands::Over, Some(ended)) => {
                // It goes on by itself, or has a prompt that it's about to read.
                let sure = record.cut.is_none() && record.unread().next().is_none();
                self.seen.has_news().then(|| (What::Over, format!("ended {ended}"), sure))
            }
        }
    }

    /// Once until the coordinator writes to it again: what the user writes meanwhile comes along with the end of its turn.
    fn wrote(&self) -> Option<String> {
        let record = self.seen.record()?;
        record.word(0.0).map(|_| format!("wrote {}", record.ordered.unwrap_or_default()))
    }

    fn unread(&self) -> Vec<String> {
        let unread = self.seen.record().into_iter().flat_map(|record| record.unread());
        unread.map(|order| format!("unread {}", order.n.unwrap_or_default())).collect()
    }
}

/// Whether only its screen can tell if a job of its own runs.
pub fn needs_screen(status: &str, hooks: bool, seen: &Seen) -> bool {
    is_over(status) && (!hooks || seen.stands() == Stands::Unknown)
}

/// How CI ended on a branch. Without any end there is no run, or nobody can tell, for that reason.
pub struct Ci {
    pub asked: Asked,
    pub ends: Vec<Its<End>>,
    pub failed: Option<String>,
}

pub fn told_at(last: &Last, now: f64) -> String {
    last.at.map_or("some time".to_owned(), |at| clock(at, now))
}

/// Since when that has looked so, for what isn't sure: by the lead and the mark.
#[derive(Default)]
pub struct Looks(HashMap<(String, String), f64>);

impl Looks {
    /// What is to be told after this look, given for how long the rest has to look the same.
    pub fn after(&mut self, leads: Vec<Lead>, heard: &Heard, now: f64, hold: f64) -> Vec<(Lead, News)> {
        let mut before = std::mem::take(&mut self.0);
        let mut out = vec![];
        for lead in leads {
            let Some(news) = lead.news(heard.told(&lead.name)) else { continue };
            let one = (lead.name.clone(), news.mark.clone());
            let since = before.remove(&one).unwrap_or(now).min(now); // the clock can be set back
            if news.sure || now - since >= hold {
                out.push((lead, news));
            } else {
                self.0.insert(one, since);
            }
        }
        out
    }
}
