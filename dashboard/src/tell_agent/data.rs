//! The agent that is told something: its state in herdr, and what is written down about its turns.

use super::logic::{No, Told};
use crate::ask::{herdr, lock::locked, pause, set, turns};
use crate::shared::turn::{Order, Record};
use crate::time::now;
use std::path::PathBuf;
use std::time::Duration;

/// How long one that has nothing to do takes at most to read it, and how often this looks.
const LIMIT: f64 = 10.0;
const LOOK: Duration = Duration::from_millis(100);

/// Whether a lead or a worker asks for this. A coordinator has no such file.
pub fn is_a_lead() -> bool {
    set("TURN_FILE").is_some_and(|file| !file.is_empty())
}

pub struct Its<'a> {
    name: &'a str,
    file: PathBuf,
}

impl<'a> Its<'a> {
    pub fn find(name: &'a str) -> Result<Self, No> {
        let agent = herdr::agent(name).map_err(|_| No::Gone)?;
        Ok(Its { name, file: turns::file(name, &agent.cwd) })
    }

    /// Does that while nobody else tells this agent something.
    pub fn alone<T>(&self, work: impl FnOnce() -> T) -> Result<T, No> {
        let name = self.file.file_stem().unwrap_or_default().to_string_lossy();
        locked(&format!("tell-agent.{name}"), work).map_err(|failed| No::Failed(failed.to_string()))
    }

    /// Whether anything says what it has read.
    pub fn has_hooks(&self) -> bool {
        turns::last_known(&self.file).record().is_some_and(turns::has_hooks)
    }

    pub fn state(&self) -> Result<String, No> {
        herdr::agent(self.name).ok().and_then(|agent| agent.status).ok_or(No::Gone)
    }

    pub fn types(&self, text: &str) -> Result<(), No> {
        herdr::prompt(self.name, text).map_err(|failed| No::Failed(failed.to_string()))
    }

    fn changes(&self, change: impl FnOnce(&mut Record)) -> Result<(), No> {
        turns::change(&self.file, change).map_err(|failed| No::Failed(failed.to_string()))
    }

    /// Writes that down for its hook, in place of those that it has read, and of the same one if it's sent again. But one that it has read
    /// before an earlier one stays until that has come, as its hook then says which was later. Its number.
    pub fn writes(&self, text: &str) -> Result<i64, No> {
        let mut n = 1;
        self.changes(|record| {
            n += record.orders.iter().filter_map(|order| order.n).max().unwrap_or(0);
            record.orders.retain(|order| order.read.is_some() || order.text.as_deref() != Some(text));
            let first = record.unread().filter_map(|order| order.n).min();
            record.orders.retain(|order| first.is_some_and(|first| order.n >= Some(first)));
            let new = Order { n: Some(n), at: Some(now()), text: Some(text.to_owned()), kept: true, ..Order::default() };
            record.orders.push(new);
        })?;
        Ok(n)
    }

    /// Changes that one, unless it was read by now: then it's false.
    pub fn unless_read(&self, n: i64, change: impl FnOnce(&mut Order)) -> Result<bool, No> {
        let mut is_there = false;
        self.changes(|record| {
            let its = record.orders.iter_mut().find(|order| order.n == Some(n) && order.read.is_none());
            is_there = its.map(change).is_some();
        })?;
        Ok(is_there)
    }

    /// For that reason it can't get that one, so nobody is to give it later. Unless it was read by now.
    pub fn has_no(&self, n: i64, why: No) -> Result<Told, No> {
        let mut is_there = false;
        self.changes(|record| {
            is_there = record.unread().any(|order| order.n == Some(n));
            record.orders.retain(|order| order.n != Some(n) || order.read.is_some());
        })?;
        if is_there {
            Err(why)
        } else {
            Ok(Told::Read)
        }
    }

    /// Waits until its hook has seen that one.
    pub fn reads(&self, text: &str) -> bool {
        let limit = set("TELL_WAIT").and_then(|limit| limit.parse().ok()).unwrap_or(LIMIT);
        let looks = (limit / LOOK.as_secs_f64()).ceil() as u32;
        (0..=looks).any(|look| {
            if look > 0 {
                pause(LOOK);
            }
            let notes = turns::last_known(&self.file);
            notes.record().is_some_and(|record| record.unread().all(|order| order.text.as_deref() != Some(text)))
        })
    }
}
