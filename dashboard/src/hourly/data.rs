//! The lock and the log of the hourly cleanup, and the processes that it's about.

use super::logic::{recent, Holder, Times, Who};
use crate::ask::beside::{outlives, Beside};
use crate::ask::{lock::started, run, set, Result};
use crate::repo::Repo;
use crate::{clone, state};
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

pub struct Place {
    pub project: String,
    /// A symlink, made in one step, whose target is only text: see Holder.
    lock: PathBuf,
    pub log: PathBuf,
}

impl Place {
    pub fn here() -> Result<Self> {
        let repo = Repo::here()?;
        let log = state().join(format!("{}.sweep.log", repo.name));
        Ok(Place { project: repo.name, lock: PathBuf::from(repo.common).join("heel-sweep"), log })
    }

    fn holder(&self) -> Option<String> {
        Some(fs::read_link(&self.lock).ok()?.to_string_lossy().into_owned())
    }

    /// Whether a live loop of a live session has the lock.
    pub fn is_held(&self) -> bool {
        let holder = self.holder().and_then(|text| Holder::read(&text));
        holder.is_some_and(|holder| lives(&holder.its_loop) && lives(&holder.session))
    }

    pub fn is_held_by(&self, me: &Holder) -> bool {
        self.holder() == Some(me.text())
    }

    /// Takes it from a loop or a session that is gone. Another one may do the same right now: so look again who has it.
    pub fn take(&self, me: &Holder) {
        let _ = fs::remove_file(&self.lock);
        let _ = symlink(me.text(), &self.lock);
    }

    pub fn leave(&self, me: &Holder) {
        if self.is_held_by(me) {
            let _ = fs::remove_file(&self.lock);
        }
    }

    /// Starts the loop of that session, which goes on when this program is over.
    pub fn starts_loop(&self, session: &Who) -> Result<Beside> {
        outlives(&self.log, &script("sweep-loop.sh"), &["--run", &session.pid.to_string(), &session.began])
    }

    /// Keeps the log short, in place: it's the loop's own output.
    pub fn shorten_log(&self) -> io::Result<()> {
        match recent(&String::from_utf8_lossy(&fs::read(&self.log)?)) {
            Some(recent) => fs::write(&self.log, recent),
            None => Ok(()),
        }
    }
}

fn script(name: &str) -> String {
    clone().join("skills/heel-cleanup").join(name).to_string_lossy().into_owned()
}

/// A round, as the version that is installed by then does it. Nobody is there who could give git a password.
pub fn round() -> Result<Beside> {
    Beside::start("env", &["GIT_TERMINAL_PROMPT=0", &script("sweep.sh"), "--remove-done"])
}

pub fn times() -> Times {
    let [every, tick, limit] = ["SWEEP_EVERY", "SWEEP_TICK", "SWEEP_LIMIT"].map(set);
    Times::read(every.as_deref(), tick.as_deref(), limit.as_deref())
}

/// A process that runs. Claude Code sets CLAUDE_PID, its own, for the commands that it runs.
pub fn session() -> Option<Who> {
    who(set("CLAUDE_PID")?.parse().ok()?)
}

pub fn who(pid: i32) -> Option<Who> {
    let began = started(pid).filter(|began| pid > 0 && !began.is_empty())?;
    Some(Who { pid, began })
}

pub fn lives(who: &Who) -> bool {
    self::who(who.pid).as_ref() == Some(who)
}

/// Whether that session has a loop, also one that only waits for the lock.
pub fn has_loop(session: &Who) -> bool {
    // [.] so that the pattern matches no other pgrep looking for it.
    run("pgrep", &["-f", &format!("sweep-loop[.]sh --run {} ", session.pid)]).is_ok()
}
