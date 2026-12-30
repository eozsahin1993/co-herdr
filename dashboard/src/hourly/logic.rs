//! What the hourly cleanup goes by: who holds its lock, and how long it waits.

use std::time::Duration;

/// A process, by its number and when it started, as the number alone can be used again.
#[derive(Clone, Debug, PartialEq)]
pub struct Who {
    pub pid: i32,
    pub began: String,
}

/// Whose the lock is: a loop, and the session that it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct Holder {
    pub its_loop: Who,
    pub session: Who,
}

impl Holder {
    /// As the lock has it: "<pid>|<start>|<pid>|<start>".
    pub fn text(&self) -> String {
        let one = |who: &Who| format!("{}|{}", who.pid, who.began);
        format!("{}|{}", one(&self.its_loop), one(&self.session))
    }

    pub fn read(text: &str) -> Option<Self> {
        let mut words = text.splitn(4, '|');
        let mut who = || Some(Who { pid: words.next()?.parse().ok()?, began: words.next()?.to_owned() });
        Some(Holder { its_loop: who()?, session: who()? })
    }
}

/// Between rounds, between looks at whether the session still lives, and for one round.
pub struct Times {
    pub every: f64,
    pub tick: Duration,
    pub limit: f64,
}

impl Times {
    /// What the environment says, else an hour, 15 seconds and 15 minutes.
    pub fn read(every: Option<&str>, tick: Option<&str>, limit: Option<&str>) -> Self {
        let seconds = |said: Option<&str>, or: f64| {
            said.and_then(|said| said.parse().ok()).filter(|said| (0.01..1e9).contains(said)).unwrap_or(or)
        };
        Times { every: seconds(every, 3600.0), tick: Duration::from_secs_f64(seconds(tick, 15.0)), limit: seconds(limit, 900.0) }
    }
}

/// The end of a log that has got long. None if it hasn't.
pub fn recent(log: &str) -> Option<String> {
    let lines: Vec<&str> = log.lines().collect();
    (lines.len() > 500).then(|| lines[lines.len() - 200..].iter().map(|line| format!("{line}\n")).collect())
}
